//! Settings › Experimental (`settings/experimental/experimental.tsx`): Rune's own Readability, Styled menus (macOS) and Snooze tabs; then the host's Developer section (Rewind).

use opencode_i18n::{I18N, Key, key, t};
use opencode_ui::palette::Pal;
use opencode_ui::popup::PopupHost;
use rune::{El, col};

use opencode_kit::servers::ServerKey;

use super::{header, page};
use crate::host::SettingsHost;
use crate::jobs::{SettingsJob, SettingsRequest};
use crate::preferences::{self, PreferenceKey, PreferencePage, PreferenceRow};
use crate::{Settings, list};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerFlag {
    McpApps,
    HomeMemory,
    SideThreads,
    ToolUpdates,
}

pub(crate) struct FlagRow {
    pub flag: ServerFlag,
    pub target: &'static str,
    control: &'static str,
    pub title: Key,
    pub description: Key,
    pub keywords: &'static str,
}

pub(crate) const FLAG_ROWS: &[FlagRow] = &[
    FlagRow {
        flag: ServerFlag::McpApps,
        target: "settings-mcp-apps",
        control: "mcp-apps-switch",
        title: key!("rune.settings.experimental.row.mcpApps.title"),
        description: key!("rune.settings.experimental.row.mcpApps.description"),
        keywords: "mcp apps interactive views ui tools widgets",
    },
    FlagRow {
        flag: ServerFlag::HomeMemory,
        target: "settings-home-memory",
        control: "home-memory-switch",
        title: key!("rune.settings.experimental.row.homeMemory.title"),
        description: key!("rune.settings.experimental.row.homeMemory.description"),
        keywords: "home_memory long term memory automatic update",
    },
    FlagRow {
        flag: ServerFlag::SideThreads,
        target: "settings-side-threads",
        control: "side-threads-switch",
        title: key!("rune.settings.experimental.row.sideThreads.title"),
        description: key!("rune.settings.experimental.row.sideThreads.description"),
        keywords: "side_threads /btw /side handoff 旁支对话",
    },
    FlagRow {
        flag: ServerFlag::ToolUpdates,
        target: "settings-tool-updates",
        control: "tool-updates-switch",
        title: key!("rune.settings.experimental.row.toolUpdates.title"),
        description: key!("rune.settings.experimental.row.toolUpdates.description"),
        keywords: "tool_updates mcp prompt cache 动态工具更新",
    },
];

