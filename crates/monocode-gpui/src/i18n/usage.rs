//! Display formatting for subscription usage. Core values also serve API clients.
use super::{t, tf};
use monocode_core::usage::{self, Window};

/// Translate the compact units produced by core's duration and window formatters.
pub(crate) fn compact(text: &str) -> String {
    text.split_whitespace()
        .map(|part| {
            match part {
                "now" => return t("usage.now").into(),
                "wk" => return t("usage.week_short").into(),
                "mo" => return t("usage.month_short").into(),
                _ => {}
            }
            for (unit, key) in [
                ('d', "notes_ui.time_days"),
                ('h', "notes_ui.time_hours"),
                ('m', "notes_ui.time_minutes"),
            ] {
                if let Some(n) = part.strip_suffix(unit)
                    && !n.is_empty()
                    && n.bytes().all(|b| b.is_ascii_digit())
                {
                    return tf(key, &[("count", n)]);
                }
            }
            part.to_owned()
        })
        .collect::<Vec<_>>()
        .join("")
}

pub(crate) fn reset_label(w: &Window, now: i64) -> String {
    match w.resets_at {
        Some(at) if at <= now => t("usage.reset_now").into(),
        Some(at) => tf(
            "usage.reset_in",
            &[(
                "duration",
                &compact(&usage::duration(at.saturating_sub(now))),
            )],
        ),
        None => tf("usage.window", &[("period", &compact(&w.label()))]),
    }
}

pub(crate) fn percent(value: f64, remaining: bool) -> String {
    tf(
        if remaining {
            "usage.remaining"
        } else {
            "usage.used"
        },
        &[("percent", &format!("{value:.0}"))],
    )
}

