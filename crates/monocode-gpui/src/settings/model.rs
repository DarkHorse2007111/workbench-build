//! Port of src/features/settings/model/settings.ts: the pages, their rail
//! groups and the index Settings search jumps through.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Section {
    #[default]
    General,
    Connections,
    Appearance,
    Keybindings,
    Chat,
    Providers,
    Mcp,
    Skills,
    Monos,
    Inbox,
    Archive,
    Worktrees,
}

pub(crate) const GROUPS: [(&str, &[Section]); 3] = [
    (
        "App",
        &[
            Section::General,
            Section::Connections,
            Section::Appearance,
            Section::Keybindings,
        ],
    ),
    (
        "Agents",
        &[
            Section::Chat,
            Section::Providers,
            Section::Mcp,
            Section::Skills,
            Section::Monos,
        ],
    ),
    (
        "Workspace",
        &[Section::Inbox, Section::Archive, Section::Worktrees],
    ),
];

pub(crate) fn group_label(group: &str) -> &'static str {
    use crate::i18n::t;
    match group {
        "App" => t("settings.group.app"),
        "Agents" => t("settings.group.agents"),
        "Workspace" => t("settings.group.workspace"),
        _ => "",
    }
}

impl Section {
    pub(crate) const ALL: [Section; 12] = [
        Section::General,
        Section::Connections,
        Section::Appearance,
        Section::Keybindings,
        Section::Chat,
        Section::Providers,
        Section::Mcp,
        Section::Skills,
        Section::Monos,
        Section::Inbox,
        Section::Archive,
        Section::Worktrees,
    ];
    pub(crate) fn id(self) -> &'static str {
        match self {
            Section::General => "general",
            Section::Connections => "connections",
            Section::Appearance => "appearance",
            Section::Keybindings => "keybindings",
            Section::Chat => "chat",
            Section::Providers => "providers",
            Section::Mcp => "mcp",
            Section::Skills => "skills",
            Section::Monos => "monos",
            Section::Inbox => "inbox",
            Section::Archive => "archive",
            Section::Worktrees => "worktrees",
        }
    }
    pub(crate) fn en_label(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::Connections => "Connections",
            Section::Appearance => "Appearance",
            Section::Keybindings => "Keybindings",
            Section::Chat => "Chat",
            Section::Providers => "Providers",
            Section::Mcp => "MCP",
            Section::Skills => "Skills",
            Section::Monos => "Monos",
            Section::Inbox => "Inbox",
            Section::Archive => "Archive",
            Section::Worktrees => "Worktrees",
        }
    }
    pub(crate) fn label(self) -> &'static str {
        use crate::i18n::t;
        match self {
            Section::General => t("settings.section.general"),
            Section::Connections => t("settings.section.connections"),
            Section::Appearance => t("settings.section.appearance"),
            Section::Keybindings => t("settings.section.keybindings"),
            Section::Chat => t("settings.section.chat"),
            Section::Providers => t("settings.section.providers"),
            Section::Mcp => t("settings.section.mcp"),
            Section::Skills => t("settings.section.skills"),
            Section::Monos => t("settings.section.monos"),
            Section::Inbox => t("settings.section.inbox"),
            Section::Archive => t("settings.section.archive"),
            Section::Worktrees => t("settings.section.worktrees"),
        }
    }
    pub(crate) fn description(self) -> &'static str {
        use crate::i18n::t;
        match self {
            Section::General => t("settings.section.general.desc"),
            Section::Connections => t("settings.section.connections.desc"),
            Section::Appearance => t("settings.section.appearance.desc"),
            Section::Keybindings => t("settings.section.keybindings.desc"),
            Section::Chat => t("settings.section.chat.desc"),
            Section::Providers => t("settings.section.providers.desc"),
            Section::Mcp => t("settings.section.mcp.desc"),
            Section::Skills => t("settings.section.skills.desc"),
            Section::Monos => t("settings.section.monos.desc"),
            Section::Inbox => t("settings.section.inbox.desc"),
            Section::Archive => t("settings.section.archive.desc"),
            Section::Worktrees => t("settings.section.worktrees.desc"),
        }
    }
    fn keywords(self) -> &'static str {
        match self {
            Section::General => "version update sounds notifications notes rail",
            Section::Connections => "ssh remote host machine server environment always on",
            Section::Appearance => {
                "theme dark light color accent glass blur zoom scale wallpaper rail sidebar"
            }
            Section::Keybindings => "shortcut hotkey keyboard binding",
            Section::Chat => {
                "transcript composer prompt message diff review layout format save editor"
            }
            Section::Providers => {
                "account sign in login model harness claude codex gemini cli default hooks"
            }
            Section::Mcp => {
                "tools servers connections oauth authenticate login claude codex cursor opencode"
            }
            Section::Skills => "skill instructions prompt",
            Section::Monos => "mono resident agent mascot claim project title bar",
            Section::Inbox => {
                "github gitlab linear jira atlassian azure devops connect token integration"
            }
            Section::Archive => "archived restore delete hidden",
            Section::Worktrees => "git branch worktree working copy project create delete",
        }
    }
    /// SettingsRail.tsx's SECTION_ICONS.
    pub(crate) fn icon(self) -> &'static str {
        match self {
            Section::General => "sliders",
            Section::Connections => "internet",
            Section::Appearance => "palette",
            Section::Keybindings => "keyboard",
            Section::Chat => "message-square",
            Section::Providers => "bot",
            Section::Mcp => "globe",
            Section::Skills => "sparkles",
            Section::Monos => "ghost",
            Section::Inbox => "inbox-hi",
            Section::Archive => "archive",
            Section::Worktrees => "folder-tree",
        }
    }
}

