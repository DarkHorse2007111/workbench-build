//! The same mid-turn wire messages used by the React provider adapters.
use super::*;
use crate::follow_up::Message;

/// How long a timed-out steer is remembered for a late answer or an
/// idempotent retry, counted from when it was first written.
pub(super) const LATE_STEER_GRACE: Duration = Duration::from_secs(5 * 60);

/// A follow-up written to the provider and awaiting its acknowledgement.
pub(super) struct PendingSteer {
    message: Message,
    /// When the request was first written to the provider.
    sent: Instant,
    /// When the current acknowledgement wait began (re-armed on retry).
    waiting_since: Instant,
    /// Cursor's steer parameters, kept while the current method name can
    /// still be swapped for the legacy `_session/steer` one.
    legacy_fallback: Option<Value>,
}

/// JSON-RPC's "Method not found": the agent does not know this request.
fn method_not_found(error: &Value) -> bool {
    error["code"].as_i64() == Some(-32601)
        || error["message"]
            .as_str()
            .is_some_and(|m| m.to_ascii_lowercase().contains("method not found"))
}

static STEER_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Kind {
    pub fn can_steer(self) -> bool {
        matches!(
            self,
            Self::Codex
                | Self::Claude
                | Self::Cursor
                | Self::Pi
                | Self::Omp
                | Self::Hermes
                | Self::OpenCode
        )
    }
}

