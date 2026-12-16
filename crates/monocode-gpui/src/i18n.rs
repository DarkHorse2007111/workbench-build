//! Native always uses Simplified Chinese, including before preferences load.
pub(crate) mod usage;

use std::collections::HashMap;
use std::sync::OnceLock;

const ZH_CN_JSON: &str = include_str!("../assets/i18n/zh-CN.json");
const MISSING: &str = "暂无说明";

fn catalog() -> &'static HashMap<String, String> {
    static STRINGS: OnceLock<HashMap<String, String>> = OnceLock::new();
    STRINGS.get_or_init(|| {
        serde_json::from_str(ZH_CN_JSON).unwrap_or_else(|error| {
            log::error!("无法读取简体中文资源：{error}");
            HashMap::new()
        })
    })
}

pub(crate) fn t(key: &'static str) -> &'static str {
    catalog()
        .get(key)
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            log::warn!("缺少简体中文词条：{key}");
            MISSING
        })
}

/// Translate only core's generated title. Preserve explicit titles and provider prefixes in storage.
pub(crate) fn display_title<'a>(title: &'a str, provider: &str) -> &'a str {
    let display = monocode_core::session_title::display_title(title, provider);
    if display == "New session" && !title.starts_with(&format!("{provider} · ")) {
        "新会话"
    } else {
        display
    }
}

pub(crate) fn relative(value: u64, now: u64) -> String {
    if value != 0 && now.saturating_sub(value) >= 604_799_500 {
        return i64::try_from(value)
            .ok()
            .and_then(chrono::DateTime::from_timestamp_millis)
            .map(|d| d.format("%-m月%-d日").to_string())
            .unwrap_or_default();
    }
    usage::compact(&monocode_core::time::relative(value, now))
}

pub(crate) fn schedule(kind: &str, minute: u32, time: &str, weekday: usize) -> String {
    match kind {
        "hourly" => format!("每小时第 {minute:02} 分钟"),
        "weekly" => format!(
            "每周{} {time}",
            ["日", "一", "二", "三", "四", "五", "六"][weekday.min(6)]
        ),
        "weekdays" => format!("工作日 {time}"),
        _ => format!("每天 {time}"),
    }
}

pub(crate) fn habit_schedule(s: &monocode_core::mono::habits::Schedule) -> String {
    schedule(&s.schedule_kind, s.minute, &s.time, s.day_of_week as usize)
}

/// Model controls come from provider catalogs. Only translate known display names,
/// never their IDs, wire values, aliases or custom model names.
pub(crate) fn control_label(label: &str) -> &str {
    match label {
        "Reasoning" | "Reasoning effort" | "Reasoning Effort" | "Effort" | "reasoningEffort" => "推理强度",
        "Thinking" | "thinking" => "思考",
        "Variant" => "变体", "Agent" => "智能体", "Mode" => "模式",
        "Service Tier" | "Service tier" => "服务等级", "Priority" => "优先",
        "Standard" | "standard" => "标准", "Fast" | "fast" => "快速",
        "Default" | "default" => "默认", "Auto" | "auto" => "自动",
        "On" | "true" | "Enabled" => "开启", "Off" | "false" | "Disabled" => "关闭",
        "None" | "none" => "无", "Minimal" | "minimal" => "最低",
        "Low" | "low" => "低", "Medium" | "medium" => "中", "High" | "high" => "高",
        "Extra High" | "Extra high" | "xhigh" => "超高", "Max" | "max" => "最大",
        "Plan" => "计划", "Build" => "执行",
        _ => label,
    }
}

pub(crate) fn access_label(mode: monocode_core::agent::AccessMode) -> &'static str {
    use monocode_core::agent::AccessMode;
    t(match mode {
        AccessMode::ReadOnly => "permissions.read_only",
        AccessMode::Supervised => "automations.access.supervised",
        AccessMode::AutoAcceptEdits => "automations.access.auto_accept_edits",
        AccessMode::Auto => "automations.access.auto",
        AccessMode::FullAccess => "automations.access.full_access",
    })
}