/// SETTINGS_INDEX: (id, section, label, keywords).
pub(crate) const INDEX: &[(&str, Section, &str, &str)] = &[
    (
        "remote-machines",
        Section::Connections,
        "Your machines",
        "ssh remote connect host server environment",
    ),
    (
        "mobile-access",
        Section::Connections,
        "Your phones",
        "phone iphone android mobile app pair qr code device revoke remove testflight",
    ),
    (
        "mobile-remote",
        Section::Connections,
        "Connect away from home",
        "router port upnp nat remote address public hostname vpn wifi",
    ),
    (
        "mcp-servers",
        Section::Mcp,
        "MCP servers",
        "claude tools connections oauth authenticate login add remove",
    ),
    (
        "monos-enabled",
        Section::Monos,
        "Show monos",
        "mono agent rail hide",
    ),
    (
        "rail-monos-pinned",
        Section::Monos,
        "Pin monos to the icon rail",
        "mono rail compact collapsed icons top divider project picker",
    ),
    (
        "mono-list",
        Section::Monos,
        "Your monos",
        "mono reset soul name projects sessions sidebar visibility hidden show",
    ),
    (
        "project-worktrees",
        Section::Worktrees,
        "Project worktrees",
        "git branch working copy create delete manage",
    ),
    (
        "update",
        Section::General,
        "Version",
        "update upgrade release what's new build changelog",
    ),
    (
        "sounds",
        Section::General,
        "Sounds",
        "audio cue chime mute volume",
    ),
    (
        "notifications",
        Section::General,
        "Notifications",
        "notify alert toast permission reminder background",
    ),
    (
        "notes",
        Section::General,
        "Notes",
        "notebook markdown rail scratchpad",
    ),
    (
        "quick-composer",
        Section::General,
        "Quick composer",
        "spotlight global shortcut hotkey floating prompt anywhere",
    ),
    (
        "working-agents",
        Section::General,
        "Working agents",
        "live running sessions rail card",
    ),
    (
        "action-opens-terminal",
        Section::General,
        "Show terminal for actions",
        "actions commands run script dock background",
    ),
    (
        "terminal-placement",
        Section::General,
        "Terminal",
        "terminal placement dock bottom side right panel title bar tab shell focused layout",
    ),
    (
        "file-tabs",
        Section::General,
        "File tabs",
        "editor open top workspace normal session pane beside chat",
    ),
    (
        "file-word-wrap",
        Section::General,
        "Word wrap",
        "files editor long lines horizontal scroll wrapping",
    ),
    (
        "tab-animations",
        Section::General,
        "Tab animations",
        "motion open close resize transition",
    ),
    (
        "theme",
        Section::Appearance,
        "Theme",
        "dark light system appearance mode",
    ),
    (
        "wayland-window-decorations",
        Section::Appearance,
        "Wayland window decorations",
        "wayland linux compositor title bar titlebar border decorations minimize maximize close",
    ),
    (
        "workspace-theme",
        Section::Appearance,
        "Workspace theme",
        "workspace theme color colour text accent syntax scheme preset harbor moss ember orchid",
    ),
    (
        "accent-color",
        Section::Appearance,
        "Accent color",
        "highlight bubble send button tint",
    ),
    (
        "diff-colors",
        Section::Appearance,
        "Diff colors",
        "colorblind color blind accessibility added removed red green blue orange high contrast changes",
    ),
    ("hue", Section::Appearance, "Hue", "tint color chrome"),
    (
        "saturation",
        Section::Appearance,
        "Saturation",
        "tint color neutral grey gray",
    ),
    (
        "dark-lightness",
        Section::Appearance,
        "Dark-mode lightness",
        "black brightness contrast background",
    ),
    (
        "sidebar-opacity",
        Section::Appearance,
        "Sidebar opacity",
        "glass translucent transparency vibrancy",
    ),
    (
        "main-pane-glass",
        Section::Appearance,
        "Main pane glass",
        "translucent transparency body window",
    ),
    (
        "inset-layout",
        Section::Appearance,
        "Layout",
        "classic focused new preview sidebar navigation tabs inset workspace card rounded floating linear frame",
    ),
    (
        "interface-scale",
        Section::Appearance,
        "Interface scale",
        "zoom font size bigger smaller ui",
    ),
    (
        "collapsed-project-rail",
        Section::Appearance,
        "Collapsed project rail",
        "sidebar compact icons hidden navigation layout",
    ),
    (
        "show-excluded-files",
        Section::Appearance,
        "Show excluded files",
        "explorer gitignore ignored hidden files tree",
    ),
    (
        "chat-background",
        Section::Appearance,
        "Chat background",
        "wallpaper image picture opacity backdrop",
    ),
    (
        "transcript-layout",
        Section::Chat,
        "Transcript layout",
        "full width chat bubble message",
    ),
    (
        "anchor-prompts",
        Section::Chat,
        "Anchor prompts to top",
        "scroll position sticky message",
    ),
    (
        "paced-reveal",
        Section::Chat,
        "Smooth text reveal",
        "streaming pacing immediate latency performance animation",
    ),
    (
        "collapse-tool-groups",
        Section::Chat,
        "Collapse tool groups",
        "tool calls commands steps expand closed mobile compact activity",
    ),
    (
        "fold-finished-work",
        Section::Chat,
        "Fold finished work",
        "worked for collapse tool calls reply inline expanded history turns",
    ),
    (
        "model-controls",
        Section::Chat,
        "Model controls",
        "effort thinking reasoning fast service tier model picker composer",
    ),
    (
        "composer-autocorrect",
        Section::Chat,
        "Autocorrect",
        "spelling spell check autocorrect typo macos composer",
    ),
    (
        "composer-mascot",
        Section::Chat,
        "Composer mascot",
        "runner animation coin fun",
    ),
    (
        "format-on-save",
        Section::Chat,
        "Format on save",
        "prettier quotes editor save format",
    ),
    (
        "diff-view",
        Section::Chat,
        "Diff view",
        "unified editor review changes working tree",
    ),
    (
        "empty-session",
        Section::Chat,
        "Empty session",
        "ink dither trails ripple games pacman snake arcade fun",
    ),
    (
        "agent-clis",
        Section::Providers,
        "Agent CLIs",
        "codex opencode cursor grok pi omp fx hermes antigravity devin binary path",
    ),
    (
        "background-model",
        Section::Providers,
        "Background model",
        "title generation commit message branch worktree name pull request haiku fast small",
    ),
    (
        "provider-accounts",
        Section::Providers,
        "Provider accounts",
        "account sign in login rename remove delete credentials profile usage limit quota exhausted",
    ),
    (
        "show-remaining-usage",
        Section::Providers,
        "Show remaining usage",
        "usage limit meter bar left used quota percent",
    ),
    (
        "mask-emails",
        Section::Providers,
        "Mask account emails",
        "email privacy blur hide screenshot account",
    ),
    (
        "claude-hooks",
        Section::Providers,
        "Claude Code hooks",
        "pretooluse settings.json block command notification",
    ),
    (
        "claude-entrypoint",
        Section::Providers,
        "Identify as Monocode to Claude",
        "entrypoint sdk-cli label usage limit 5-hour window rate experimental",
    ),
    (
        "idle-agents",
        Section::Providers,
        "Keep idle agents ready",
        "memory ram cpu performance process warm park background",
    ),
    (
        "project-notifications",
        Section::Inbox,
        "Project notifications",
        "mute resume sounds banners reminders categories",
    ),
    (
        "github",
        Section::Inbox,
        "GitHub",
        "gh cli connect pull request sign in",
    ),
    (
        "gitlab",
        Section::Inbox,
        "GitLab",
        "token self-managed merge request connect",
    ),
    (
        "azuredevops",
        Section::Inbox,
        "ADO",
        "azure devops boards repos pull request pat organization connect",
    ),
    (
        "jira",
        Section::Inbox,
        "Jira",
        "atlassian cloud site email api token issues projects connect",
    ),
    (
        "linear",
        Section::Inbox,
        "Linear",
        "api key issues teams connect",
    ),
    (
        "show-archived",
        Section::Archive,
        "Show archived in the sidebar",
        "hidden conversations list",
    ),
];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SearchResult {
    pub section: Section,
    pub setting: Option<&'static str>,
    pub label: &'static str,
}