impl Protocol {
    pub(super) fn ready(&self) -> bool {
        match self.request.kind {
            Kind::Codex => self.active_turn.is_some(),
            Kind::Claude | Kind::Pi | Kind::Omp => self.follow_up_ready,
            _ => self.acp_active_session().is_some(),
        }
    }
    pub(super) fn steer(
        &mut self,
        message: Message,
        stdin: &mut impl Write,
    ) -> Result<Vec<Event>, String> {
        if !self.request.kind.can_steer() || !self.ready() || self.done {
            return Ok(vec![Event::FollowUpFailed {
                id: message.id,
                error: "The provider is not ready for a follow-up. Resume the queue to retry."
                    .into(),
            }]);
        }
        // Retrying a message whose earlier request only timed out re-adopts
        // that request: the provider may still accept it, and writing the
        // text again would deliver it twice.
        self.prune_late_steering();
        if let Some(wire) = self
            .late_steering
            .iter()
            .find(|(_, pending)| pending.message.id == message.id)
            .map(|(wire, _)| wire.clone())
        {
            if let Some(mut pending) = self.late_steering.remove(&wire) {
                pending.message = message;
                pending.waiting_since = Instant::now();
                self.steering.insert(wire, pending);
                return Ok(Vec::new());
            }
        }
        let mut request = self.request.clone();
        request.settings.attachments = message.attachments.clone();
        request.prompt = super::commands::prepare_prompt(
            request.kind,
            message.prepared_prompt.as_deref().unwrap_or(&message.text),
            &request.cwd.to_string_lossy(),
            &message.attachments,
        )?;
        // A retained message can be retried after its acknowledgement deadline.
        // Never let a late reply from that attempt acknowledge the retry.
        let wire = format!(
            "native-steer-{}-{}",
            message.id,
            STEER_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        );
        match request.kind {
            Kind::Codex => write_json(
                stdin,
                json!({"id":wire,"method":"turn/steer","params":{"threadId":self.request.provider_id,"expectedTurnId":self.active_turn,"input":request.codex_input()}}),
            )?,
            Kind::Claude => {
                let prompt = if request.settings.effort.as_deref() == Some("ultrathink") {
                    if request.prompt.is_empty() {
                        "Ultrathink:".into()
                    } else {
                        format!("Ultrathink:\n{}", request.prompt)
                    }
                } else {
                    request.prompt.clone()
                };
                write_json(
                    stdin,
                    json!({"type":"user","session_id":"","parent_tool_use_id":null,"message":{"role":"user","content":request.claude_content(&prompt)?}}),
                )?;
                self.text_key = None;
                return Ok(vec![Event::FollowUp(message)]);
            }
            Kind::Pi | Kind::Omp => {
                let mut command = json!({"id":wire,"type":"steer","message":request.prompt.trim()});
                let images = request.pi_images()?;
                if images.as_array().is_some_and(|images| !images.is_empty()) {
                    command["images"] = images;
                }
                // OMP routes slash commands through prompt even in flight.
                // A steer command would deliver the slash text as user prose.
                if request.kind == Kind::Omp && request.prompt.trim_start().starts_with('/') {
                    command["type"] = "prompt".into();
                    command["streamingBehavior"] = "steer".into();
                }
                write_json(stdin, command)?;
            }
            Kind::Cursor => {
                let params =
                    json!({"sessionId":self.acp_active_session(),"prompt":request.acp_content()?});
                // A request, not a notification: an agent that does not know
                // `session/steer` must be able to say so, or the text would
                // be dropped while the UI reports it delivered. A failed write
                // means the pipe is gone, so the legacy name is not retried.
                write_json(
                    stdin,
                    json!({"jsonrpc":"2.0","id":wire,"method":"session/steer","params":params}),
                )?;
                let now = Instant::now();
                self.steering.insert(
                    wire,
                    PendingSteer {
                        message,
                        sent: now,
                        waiting_since: now,
                        legacy_fallback: Some(params),
                    },
                );
                return Ok(Vec::new());
            }
            // `_meta` carries the follow-up id as an idempotency key.
            Kind::Hermes | Kind::OpenCode => write_json(
                stdin,
                json!({"jsonrpc":"2.0","id":wire,"method":"session/prompt","params":{"sessionId":self.acp_active_session(),"prompt":request.acp_content()?,"_meta":{"monocodeFollowUpId":message.id}}}),
            )?,
            _ => unreachable!(),
        }
        let now = Instant::now();
        self.steering.insert(
            wire,
            PendingSteer {
                message,
                sent: now,
                waiting_since: now,
                legacy_fallback: None,
            },
        );
        Ok(Vec::new())
    }
    pub(super) fn steer_response(
        &mut self,
        value: &Value,
        stdin: &mut impl Write,
    ) -> Option<Vec<Event>> {
        let wire = value["id"].as_str()?;
        let error = value.get("error").filter(|error| !error.is_null());
        let response = if self.request.kind.is_pi() {
            value["type"] == "response"
        } else {
            value.get("result").is_some() || error.is_some()
        };
        if !response {
            return None;
        }
        let failed = error.is_some() || (self.request.kind.is_pi() && value["success"] != true);
        // A timed-out request can answer later. Its failure was already
        // reported, but a late acceptance means the text did reach the agent:
        // record it instead of letting a retry deliver it a second time.
        if let Some(pending) = self.late_steering.remove(wire) {
            if failed {
                return Some(Vec::new());
            }
            self.text_key = None;
            return Some(vec![Event::FollowUp(pending.message)]);
        }
        // An unknown late answer must never be interpreted as a fatal error
        // for the unrelated turn still running.
        if wire.starts_with("native-steer-") && !self.steering.contains_key(wire) {
            return Some(Vec::new());
        }
        let pending = self.steering.remove(wire)?;
        // An older Cursor agent only knows the legacy method name: re-send
        // the same text under it once, as a fresh request.
        if let (Some(params), Some(error)) = (&pending.legacy_fallback, error) {
            if method_not_found(error) {
                let retry = format!(
                    "native-steer-{}-{}",
                    pending.message.id,
                    STEER_SEQUENCE.fetch_add(1, Ordering::Relaxed)
                );
                let request =
                    json!({"jsonrpc":"2.0","id":retry,"method":"_session/steer","params":params});
                if let Err(error) = write_json(stdin, request) {
                    return Some(vec![Event::FollowUpFailed {
                        id: pending.message.id,
                        error,
                    }]);
                }
                let now = Instant::now();
                self.steering.insert(
                    retry,
                    PendingSteer {
                        message: pending.message,
                        sent: now,
                        waiting_since: now,
                        legacy_fallback: None,
                    },
                );
                return Some(Vec::new());
            }
        }
        let message = pending.message;
        if failed || (self.request.kind.is_pi() && value["success"] != true) {
            let error = value["error"]["message"]
                .as_str()
                .or_else(|| value["error"].as_str())
                .unwrap_or("The provider could not accept this follow-up");
            Some(vec![Event::FollowUpFailed {
                id: message.id,
                error: error.into(),
            }])
        } else {
            self.text_key = None;
            Some(vec![Event::FollowUp(message)])
        }
    }
    pub(super) fn expire_steering(&mut self) -> Vec<Event> {
        // These are acknowledgement deadlines, not turn deadlines. Codex's
        // JSON-RPC steer request deliberately waits without a response timer.
        let timeout = match self.request.kind {
            Kind::Pi | Kind::Omp => Duration::from_secs(15),
            Kind::Hermes | Kind::Cursor => Duration::from_secs(20),
            Kind::OpenCode => Duration::from_secs(30),
            _ => return Vec::new(),
        };
        self.expire_steering_at(Instant::now(), timeout)
    }
    fn expire_steering_at(&mut self, now: Instant, timeout: Duration) -> Vec<Event> {
        let expired: Vec<_> = self
            .steering
            .iter()
            .filter(|(_, pending)| now.saturating_duration_since(pending.waiting_since) > timeout)
            .map(|(id, _)| id.clone())
            .collect();
        let mut events = Vec::new();
        for wire in expired {
            let Some(pending) = self.steering.remove(&wire) else {
                continue;
            };
            events.push(Event::FollowUpFailed {
                id: pending.message.id.clone(),
                error: "Timed out waiting for the provider to accept this follow-up".into(),
            });
            // Keep matching a late answer instead of dropping the request.
            self.late_steering.insert(wire, pending);
        }
        self.prune_late_steering_at(now);
        events
    }
    fn prune_late_steering(&mut self) {
        self.prune_late_steering_at(Instant::now());
    }
    fn prune_late_steering_at(&mut self, now: Instant) {
        self.late_steering
            .retain(|_, pending| now.saturating_duration_since(pending.sent) < LATE_STEER_GRACE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn protocol(kind: Kind) -> Protocol {
        let mut p = Protocol::new(Request {
            kind,
            binary: "unused".into(),
            cwd: "/tmp".into(),
            prompt: "hello".into(),
            provider_id: Some("thread".into()),
            model: None,
            settings: Default::default(),
        });
        p.active_turn = Some("turn".into());
        p.follow_up_ready = true;
        p
    }
    #[test]
    fn codex_keeps_messages_until_ack_and_rejection_does_not_end_the_turn() {
        let mut p = protocol(Kind::Codex);
        let message = Message {
            id: "one".into(),
            text: "new direction 🙂".into(),
            ..Default::default()
        };
        let mut out = Vec::new();
        assert!(p.steer(message.clone(), &mut out).unwrap().is_empty());
        let wire: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(wire["method"], "turn/steer");
        assert_eq!(wire["params"]["expectedTurnId"], "turn");
        assert_eq!(wire["params"]["input"][0]["text"], message.text);
        let events = p
            .frame(
                json!({"id":wire["id"],"error":{"message":"turn is closing"}}),
                &mut out,
            )
            .unwrap();
        assert!(
            matches!(&events[0], Event::FollowUpFailed { id, error } if id == "one" && error == "turn is closing")
        );
        assert!(!p.done);
        out.clear();
        p.steer(message.clone(), &mut out).unwrap();
        let retry: Value = serde_json::from_slice(&out).unwrap();
        assert_ne!(retry["id"], wire["id"]);
        assert!(p
            .frame(json!({"id":wire["id"],"result":{}}), &mut out)
            .unwrap()
            .is_empty());
        assert_eq!(
            p.frame(json!({"id":retry["id"],"result":{}}), &mut out)
                .unwrap(),
            vec![Event::FollowUp(message)]
        );
    }
    #[test]
    fn claude_and_pi_use_their_existing_stream_protocols() {
        for kind in [Kind::Claude, Kind::Pi, Kind::Omp] {
            let mut p = protocol(kind);
            let mut out = Vec::new();
            let message = Message {
                id: "two".into(),
                text: "follow up".into(),
                ..Default::default()
            };
            let events = p.steer(message.clone(), &mut out).unwrap();
            let wire: Value = serde_json::from_slice(&out).unwrap();
            if kind == Kind::Claude {
                assert_eq!(wire["type"], "user");
                assert_eq!(events, vec![Event::FollowUp(message)]);
            } else {
                assert_eq!(wire["type"], "steer");
                assert!(events.is_empty());
                assert_eq!(
                    p.frame(
                        json!({"type":"response","id":wire["id"],"success":true}),
                        &mut out
                    )
                    .unwrap(),
                    vec![Event::FollowUp(message)]
                );
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn running_process_waits_for_turn_readiness_and_streams_after_steering() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let binary = temp.path().join("provider");
        std::fs::write(&binary, r##"#!/usr/bin/env python3
import json, sys

def send(value):
    print(json.dumps(value), flush=True)

for line in sys.stdin:
    frame = json.loads(line)
    method = frame.get('method')
    if method == 'initialize':
        send({'id': frame['id'], 'result': {}})
    elif method == 'thread/start':
        send({'id': frame['id'], 'result': {'thread': {'id': 'thread'}}})
    elif method == 'turn/start':
        send({'id': frame['id'], 'result': {'turn': {'id': 'turn'}}})
        send({'method': 'item/agentMessage/delta', 'params': {'itemId': 'before', 'delta': 'Before'}})
    elif method == 'turn/steer':
        send({'id': frame['id'], 'result': {}})
        send({'method': 'item/agentMessage/delta', 'params': {'itemId': 'after', 'delta': 'After'}})
        send({'method': 'turn/completed', 'params': {'turn': {'status': 'completed'}}})
"##).unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
        let (controls, receive) = mpsc::channel();
        let mut delivered = false;
        let mut output = String::new();
        run_with_controls(
            Request {
                kind: Kind::Codex,
                binary,
                cwd: temp.path().into(),
                prompt: "hello".into(),
                provider_id: None,
                model: None,
                settings: Default::default(),
            },
            Arc::new(AtomicBool::new(false)),
            Some(receive),
            |events| {
                for event in events {
                    match event {
                        Event::Ready => controls
                            .send(Control {
                                id: "test".into(),
                                decision: Decision::Steer(Message {
                                    id: "test".into(),
                                    text: "new direction".into(),
                                    ..Default::default()
                                }),
                            })
                            .unwrap(),
                        Event::FollowUp(message) => {
                            assert_eq!(message.id, "test");
                            delivered = true;
                        }
                        Event::Text(text) => {
                            if text == "After" {
                                assert!(
                                    delivered,
                                    "the accepted user message must precede its response"
                                );
                            }
                            output.push_str(&text);
                        }
                        _ => {}
                    }
                }
                Ok(())
            },
        )
        .unwrap();
        assert!(delivered);
        assert_eq!(output, "BeforeAfter");
    }

    #[test]
    fn a_timed_out_steer_still_accepts_a_late_success_and_retries_idempotently() {
        for kind in [Kind::Pi, Kind::Hermes, Kind::OpenCode] {
            let mut p = protocol(kind);
            p.acp.session_for_tests("s");
            let message = Message {
                id: "late".into(),
                text: "follow up".into(),
                ..Default::default()
            };
            let mut out = Vec::new();
            assert!(p.steer(message.clone(), &mut out).unwrap().is_empty());
            let wire: Value = serde_json::from_slice(&out).unwrap();
            if !kind.is_pi() {
                assert_eq!(wire["params"]["_meta"]["monocodeFollowUpId"], "late");
            }
            // The acknowledgement deadline passes: the UI is told it failed.
            let later = Instant::now() + Duration::from_secs(60);
            let events = p.expire_steering_at(later, Duration::from_secs(15));
            assert!(
                matches!(&events[..], [Event::FollowUpFailed { id, .. }] if id == "late"),
                "{kind:?}"
            );
            // A retry of the same message re-adopts the original request.
            out.clear();
            assert!(p.steer(message.clone(), &mut out).unwrap().is_empty());
            assert!(
                out.is_empty(),
                "{kind:?}: a retry must not write the text again"
            );
            // The late success is written back exactly once.
            let ack = if kind.is_pi() {
                json!({"type":"response","id":wire["id"],"success":true})
            } else {
                json!({"jsonrpc":"2.0","id":wire["id"],"result":{}})
            };
            assert_eq!(
                p.steer_response(&ack, &mut Vec::new()).unwrap(),
                vec![Event::FollowUp(message.clone())],
                "{kind:?}"
            );
            assert!(p.steer_response(&ack, &mut Vec::new()).unwrap().is_empty());

            // Without a retry, a late success after the failure still lands.
            let mut p = protocol(kind);
            p.acp.session_for_tests("s");
            out.clear();
            p.steer(message.clone(), &mut out).unwrap();
            let wire: Value = serde_json::from_slice(&out).unwrap();
            p.expire_steering_at(later, Duration::from_secs(15));
            let ack = if kind.is_pi() {
                json!({"type":"response","id":wire["id"],"success":true})
            } else {
                json!({"jsonrpc":"2.0","id":wire["id"],"result":{}})
            };
            assert_eq!(
                p.steer_response(&ack, &mut Vec::new()).unwrap(),
                vec![Event::FollowUp(message.clone())]
            );
            // A late failure is ignored: it was already reported.
            let mut p = protocol(kind);
            p.acp.session_for_tests("s");
            out.clear();
            p.steer(message.clone(), &mut out).unwrap();
            let wire: Value = serde_json::from_slice(&out).unwrap();
            p.expire_steering_at(later, Duration::from_secs(15));
            let nack = if kind.is_pi() {
                json!({"type":"response","id":wire["id"],"success":false})
            } else {
                json!({"jsonrpc":"2.0","id":wire["id"],"error":{"message":"busy"}})
            };
            assert!(p.steer_response(&nack, &mut Vec::new()).unwrap().is_empty());
            // After the grace window a retry writes a fresh request.
            let mut p = protocol(kind);
            p.acp.session_for_tests("s");
            out.clear();
            p.steer(message.clone(), &mut out).unwrap();
            let first: Value = serde_json::from_slice(&out).unwrap();
            p.expire_steering_at(
                Instant::now() + LATE_STEER_GRACE * 2,
                Duration::from_secs(15),
            );
            assert!(p.late_steering.is_empty());
            out.clear();
            p.steer(message.clone(), &mut out).unwrap();
            let retry: Value = serde_json::from_slice(&out).unwrap();
            assert_ne!(retry["id"], first["id"]);
        }
    }

    /// A writer whose pipe is already closed, as after the agent exits.
    struct BrokenPipe(usize);
    impl Write for BrokenPipe {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            self.0 += 1;
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn cursor() -> Protocol {
        let mut p = protocol(Kind::Cursor);
        p.acp.session_for_tests("s");
        p
    }

    fn cursor_message() -> Message {
        Message {
            id: "cursor".into(),
            text: "steer cursor".into(),
            ..Default::default()
        }
    }

    #[test]
    fn cursor_steer_waits_for_the_agent_to_accept_it() {
        let mut p = cursor();
        let message = cursor_message();
        let mut out = Vec::new();
        assert!(p.steer(message.clone(), &mut out).unwrap().is_empty());
        let wire: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(wire["method"], "session/steer");
        assert_eq!(wire["params"]["sessionId"], "s");
        assert!(wire["id"].as_str().unwrap().starts_with("native-steer-"));
        assert_eq!(
            p.frame(
                json!({"jsonrpc":"2.0","id":wire["id"],"result":{}}),
                &mut out
            )
            .unwrap(),
            vec![Event::FollowUp(message)]
        );
    }

    #[test]
    fn cursor_steer_does_not_retry_the_legacy_name_on_a_broken_pipe() {
        let mut p = cursor();
        let mut pipe = BrokenPipe(0);
        assert!(p.steer(cursor_message(), &mut pipe).is_err());
        assert_eq!(pipe.0, 1, "a dead pipe must not be written twice");
        assert!(p.steering.is_empty());
    }

    #[test]
    fn cursor_steer_falls_back_once_and_reports_an_unknown_method() {
        let mut p = cursor();
        let message = cursor_message();
        let mut out = Vec::new();
        p.steer(message.clone(), &mut out).unwrap();
        let first: Value = serde_json::from_slice(&out).unwrap();
        out.clear();
        let unknown = |id: &Value| json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}});
        // The current name is unknown: the legacy one is tried, not delivered.
        assert!(p.frame(unknown(&first["id"]), &mut out).unwrap().is_empty());
        let legacy: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(legacy["method"], "_session/steer");
        assert_eq!(legacy["params"], first["params"]);
        assert_ne!(legacy["id"], first["id"]);
        // The legacy name is unknown too: the follow-up fails, never lands.
        out.clear();
        let events = p.frame(unknown(&legacy["id"]), &mut out).unwrap();
        assert!(
            matches!(&events[..], [Event::FollowUpFailed { id, .. }] if id == "cursor"),
            "{events:?}"
        );
        assert!(out.is_empty(), "the fallback is tried only once");
        assert!(p.steering.is_empty());

        // An older agent that accepts the legacy name delivers it.
        let mut p = cursor();
        out.clear();
        p.steer(message.clone(), &mut out).unwrap();
        let first: Value = serde_json::from_slice(&out).unwrap();
        out.clear();
        p.frame(unknown(&first["id"]), &mut out).unwrap();
        let legacy: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(
            p.frame(
                json!({"jsonrpc":"2.0","id":legacy["id"],"result":null}),
                &mut out
            )
            .unwrap(),
            vec![Event::FollowUp(message.clone())]
        );

        // Other errors fail at once without a second write.
        let mut p = cursor();
        out.clear();
        p.steer(message, &mut out).unwrap();
        let first: Value = serde_json::from_slice(&out).unwrap();
        out.clear();
        let events = p
            .frame(
                json!({"jsonrpc":"2.0","id":first["id"],"error":{"code":-32000,"message":"busy"}}),
                &mut out,
            )
            .unwrap();
        assert!(matches!(&events[..], [Event::FollowUpFailed { error, .. }] if error == "busy"));
        assert!(out.is_empty());
    }

    #[test]
    fn a_silent_cursor_agent_times_the_steer_out() {
        let mut p = cursor();
        let mut out = Vec::new();
        p.steer(cursor_message(), &mut out).unwrap();
        let events = p.expire_steering_at(
            Instant::now() + Duration::from_secs(60),
            Duration::from_secs(20),
        );
        assert!(matches!(&events[..], [Event::FollowUpFailed { id, .. }] if id == "cursor"));
    }
}