pub(crate) fn tf(key: &'static str, args: &[(&str, &str)]) -> String {
    let mut out = t(key).to_owned();
    for (name, value) in args {
        let placeholder = format!("{{{name}}}");
        out = out.replace(&placeholder, value);
    }
    out
}

/// Only desktop-facing copy; mobile RPC replies retain their original strings.
pub(crate) fn mobile_error(error: &str) -> String {
    for (prefix, label) in [
        ("Mobile settings are invalid: ", "手机连接设置无效"),
        ("Mobile service could not start: ", "无法启动手机连接服务"),
        ("Cannot read desktop mobile identity: ", "无法读取桌面端配对身份"),
    ] {
        if let Some(detail) = error.strip_prefix(prefix) {
            return format!("{label}：{detail}");
        }
    }
    if let Some(port) = error
        .strip_prefix("Another MonoCode window or app is already accepting phone connections on port ")
        .and_then(|s| s.strip_suffix(". Quit it, then turn Accept connections off and on."))
    {
        return format!("另一个 MonoCode 窗口或应用已占用手机连接端口 {port}。请退出该窗口或应用，再关闭并重新开启「接受连接」。");
    }
    match error {
        "Enable mobile access first" => "请先开启手机访问",
        "Saved desktop mobile identity is invalid" => "已保存的桌面端配对身份无效",
        "Desktop mobile identity is missing. Remove paired devices before creating a new identity." => "桌面端配对身份丢失。请先移除已配对的设备，再创建新身份。",
        _ => error,
    }.to_owned()
}