fn score(needle: &str, label: &str, keywords: &str) -> Option<f32> {
    let lower = label.to_lowercase();
    if lower.starts_with(needle) {
        Some(0.)
    } else if lower.contains(needle) {
        Some(1.)
    } else if keywords.to_lowercase().contains(needle) {
        Some(2.)
    } else {
        None
    }
}

fn setting_label(id: &str) -> &'static str {
    use crate::i18n::t;
    match id {
        "remote-machines" => t("settings.connections.title"),
        "mobile-access" => t("settings.mobile.title"),
        "mobile-remote" => t("settings.mobile.away_title"),
        "mcp-servers" => t("settings.model.mcp_servers"),
        "monos-enabled" => t("settings.model.monos_enabled"),
        "rail-monos-pinned" => t("settings.model.rail_monos_pinned"),
        "mono-list" => t("settings.model.mono_list"),
        "project-worktrees" => t("settings.model.project_worktrees"),
        "update" => t("settings.general.version.title"),
        "sounds" => t("settings.general.sounds.title"),
        "notifications" => t("settings.general.notifications.title"),
        "notes" => t("settings.general.notes.title"),
        "quick-composer" => t("settings.general.quick_composer.title"),
        "working-agents" => t("settings.general.working_agents.title"),
        "action-opens-terminal" => t("settings.general.action_terminal.title"),
        "terminal-placement" => t("settings.general.terminal.title"),
        "file-tabs" => t("settings.general.file_tabs.title"),
        "file-word-wrap" => t("settings.general.word_wrap.title"),
        "tab-animations" => t("settings.general.tab_animations.title"),
        "theme" => t("settings.appearance.theme"),
        "wayland-window-decorations" => t("settings.appearance.wayland"),
        "workspace-theme" => t("settings.appearance.workspace_theme"),
        "accent-color" => t("settings.appearance.accent"),
        "diff-colors" => t("settings.appearance.diff"),
        "hue" => t("settings.slider.hue"),
        "saturation" => t("settings.slider.saturation"),
        "dark-lightness" => t("settings.slider.dark_lightness"),
        "sidebar-opacity" => t("settings.slider.sidebar_opacity"),
        "main-pane-glass" => t("settings.appearance.main_glass"),
        "inset-layout" => t("settings.appearance.layout"),
        "interface-scale" => t("settings.appearance.scale"),
        "collapsed-project-rail" => t("settings.model.collapsed_project_rail"),
        "show-excluded-files" => t("settings.appearance.excluded"),
        "chat-background" => t("settings.appearance.background"),
        "transcript-layout" => t("settings.chat.transcript_layout.title"),
        "anchor-prompts" => t("settings.chat.anchor_prompts.title"),
        "paced-reveal" => t("settings.chat.paced_reveal.title"),
        "collapse-tool-groups" => t("settings.chat.collapse_tool_groups.title"),
        "fold-finished-work" => t("settings.chat.fold_finished_work.title"),
        "model-controls" => t("settings.chat.model_controls.title"),
        "composer-autocorrect" => t("settings.chat.autocorrect.title"),
        "composer-mascot" => t("settings.chat.composer_mascot.title"),
        "format-on-save" => t("settings.chat.format_on_save.title"),
        "diff-view" => t("settings.chat.diff_view.title"),
        "empty-session" => t("settings.chat.empty_session.title"),
        "agent-clis" => t("settings.providers.group.agent_clis"),
        "background-model" => t("settings.providers.background_model.title"),
        "provider-accounts" => t("settings.model.provider_accounts"),
        "show-remaining-usage" => t("settings.providers.show_remaining_usage.title"),
        "mask-emails" => t("settings.providers.mask_emails.title"),
        "claude-hooks" => t("settings.providers.claude_hooks.title"),
        "claude-entrypoint" => t("settings.providers.claude_entrypoint.aria"),
        "idle-agents" => t("settings.providers.idle_agents.title"),
        "project-notifications" => t("settings.model.project_notifications"),
        "show-archived" => t("settings.model.show_archived"),
        "github" => "GitHub",
        "gitlab" => "GitLab",
        "azuredevops" => "ADO",
        "jira" => "Jira",
        "linear" => "Linear",
        _ => "其他设置",
    }
}

