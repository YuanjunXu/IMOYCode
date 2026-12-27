//! The display language, as Desktop's language provider has it (`runtime/i18n/language.tsx`):
//! Settings › Preferences › Language picks one of Desktop's locales (`opencode_i18n::locales`),
//! and until one is picked the system's preferred languages choose (`detectLocale`). A pick
//! switches every window at once: each rebuilds its memoized rows on its next poll.

#![forbid(unsafe_code)]

use rune::Tx;

pub use super::adapter::{
    language_poll as poll, language_set as set, language_sync_setting as sync_setting,
};
use super::host::{self, AppearanceHost};

/// The locale this window's view last built in.
#[derive(Debug, Default)]
pub struct Applied(Option<usize>);

/// Makes the saved language current, else `--language <id>`, else the system's; a headless run
/// with neither stays in English, so captures don't follow the machine they run on.
pub(super) fn apply_host(host: &mut dyn AppearanceHost) {
    if let Some(id) = super::cli_arg("--language") {
        host.settings_mut().language = Some(id);
    }
    let id = match &host.settings().language {
        Some(id) => id.as_str(),
        None if rune::is_headless() => "en",
        None => opencode_i18n::detect(),
    };
    opencode_i18n::set_locale(id);
    host.applied_language_mut().0 = Some(opencode_i18n::I18N.locale());
    rune::set_labels(label);
    sync_runtime_locale(host);
}

/// Settings' Language row: saves `id` and switches to it, the macOS menu bar included.
pub(super) fn set_host(host: &mut dyn AppearanceHost, id: &str) {
    if opencode_i18n::locales().iter().all(|l| l.id() != id) {
        return;
    }
    let id = id.to_owned();
    if opencode_i18n::set_locale(&id) {
        sync_runtime_locale(host);
        host.refresh_menubar();
        host.wake_all_windows();
    }
    host::change_settings(host, |x| x.language = Some(id));
}

/// Applies a live `settings.language` change (including `None` resetting to the system locale),
/// refreshing runtime labels, the menu bar, memoized views, and waking sibling windows.
pub(super) fn sync_setting_host(host: &mut dyn AppearanceHost, tx: &mut Tx) {
    let id = match &host.settings().language {
        Some(id) => id.as_str(),
        None if rune::is_headless() => "en",
        None => opencode_i18n::detect(),
    };
    let changed = opencode_i18n::set_locale(id);
    sync_runtime_locale(host);
    host.refresh_menubar();
    let _ = poll_host(host, tx);
    if changed {
        host.wake_all_windows();
    }
}

fn sync_runtime_locale(host: &dyn AppearanceHost) {
    text_language();
    rune::labels::set_locale(opencode_i18n::t!("intl.names.locale"));
    // Rune's native menus (text fields', Windows' window menu, macOS's) read the language's way.
    rune::labels::set_direction(host.ui_direction());
}

/// Sets Rune's text-shaping and fallback language, preserving a matching-script OS regional
/// subtag (such as `zh-Hant-HK` or `zh-Hans-SG`) so script-only UI catalogs do not collapse
/// regional Han glyph preferences (for example `PingFang HK` to `PingFang TC`).
fn text_language() {
    const HANT_REGIONS: &[&str] = &["HK", "MO", "TW"];
    const HANS_REGIONS: &[&str] = &["CN", "SG"];

    let tag = opencode_i18n::locale().tag();
    let (script, implied) = match tag {
        "zh-Hant" => ("Hant", HANT_REGIONS),
        "zh-Hans" => ("Hans", HANS_REGIONS),
        _ => {
            rune::text::set_language(Some(tag));
            return;
        }
    };
    let languages = rune::system_languages();
    if let Some(region) = languages
        .iter()
        .find_map(|candidate| matching_zh_region(candidate, script, implied))
    {
        let regional = format!("{tag}-{}", region.to_ascii_uppercase());
        rune::text::set_language(Some(&regional));
    } else {
        rune::text::set_language(Some(tag));
    }
}

/// Returns `candidate`'s BCP-47 region subtag when `candidate` is a Chinese tag matching
/// `script` (`"Hant"` or `"Hans"`) with a region in `regions`, ignoring ASCII case and accepting
/// `-` or `_` separators. Both explicit-script and region-only tags are restricted to `regions`
/// because Rune's Han fallback resolves region before script (so `zh-Hans-HK` must not pick
/// Traditional fonts on a Simplified UI, nor `zh-Hant-SG` pick Simplified fonts on Traditional).
fn matching_zh_region<'a>(candidate: &'a str, script: &str, regions: &[&str]) -> Option<&'a str> {
    let mut parts = candidate.split(['-', '_']);
    if !parts.next()?.eq_ignore_ascii_case("zh") {
        return None;
    }
    let second = parts.next()?;
    let region = if second.eq_ignore_ascii_case(script) {
        parts.next()?
    } else {
        second
    };
    regions
        .iter()
        .any(|allowed| region.eq_ignore_ascii_case(allowed))
        .then_some(region)
}