impl ServerFlag {
    pub fn key(self) -> &'static str {
        match self {
            Self::McpApps => "mcp_apps",
            Self::HomeMemory => "home_memory",
            Self::SideThreads => "side_threads",
            Self::ToolUpdates => "tool_updates",
        }
    }

    pub(crate) fn visible(self, host: &dyn SettingsHost) -> bool {
        match self {
            Self::HomeMemory => cfg!(not(target_arch = "wasm32")),
            Self::McpApps | Self::SideThreads | Self::ToolUpdates => host.can_write() && flag_value(host, self).is_some(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FlagState {
    #[default]
    Idle,
    Saving {
        server: ServerKey,
        optimistic: bool,
    },
}

pub enum FlagEvent {
    Toggle { server: ServerKey, value: bool },
    Saved { server: ServerKey },
}

pub fn step_flag(state: &mut FlagState, event: FlagEvent) {
    match event {
        FlagEvent::Toggle { server, value } => {
            *state = FlagState::Saving { server, optimistic: value };
        }
        FlagEvent::Saved { server } => {
            if matches!(state, FlagState::Saving { server: s, .. } if *s == server) {
                *state = FlagState::Idle;
            }
        }
    }
}

fn flag_value(s: &dyn SettingsHost, flag: ServerFlag) -> Option<bool> {
    let server = s.active_server_key();
    if let FlagState::Saving { server: saving, optimistic } = &s.settings_pages().flags[flag as usize]
        && *saving == server
    {
        return Some(*optimistic);
    }
    s.experimental_flag(&server, flag)
}

fn toggle_flag(host: &mut dyn SettingsHost, flag: ServerFlag) {
    if !host.can_write() {
        return;
    }
    let Some(current) = flag_value(host, flag) else {
        host.toast_say(t!("common.requestFailed").into(), t!("rune.settings.experimental.flagUnavailable").into());
        return;
    };
    let server = host.active_server_key();
    let state = &mut host.settings_pages_mut().flags[flag as usize];
    if matches!(state, FlagState::Saving { .. }) {
        return;
    }
    step_flag(state, FlagEvent::Toggle { server: server.clone(), value: !current });
    host.spawn_job(SettingsJob::ForServer {
        server: server.clone(),
        request: SettingsRequest::SetFlag { key: server, flag, value: !current },
    });
}

const fn exp_switch(
    target: &'static str,
    control: &'static str,
    title: opencode_i18n::Key,
    description: opencode_i18n::Key,
    get: fn(&Settings) -> bool,
    write: fn(&mut Settings, bool),
    keywords: &'static str,
) -> PreferenceRow {
    PreferenceRow::switch(PreferencePage::Experimental, PreferenceKey::new(target, control), title, description, get, write).keywords(keywords)
}

/// Static descriptors shared between the Experimental page and Settings search (`search::index`).
pub const PREFERENCES: &[PreferenceRow] = &[
    exp_switch("settings-new-code-mode-timeline", "new-code-mode-timeline-switch", key!("settings.experimental.row.newCodeModeTimeline.title"), key!("settings.experimental.row.newCodeModeTimeline.description"), Settings::new_code_mode_timeline, |x, on| x.new_code_mode_timeline = Some(on), "new code mode timeline flatten execute scripts tools"),
    exp_switch("settings-transcript-media", "transcript-media-switch", key!("settings.experimental.row.transcriptMedia.title"), key!("settings.experimental.row.transcriptMedia.description"), Settings::transcript_media, |x, on| x.transcript_media = Some(on), "media images video audio gallery screenshots timeline transcript"),
    exp_switch("settings-model-roles", "model-roles-switch", key!("settings.experimental.row.modelRoles.title"), key!("settings.experimental.row.modelRoles.description"), Settings::model_roles, |x, on| x.model_roles = Some(on), "roles subagents general explore title model overrides"),
    exp_switch("settings-timeline-tiles", "timeline-tiles-switch", key!("rune.settings.experimental.row.timelineTiles.title"), key!("rune.settings.experimental.row.timelineTiles.description"), Settings::timeline_tiles, |x, on| x.timeline_tiles = Some(on), "timeline icon tiles squircle pip subagent script shell notice"),
    exp_switch("settings-readability", "readability-switch", key!("rune.settings.experimental.row.readability.title"), key!("rune.settings.experimental.row.readability.description"), Settings::readability, |x, on| x.readability = Some(on), "readability contrast line width measure typography halation font"),
    exp_switch("settings-snooze-tabs", "snooze-tabs-switch", key!("rune.settings.experimental.row.snoozeTabs.title"), key!("rune.settings.experimental.row.snoozeTabs.description"), Settings::snooze_tabs, |x, on| x.snooze_tabs = Some(on), "snooze later remind hide tabs away come back timer"),
    exp_switch("settings-sources", "sources-switch", key!("rune.settings.experimental.row.sources.title"), key!("rune.settings.experimental.row.sources.description"), Settings::sources, |x, on| x.sources = Some(on), "sources web search citations pages links"),
    exp_switch("settings-find-previews", "find-previews-switch", key!("rune.settings.experimental.row.findPreviews.title"), key!("rune.settings.experimental.row.findPreviews.description"), Settings::find_previews, |x, on| x.find_previews = Some(on), "find search preview matches results wheel marker rail jump"),
    exp_switch("settings-unified-search", "unified-search-switch", key!("rune.settings.experimental.row.unifiedSearch.title"), key!("rune.settings.experimental.row.unifiedSearch.description"), Settings::unified_search, |x, on| x.unified_search = Some(on), "unified search palette sessions projects commands archived tabs filter"),
    #[cfg(target_os = "macos")]
    exp_switch("settings-styled-menus", "styled-menus-switch", key!("rune.settings.experimental.row.styledMenus.title"), key!("rune.settings.experimental.row.styledMenus.description"), Settings::styled_menus, |x, on| x.styled_menus = Some(on), "styled menus drawn popover native nsmenu context menu"),
];

pub fn view<H: SettingsHost + PopupHost + 'static>(s: &H, p: &Pal) -> El {
    let mut rows = preferences::render_rows(s, p, PREFERENCES);
    let mut insert_at = usize::from(rows.first().is_some_and(|(k, _)| *k == "settings-question-composer"));
    for &FlagRow { flag, target, control: id, title, description, .. } in FLAG_ROWS {
        if !flag.visible(s) {
            continue;
        }
        let value = flag_value(s, flag);
        let description = match value {
            None => t!("rune.settings.experimental.flagUnavailable"),
            Some(_) if !s.can_write() => t!("rune.jobs.readOnly"),
            Some(_) => I18N.text(description),
        };
        let control = crate::switch_with_disabled(p, id, value.unwrap_or(false), !s.can_write())
            .on_press(move |host: &mut H| toggle_flag(host, flag));
        let row = crate::setting(p, target, I18N.text(title), description, control);
        rows.insert(insert_at, (target, row));
        insert_at += 1;
    }
    let developer = s.developer_section(p).map(|section| super::revealable(s, p, "record-glitches", 0.0, section));
    let body = col()
        .w_full()
        .gap(32.0)
        .child(list(p, "experimental-list", super::rows(s, p, 20.0, rows)))
        .children(developer);
    page(p, "settings-experimental-page", header(p, t!("settings.tab.experimental"), t!("settings.experimental.description")), body)
}