/// searchSettings: individual settings first, then whole sections.
pub(crate) fn search(query: &str, compositor: &str) -> Vec<SearchResult> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(f32, SearchResult)> = Vec::new();
    for &(id, section, en_label, keywords) in INDEX {
        if id == "wayland-window-decorations" && compositor != "Wayland" {
            continue;
        }
        let label = setting_label(id);
        let best = score(&needle, label, keywords)
            .into_iter()
            .chain(score(&needle, en_label, keywords))
            .min_by(|a, b| a.total_cmp(b));
        if let Some(s) = best {
            scored.push((
                s,
                SearchResult {
                    section,
                    setting: Some(id),
                    label,
                },
            ));
        }
    }
    for section in Section::ALL {
        let keywords = format!("{} {}", section.description(), section.keywords());
        let label = section.label();
        let best = score(&needle, label, &keywords)
            .into_iter()
            .chain(score(&needle, section.en_label(), &keywords))
            .min_by(|a, b| a.total_cmp(b));
        if let Some(s) = best {
            scored.push((
                s + 0.5,
                SearchResult {
                    section,
                    setting: None,
                    label,
                },
            ));
        }
    }
    scored.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| a.1.label.to_lowercase().cmp(&b.1.label.to_lowercase()))
    });
    scored.into_iter().take(8).map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wayland_decorations_are_searchable_only_on_wayland() {
        for query in ["Wayland", "window decorations", "compositor", "title bar"] {
            let results = search(query, "Wayland");
            let result = results
                .iter()
                .find(|r| r.setting == Some("wayland-window-decorations"))
                .unwrap();
            assert_eq!(result.section, Section::Appearance);
            for compositor in ["X11", "Headless", ""] {
                assert!(
                    search(query, compositor)
                        .iter()
                        .all(|r| r.setting != Some("wayland-window-decorations"))
                );
            }
        }
    }

    #[test]
    fn rows_win_their_own_name_and_shared_appearance_rows_are_searchable() {
        let results = search("theme", "Wayland");
        assert_eq!(results[0].setting, Some("theme"));
        assert_eq!(results[1].setting, Some("workspace-theme"));
        assert!(
            search("hue", "Wayland")
                .iter()
                .any(|r| r.setting == Some("hue"))
        );
        assert!(
            search("workspace theme", "Wayland")
                .iter()
                .any(|r| r.setting == Some("workspace-theme"))
        );
        let pages = search("archive", "Wayland");
        assert!(
            pages
                .iter()
                .any(|r| r.section == Section::Archive && r.setting.is_none())
        );
    }
}