/// Translates a fixed run-status or `monocode-core` error string at display
/// time. State keeps the English text because logic compares it ("Ready",
/// "Stopped") and the core crate has no catalog. Anything else, such as a
/// provider's or git's own message, passes through unchanged.
pub(crate) fn message_label(status: &str) -> &str {
    let key = match status {
        crate::runtime::EMPTY_TURN => "run.recovery_empty",
        crate::runtime::EARLY_EXIT => "run.recovery_exit",
        crate::runtime::PARTIAL_EXIT => "run.recovery_partial",
        "Loading conversation…" => return "正在加载对话…",
        "Session is busy or has an unsent draft" => return "会话正在运行或有未发送的草稿",
        "Conversation history is loading; retry the update when ready" => return "正在加载会话记录，请稍后重试更新",
        "Conversation history is loading; retry the report when ready" => return "正在加载会话记录，请稍后重试发送报告",
        "The turn ended before this message was accepted" => return "消息尚未被接收，本轮已结束",
        "Usage request did not finish. It will retry shortly." => return "未完成用量查询，稍后将自动重试。",
        "/visualize is not available in this session." => return "此会话无法使用 /visualize。",
        "Wait for this remote conversation to load." => return "请等待远程对话加载完成。",
        "The machine is offline. Reconnect in Settings → Connections, then Retry." => return "设备已离线。请在设置的连接页面重新连接后重试。",
        "A remote command needs confirmation. Choose Retry before sending another message." => return "远程命令需要确认。请先选择重试，再发送消息。",
        "Wait for this remote turn to finish before sending another message." => return "请等待本轮远程任务完成后再发送消息。",
        "Update MonoCode Host in Connections settings to send attachments." => return "请在连接设置中更新 MonoCode Host 后再发送附件。",
        "Update MonoCode Host in Connections settings to use Plan mode." => return "请在连接设置中更新 MonoCode Host 后再使用计划模式。",
        "Update MonoCode Host in Connections settings to save drafts." => return "请在连接设置中更新 MonoCode Host 后再保存草稿。",
        "Only /plan, /compact and saved drafts are supported by this remote host." => return "此远程主机仅支持 /plan、/compact 和保存的草稿。",
        "Operator and orchestration are not available on remote projects." | "Operator and orchestration are not available on remote projects" => return "远程项目不支持操作和编排模式。",
        "Older pending requests could not be linked to one conversation. Open the original desktop to recover them." | "Older pending requests need recovery in the original desktop app." => return "请打开原来的桌面应用以恢复未完成的请求。",
        "Remote session identity is missing" => return "缺少远程会话标识",
        "Remote connections are unavailable" => return "远程连接不可用",
        "Remote session no longer exists" => return "远程会话已不存在",
        "Remote session is unavailable" => return "远程会话不可用",
        "Clear the composer before restoring the rejected message." => return "请先清空输入框再恢复被拒绝的消息。",
        "Choose a model on the remote machine before sending" => return "发送前请先选择远程设备上的模型",
        "Remote attachments have not finished uploading" => return "远程附件尚未上传完毕",
        "Too many attachments (20 maximum)" => return "一次最多发送 20 个附件",
        "Invalid attachment file name" => return "附件文件名无效",
        "Invalid remote attachment" => return "远程附件无效",
        "Attachment belongs to another machine" => return "附件来自另一台设备",
        "Original remote attachment is no longer available" => return "原远程附件已不可用，请重新添加",
        "Attachment changed before upload. Restore the original file before retrying." => return "上传前附件已被修改，请恢复原文件后重试。",
        "Attachment changed during upload" => return "上传期间附件发生了变化，请重新添加",
        "Host returned an invalid attachment offset" => return "远程主机返回的附件上传位置无效",
        "Invalid remote worktree" => return "远程工作树无效",
        "Worktree belongs to another machine" => return "工作树位于另一台设备上",
        "Host command receipt has no session identity" => return "远程主机的命令回执缺少会话标识",
        "Host returned a receipt for another command" => return "远程主机返回了其他命令的回执",
        "Host returned a receipt for another session" => return "远程主机返回了其他会话的回执",
        "Host command receipt has no revision" => return "远程主机的命令回执缺少版本号",
        "Remote command identity is missing" => return "缺少远程命令标识",
        "No remote session has been started" => return "远程会话尚未启动",
        "Running host session has no run identity" => return "远程会话缺少本轮运行标识",
        "Host question is no longer pending" => return "远程问题已无需回答",
        "Steering is not supported by this remote host" => return "此远程主机不支持在运行中追加指令",
        "Invalid host request ID" => return "远程主机请求标识无效",
        "Remote session creation has not been confirmed" => return "尚未确认远程会话已创建",
        "Reconnect and wait for the remote turn to finish before building this plan." => return "请重新连接，等待本轮远程任务结束后再执行计划。",
        "Update MonoCode Host in Connections settings to build plans." => return "请在连接设置中更新 MonoCode Host 后再执行计划。",
        "Wait for the current reply before changing model settings" => return "请等待当前回复完成后再更改模型设置",
        "Wait for the current reply before changing models" => return "请等待当前回复完成后再更改模型",
        "Cancelled" => "run.cancelled",
        "Ready" => "run.ready",
        "Stopped" => "run.stopped",
        "Connecting…" => "run.connecting",
        "Streaming…" => "run.streaming",
        "Working…" => "run.working",
        "Waiting for approval" => "run.waiting_approval",
        "Waiting for your answer" => "run.waiting_answer",
        "Preparing handoff…" => "run.preparing_handoff",
        "Creating worktree…" => "run.creating_worktree",
        "Worktree deleted" => "run.worktree_deleted",
        "Compacting context…" => "run.compacting",
        "Preparing edit…" => "run.preparing_edit",
        "Rewinding last turn…" => "run.rewinding",
        "Window closed" => "run.window_closed",
        "Native session store unavailable" => "run.store_unavailable",
        "Conversation was not loaded" => "run.not_loaded",
        "Select a branch or worktree to continue this conversation." => "run.select_worktree",
        "This provider account was removed. Choose another account to continue." => {
            "run.account_removed"
        }
        "This provider account is no longer signed in. Choose another account to continue." => {
            "run.account_signed_out"
        }
        "The provider is no longer waiting for this answer" => "run.not_waiting_answer",
        "The provider is no longer waiting for this approval" => "run.not_waiting_approval",
        "The provider disconnected before accepting this message" => "run.disconnected",
        "Wait for the current turn and queued messages before /visualize." => "run.wait_visualize",
        "Wait for the current turn and queued messages before compacting context." => {
            "run.wait_compact"
        }
        "Send a message before compacting this chat." => "run.send_before_compact",
        "Finish or cancel the current message edit to continue" => "run.finish_edit",
        "Editing the last message is not supported by this remote host." => "run.edit_unsupported",
        "Editing last message — send to replace its turn" => "run.editing_last",
        "Composer or conversation changed; edit cancelled" => "run.edit_cancelled",
        "Cancel message editing before running a local command" => "run.cancel_edit_command",
        "Conversation changed; cancel the edit before sending" => "run.cancel_edit_send",
        "Last turn rewound; the edited prompt was saved as a draft because the composer changed" => {
            "run.rewound_draft"
        }
        "No completion result was received before the turn ended." => "run.no_completion",
        "Not a git repository" => "error.not_git",
        "File too large" => "error.file_too_large",
        "Invalid commit" => "error.invalid_commit",
        "Unknown commit" => "error.unknown_commit",
        "git hash-object returned an invalid hash" => "error.bad_hash",
        "A file or folder name cannot start with a slash." => "error.name_slash",
        "A file or folder name must be provided." => "error.name_required",
        "Invalid path" => "error.invalid_path",
        "Cannot move a folder into itself." => "error.move_into_self",
        "Cannot paste a folder into itself." => "error.paste_into_self",
        "This isn’t available for projects on another machine yet." => "error.remote_unavailable",
        "Could not reveal in Finder." => "error.reveal_failed",
        "Could not open the containing folder." => "error.open_containing_failed",
        "Not a regular file" => "error.not_regular_file",
        "File is too large to preview (maximum 32 MB)." => "error.preview_limit_32",
        "File is too large to preview (maximum 10 MB)." => "error.preview_limit_10",
        "Text exceeds the editor size limit." => "error.editor_limit",
        "The file changed on disk. Reload it before saving your edits." => "error.changed_on_disk",
        "No commits yet" => "error.no_commits_yet",
        "No changes to summarize" => "error.no_changes_summarize",
        "No commits to include in a pull request" => "error.no_pr_commits",
        "GitHub repository lookup is local only" => "error.repo_local_only",
        "Pull request title cannot be empty" => "error.pr_title_empty",
        "gh returned no pull request URL" => "error.gh_no_pr_url",
        "Commit message cannot be empty" => "error.commit_empty",
        "GitHub did not return a repository" => "error.no_repo",
        "GitHub CLI (`gh`) is not installed." => "error.gh_missing",
        "gh returned no output" => "error.gh_no_output",
        "This mode is not available on remote projects." => "run.mode_remote",
        // monocode-core's ACP idle watchdog: "<Provider>: no output for 10 minutes …".
        _ if status.contains("no output for 10 minutes") => "run.recovery_idle",
        _ => return status,
    };
    t(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_is_available_before_preferences_load() {
        assert_eq!(t("common.cancel"), "取消");
        assert_eq!(tf("usage.remaining", &[("percent", "42")]), "剩余 42%");
        assert!(catalog().values().all(|v| !v.trim().is_empty()));
    }

    #[test]
    fn connection_errors_keep_diagnostics_and_localize_the_desktop_message() {
        assert_eq!(
            message_label("Conversation history is loading; retry the report when ready"),
            "正在加载会话记录，请稍后重试发送报告"
        );
        assert_eq!(
            message_label("Too many attachments (20 maximum)"),
            "一次最多发送 20 个附件"
        );
        assert_eq!(
            message_label("Attachment changed during upload"),
            "上传期间附件发生了变化，请重新添加"
        );
        assert_eq!(
            mobile_error("Mobile service could not start: OS 48"),
            "无法启动手机连接服务：OS 48"
        );
        assert_eq!(mobile_error("Enable mobile access first"), "请先开启手机访问");
        assert_eq!(mobile_error("OS 48"), "OS 48");
    }

    #[test]
    fn missing_keys_never_render_identifiers_or_english() {
        let key = "missing.test_key";
        assert_eq!(t(key), "暂无说明");
        assert_eq!(tf(key, &[]), "暂无说明");
    }
}
