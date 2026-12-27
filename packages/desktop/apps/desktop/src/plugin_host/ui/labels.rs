use opencode_i18n::t;

use crate::plugin_host::{Life, Plugin, Tier, sources};

pub(crate) fn name(plugin: &Plugin) -> &str {
    if plugin.tier != Tier::Bundled {
        return &plugin.manifest.name;
    }
    match plugin.manifest.id.as_str() {
        "browser" => t!("plugin.browser.tab.title"),
        "btw" => t!("rune.plugins.builtin.btw.name"),
        "context" => t!("command.category.context"),
        "debug" => t!("rune.plugins.builtin.debug.name"),
        "details" => t!("plugin.details.title"),
        "file" => t!("desktop.dialog.files"),
        "goal" => t!("rune.plugins.builtin.goal.name"),
        "media" => t!("rune.plugins.builtin.media.name"),
        "pairing" => t!("rune.plugins.builtin.pairing.name"),
        "review" => t!("plugin.review.tab.title"),
        "sources" => t!("ui.sources.title"),
        "terminal" => t!("plugin.terminal.tab.title"),
        "updater" => t!("rune.plugins.builtin.updater.name"),
        "usage" => t!("usage.title"),
        _ => &plugin.manifest.name,
    }
}

pub(crate) fn description(plugin: &Plugin) -> Option<&str> {
    if plugin.tier != Tier::Bundled {
        return plugin.manifest.description.as_deref();
    }
    Some(match plugin.manifest.id.as_str() {
        "browser" => t!("rune.plugins.builtin.browser.description"),
        "btw" => t!("rune.plugins.builtin.btw.description"),
        "context" => t!("rune.plugins.builtin.context.description"),
        "debug" => t!("rune.plugins.builtin.debug.description"),
        "details" => t!("rune.plugins.builtin.details.description"),
        "file" => t!("rune.plugins.builtin.file.description"),
        "goal" => t!("rune.plugins.builtin.goal.description"),
        "media" => t!("rune.plugins.builtin.media.description"),
        "microsoft-office" => t!("rune.plugins.builtin.microsoft-office.description"),
        "pairing" => t!("rune.plugins.builtin.pairing.description"),
        "review" => t!("rune.plugins.builtin.review.description"),
        "rune-ui" => t!("rune.plugins.builtin.rune-ui.description"),
        "sources" => t!("rune.plugins.builtin.sources.description"),
        "ssh" => t!("rune.plugins.builtin.ssh.description"),
        "terminal" => t!("rune.plugins.builtin.terminal.description"),
        "updater" => t!("rune.plugins.builtin.updater.description"),
        "usage" => t!("rune.plugins.builtin.usage.description"),
        "wsl" => t!("rune.plugins.builtin.wsl.description"),
        _ => return plugin.manifest.description.as_deref(),
    })
}

pub(crate) fn tier(tier: Tier) -> &'static str {
    match tier {
        Tier::Dev => t!("rune.plugins.tier.dev"),
        Tier::Override => t!("rune.plugins.tier.override"),
        Tier::Bundled => t!("settings.plugins.builtin"),
        Tier::User => t!("rune.plugins.tier.installed"),
        Tier::Package => t!("rune.plugins.tier.package"),
    }
}

pub(crate) fn status(life: &Life) -> &'static str {
    match life {
        Life::Discovered => t!("rune.plugins.status.found"),
        Life::Refused(_) => t!("rune.plugins.status.notLoaded"),
        Life::AwaitingTrust => t!("rune.plugins.status.pendingApproval"),
        Life::Disabled => t!("rune.plugins.inspector.status.off"),
        Life::Dormant | Life::Running(_) => t!("rune.plugins.inspector.status.on"),
        Life::Loading => t!("settings.plugins.status.loading"),
        Life::Reloading(_) => t!("rune.plugins.inspector.status.reloading"),
        Life::Errored { .. } => t!("settings.plugins.status.failed"),
    }
}

pub(crate) fn origin(plugin: &Plugin) -> String {
    plugin.origin.dir().map_or_else(
        || t!("rune.plugins.origin.bundled").to_owned(),
        |dir| dir.display().to_string(),
    )
}

/// 更新插件尚未启动时，设置搜索使用与插件页面相同的翻译。
pub(crate) fn search_text(plugin: &Plugin, id: &str) -> Option<(&'static str, &'static str)> {
    if plugin.tier != Tier::Bundled || plugin.manifest.id != "updater" {
        return None;
    }
    let prefix = match id {
        "settings-release-notes" => "releaseNotes",
        "settings-auto-check" => "autoCheck",
        "settings-install-on-quit" => "installOnQuit",
        "settings-check-updates" => "check",
        _ => return None,
    };
    let message = |field: &str| {
        sources::builtin_message("updater", opencode_i18n::locale().id(), &format!("{prefix}.{field}"))
    };
    Some((message("title")?, message("description")?))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn cancelled(command: &str, reason: &str) -> String {
    let detail;
    let reason = match reason {
        "switched sessions before plugin finished loading" => t!("rune.command.cancelReason.changedSession"),
        "command was unavailable when plugin finished loading" => t!("rune.command.cancelReason.unavailable"),
        "plugin stopped before replay" => t!("rune.command.cancelReason.stopped"),
        "plugin load superseded" => t!("rune.command.cancelReason.superseded"),
        "plugin failed to load" => t!("rune.command.cancelReason.failed"),
        "plugin stopped loading" => t!("rune.command.cancelReason.aborted"),
        "plugin disabled" => t!("rune.command.cancelReason.disabled"),
        "plugin requires trust" => t!("rune.command.cancelReason.trust"),
        "plugin removed while loading" => t!("rune.command.cancelReason.removed"),
        "plugin failed to start" => t!("rune.command.cancelReason.startFailed"),
        "plugin replaced" => t!("rune.command.cancelReason.replaced"),
        other => match other.strip_prefix("plugin failed to load: ") {
            Some(error) => {
                detail = t!("rune.command.cancelReason.failedDetail", error = error);
                &detail
            }
            None => other,
        },
    };
    t!("rune.command.cancelledDetail", command = command, reason = reason)
}