/// 原生菜单、窗口控件和辅助功能标签随界面语言切换。
fn label(label: rune::Label<'_>) -> Option<String> {
    let key = match label {
        rune::Label::Language(tag) => return Some(opencode_i18n::names::language_name(tag)),
        rune::Label::Cut => opencode_i18n::key!("desktop.menu.cut"),
        rune::Label::Copy => opencode_i18n::key!("desktop.menu.copy"),
        rune::Label::Paste => opencode_i18n::key!("desktop.menu.paste"),
        rune::Label::SelectAll => opencode_i18n::key!("desktop.menu.selectAll"),
        rune::Label::Undo => opencode_i18n::key!("desktop.menu.undo"),
        rune::Label::Redo => opencode_i18n::key!("desktop.menu.redo"),
        rune::Label::Spellcheck => opencode_i18n::key!("desktop.contextMenu.spellcheck"),
        rune::Label::SpellcheckLanguages => opencode_i18n::key!("desktop.contextMenu.spellcheckLanguages"),
        rune::Label::LearnSpelling => opencode_i18n::key!("rune.browser.menu.addWord"),
        rune::Label::NoGuesses => opencode_i18n::key!("rune.menu.noGuesses"),
        rune::Label::Minimize => opencode_i18n::key!("desktop.menu.minimize"),
        rune::Label::Maximize => opencode_i18n::key!("desktop.menu.maximize"),
        rune::Label::Restore => opencode_i18n::key!("rune.menu.restore"),
        rune::Label::Zoom => opencode_i18n::key!("plugin.browser.zoom.label"),
        rune::Label::Close => opencode_i18n::key!("common.close"),
        rune::Label::BringAllToFront => opencode_i18n::key!("rune.menu.bringAllToFront"),
        rune::Label::StartDictation => opencode_i18n::key!("rune.menu.startDictation"),
        rune::Label::EmojiAndSymbols => opencode_i18n::key!("rune.menu.emojiAndSymbols"),
        rune::Label::SpellingAndGrammar => opencode_i18n::key!("rune.menu.spellingAndGrammar"),
        rune::Label::CheckSpellingWhileTyping => opencode_i18n::key!("rune.menu.checkSpellingWhileTyping"),
        rune::Label::Substitutions => opencode_i18n::key!("rune.menu.substitutions"),
        rune::Label::SmartQuotes => opencode_i18n::key!("rune.menu.smartQuotes"),
        rune::Label::SmartDashes => opencode_i18n::key!("rune.menu.smartDashes"),
        rune::Label::TextReplacement => opencode_i18n::key!("rune.menu.textReplacement"),
        rune::Label::About(app) => return Some(opencode_i18n::t!("rune.menu.about", app = app)),
        rune::Label::Services => opencode_i18n::key!("rune.menu.services"),
        rune::Label::Hide(app) => return Some(opencode_i18n::t!("rune.menu.hide", app = app)),
        rune::Label::HideOthers => opencode_i18n::key!("rune.menu.hideOthers"),
        rune::Label::ShowAll => opencode_i18n::key!("rune.menu.showAll"),
        rune::Label::Quit(app) => return Some(opencode_i18n::t!("rune.menu.quit", app = app)),
        rune::Label::MoreNestedLines(n) => return Some(opencode_i18n::plural!("rune.markdown.moreNestedLines", n)),
        rune::Label::OpenLink => opencode_i18n::key!("rune.link.menu.open"),
        rune::Label::CopyLink => opencode_i18n::key!("rune.link.menu.copy"),
        rune::Label::SaveImageAs => opencode_i18n::key!("rune.browser.menu.saveImage"),
        rune::Label::CopyImage => opencode_i18n::key!("rune.browser.menu.copyImage"),
        rune::Label::CopyImageAddress => opencode_i18n::key!("rune.browser.menu.copyImageAddress"),
        rune::Label::Key("Alt") => opencode_i18n::key!("common.key.alt"),
        rune::Label::Key("Backspace") => opencode_i18n::key!("common.key.backspace"),
        rune::Label::Key("Ctrl") => opencode_i18n::key!("common.key.ctrl"),
        rune::Label::Key("Delete") => opencode_i18n::key!("common.key.delete"),
        rune::Label::Key("End") => opencode_i18n::key!("common.key.end"),
        rune::Label::Key("Enter") => opencode_i18n::key!("common.key.enter"),
        rune::Label::Key("ESC") => opencode_i18n::key!("common.key.esc"),
        rune::Label::Key("Home") => opencode_i18n::key!("common.key.home"),
        rune::Label::Key("Insert") => opencode_i18n::key!("common.key.insert"),
        rune::Label::Key("Meta") => opencode_i18n::key!("common.key.meta"),
        rune::Label::Key("Page Down") => opencode_i18n::key!("common.key.pageDown"),
        rune::Label::Key("Page Up") => opencode_i18n::key!("common.key.pageUp"),
        rune::Label::Key("Shift") => opencode_i18n::key!("common.key.shift"),
        rune::Label::Key("Space") => opencode_i18n::key!("common.key.space"),
        rune::Label::Key("Tab") => opencode_i18n::key!("common.key.tab"),
        rune::Label::Clear => opencode_i18n::key!("common.clear"),
        rune::Label::CloseTab => opencode_i18n::key!("common.closeTab"),
        rune::Label::Working => opencode_i18n::key!("rune.a11y.working"),
        rune::Label::NeedsAttention => opencode_i18n::key!("sidebar.recent.group.status.attention"),
        rune::Label::Unread => opencode_i18n::key!("navigation.status.unread"),
        rune::Label::Failed => opencode_i18n::key!("navigation.status.failed"),
        rune::Label::Saved => opencode_i18n::key!("rune.mediaTool.saved"),
        rune::Label::Loading => opencode_i18n::key!("common.loading"),
        rune::Label::Search(Some(name)) if !name.is_empty() => {
            return Some(opencode_i18n::t!("rune.a11y.searchNamed", name = name));
        }
        rune::Label::Search(_) => opencode_i18n::key!("common.search.placeholder"),
        rune::Label::ZoomIn => opencode_i18n::key!("desktop.menu.zoomIn"),
        rune::Label::ZoomOut => opencode_i18n::key!("desktop.menu.zoomOut"),
        rune::Label::ZoomToFit => opencode_i18n::key!("ui.imagePreview.zoomToFit"),
        rune::Label::ContextMenu => opencode_i18n::key!("rune.a11y.contextMenu"),
        rune::Label::MoveUp => opencode_i18n::key!("sidebar.recent.moveUp"),
        rune::Label::MoveDown => opencode_i18n::key!("sidebar.recent.moveDown"),
        rune::Label::PreviousMatch => opencode_i18n::key!("plugin.browser.find.previous"),
        rune::Label::NextMatch => opencode_i18n::key!("plugin.browser.find.next"),
        rune::Label::NoMatches => opencode_i18n::key!("session.search.noResults"),
        rune::Label::MatchCount(current, total) => {
            return Some(opencode_i18n::t!("rune.a11y.matchCount", current = current, total = total));
        }
        rune::Label::ExpandFold(line) => return Some(opencode_i18n::t!("rune.a11y.expandFold", line = line)),
        rune::Label::CollapseFold(line) => return Some(opencode_i18n::t!("rune.a11y.collapseFold", line = line)),
        rune::Label::TextInput => opencode_i18n::key!("rune.a11y.textInput"),
        rune::Label::PasswordInput => opencode_i18n::key!("rune.a11y.passwordInput"),
        rune::Label::ResizeColumn(column) => return Some(opencode_i18n::t!("rune.a11y.resizeColumn", column = column)),
        rune::Label::ResizeColumnHint => opencode_i18n::key!("rune.a11y.resizeColumnHint"),
        rune::Label::Cancel => opencode_i18n::key!("common.cancel"),
        rune::Label::Menu("File") => opencode_i18n::key!("desktop.menu.file"),
        rune::Label::Menu("Edit") => opencode_i18n::key!("desktop.menu.edit"),
        rune::Label::Menu("View") => opencode_i18n::key!("desktop.menu.view"),
        rune::Label::Menu("Go") => opencode_i18n::key!("desktop.menu.go"),
        rune::Label::Menu("Window") => opencode_i18n::key!("desktop.menu.window"),
        rune::Label::Menu("Help") => opencode_i18n::key!("desktop.menu.help"),
        _ => return None,
    };
    Some(opencode_i18n::I18N.text(key).to_owned())
}

/// A switch made in any window: rebuilds this window's memoized subtrees, which keep the strings
/// they were built with.
pub(super) fn poll_host(host: &mut dyn AppearanceHost, tx: &mut Tx) -> bool {
    let now = opencode_i18n::I18N.locale();
    if host.applied_language().0 == Some(now) {
        return false;
    }
    let first = host.applied_language().0.is_none();
    host.applied_language_mut().0 = Some(now);
    if first {
        return false;
    }
    sync_runtime_locale(host);
    host.refresh_menubar();
    if host.is_settings_window() {
        tx.set_title(host.settings_window_title());
    }
    tx.invalidate_memos_by_prefix("");
    host.notify_locale_changed();
    true
}