/// Known probe messages are translated at render time. Preserve unknown CLI diagnostics.
pub(crate) fn error(message: &str) -> String {
    for (suffix, key) in [
        (" CLI not found", "usage.message.cli_not_found"),
        (" CLI not installed", "usage.message.cli_missing"),
        (
            " sign-in timed out. Please try again.",
            "usage.message.signin_timeout",
        ),
        (" sign-in exited unexpectedly", "usage.message.signin_exit"),
        (
            " usage request timed out or exited",
            "usage.message.request_timeout",
        ),
    ] {
        if let Some(provider) = message.strip_suffix(suffix) {
            return tf(key, &[("provider", provider)]);
        }
    }
    if let Some((provider, detail)) = message
        .strip_prefix("Could not start ")
        .and_then(|s| s.split_once(" sign-in: "))
    {
        return tf(
            "usage.message.signin_start",
            &[("provider", provider), ("detail", detail)],
        );
    }
    for (prefix, key) in [
        (
            "Could not complete sign-in: ",
            "usage.message.signin_complete",
        ),
        (
            "Could not create the account directory: ",
            "usage.message.account_dir",
        ),
    ] {
        if let Some(detail) = message.strip_prefix(prefix) {
            return tf(key, &[("detail", detail)]);
        }
    }
    if let Some(provider) = message
        .strip_prefix("No subscription usage is available for ")
        .and_then(|s| s.strip_suffix('.'))
    {
        return tf("usage.message.no_subscription", &[("provider", provider)]);
    }
    if let Some((provider, tail)) = message.split_once(" usage request failed") {
        if let Some(status) = tail
            .strip_prefix(" (")
            .and_then(|s| s.trim_end_matches('.').strip_suffix(')'))
        {
            return tf(
                "usage.message.request_status",
                &[("provider", provider), ("status", status)],
            );
        }
        if let Some(detail) = tail.strip_prefix(": ") {
            return tf(
                "usage.message.request_detail",
                &[("provider", provider), ("detail", detail)],
            );
        }
    }
    let key = match message {
        "This provider does not offer a single browser sign-in flow" => {
            "usage.message.signin_unsupported"
        }
        "Usage request did not finish. It will retry shortly." => return super::message_label(message).into(),
        "Sign-in cancelled" => "usage.message.signin_cancelled",
        "Provider request timed out" => "usage.message.timeout",
        "Provider output exceeded its limit" => "usage.message.output_limit",
        "Codex initialization failed" => "usage.message.codex_init",
        "Invalid provider account id" => "error.account_invalid_id",
        "Provider account profiles are not supported for this provider" => {
            "error.account_unsupported"
        }
        "Provider account storage is unavailable" => "error.account_storage",
        "Sign in with codex login, then refresh usage." => "usage.message.codex_login",
        "No Codex subscription usage available for this account." => "usage.message.codex_empty",
        "Could not reach Codex usage. Try refreshing again." => "usage.message.codex_network",
        "Could not read Codex usage response." => "usage.message.codex_read",
        "Codex usage response was not JSON." => "usage.message.codex_json",
        "Codex usage response was too large." => "usage.message.codex_size",
        "Codex usage updates after your next Codex message." => "usage.message.codex_next_message",
        "Antigravity CLI (agy) was not found. Install version 1.1.11 or newer, then refresh." => {
            "usage.message.antigravity_missing"
        }
        "Antigravity CLI is too old. Upgrade to version 1.1.11 or newer, then refresh." => {
            "usage.message.antigravity_old"
        }
        "Antigravity is not signed in. Run agy in a terminal to sign in, then refresh." => {
            "usage.message.antigravity_login"
        }
        "Could not fetch Antigravity usage. Try refreshing again." => {
            "usage.message.antigravity_failed"
        }
        "Antigravity returned an invalid usage report." => "usage.message.antigravity_invalid",
        "No Antigravity subscription usage available for this account." => {
            "usage.message.antigravity_empty"
        }
        "No Claude subscription usage available for this account." => "usage.message.claude_empty",
        "Sign in with claude auth login, then refresh usage." => "usage.message.claude_login",
        "Claude is not signed in." => "usage.message.claude_signed_out",
        "Claude usage is unavailable for this account." => "usage.message.claude_unavailable",
        "Could not reach Claude usage. Try refreshing again." => "usage.message.claude_network",
        "Could not read Claude usage response." => "usage.message.claude_read",
        "Claude usage response was not JSON." => "usage.message.claude_json",
        "Claude usage response was unexpected." => "usage.message.claude_response",
        "Claude usage updates after your next Claude message." => {
            "usage.message.claude_next_message"
        }
        "Claude sign-in expired. Run claude auth login, then refresh." => {
            "usage.message.claude_expired"
        }
        "Devin CLI version unknown" => "usage.message.devin_version",
        "Devin not signed in" => "usage.message.devin_login",
        "Devin usage response was unexpected" => "usage.message.devin_response",
        "Devin sign-in expired" => "usage.message.devin_expired",
        "Devin usage unavailable" => "usage.message.devin_unavailable",
        "OpenCode Go usage unavailable" => "usage.message.go_unavailable",
        "OpenCode Go response was not JSON" => "usage.message.go_json",
        "OpenCode Go usage response was unexpected" => "usage.message.go_response",
        "OpenCode Go not connected" => "usage.message.go_disconnected",
        "No OpenCode Go subscription" => "usage.message.go_subscription",
        "OpenCode Go sign-in expired" => "usage.message.go_expired",
        "Subscription usage is unavailable for this Pi model" => "usage.message.pi_model",
        "Pi usage needs an absolute configuration directory. Check PI_CODING_AGENT_DIR." => {
            "usage.message.pi_dir"
        }
        "Could not read Pi configuration. Check its file permissions." => "usage.message.pi_read",
        "Pi configuration is too large or unreadable." => "usage.message.pi_config",
        "Pi configuration contains invalid JSON." => "usage.message.pi_json",
        "Usage is unavailable for custom Pi authentication or endpoints." => {
            "usage.message.pi_custom"
        }
        "Subscription usage is unavailable for Pi API keys." => "usage.message.pi_key",
        "Sign in to this provider through Pi, then refresh usage." => "usage.message.pi_login",
        "Pi credentials are invalid. Sign in through Pi again." => "usage.message.pi_credentials",
        "Pi sign-in expired. Resume or sign in through Pi, then refresh usage." => {
            "usage.message.pi_resume"
        }
        "Pi's Codex account could not be identified. Sign in through Pi again." => {
            "usage.message.pi_account"
        }
        "Pi credentials changed. Refresh usage to read the current account." => {
            "usage.message.pi_changed"
        }
        "Pi sign-in expired. Sign in through Pi, then refresh usage." => "usage.message.pi_expired",
        "Usage is unavailable for this Pi account." => "usage.message.pi_unavailable",
        "Could not fetch Pi usage. Try refreshing." => "usage.message.pi_network",
        "Pi usage response was too large or unreadable." => "usage.message.pi_size",
        "Pi usage response was unexpected. Try refreshing." => "usage.message.pi_response",
        "Codex usage was reset." => "usage.message.reset_done",
        "There’s no active usage to reset." => "usage.message.reset_empty",
        "No banked resets are available." => "usage.message.reset_unavailable",
        "That reset was already used." => "usage.message.reset_spent",
        "Codex returned an unknown reset result." => "usage.message.reset_unknown",
        "Codex returned an unknown reset result" => "usage.message.reset_unknown",
        _ => return super::message_label(message).to_owned(),
    };
    t(key).to_owned()
}
