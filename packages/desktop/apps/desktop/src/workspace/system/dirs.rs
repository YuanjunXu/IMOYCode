//! IMOY 桌面数据按发布渠道隔离，显式的 RUNE_DIRS_ROOT 供独立运行使用。

use std::path::PathBuf;
use std::sync::OnceLock;

use rune::dirs::AppDirs;

use crate::App;

const APP_ID: &str = "imoy-desktop";
const DEBUG_APP_ID: &str = "imoy-desktop.debug";

/// The app's folders, for code that removes them (`install`).
pub(crate) fn app() -> Option<&'static AppDirs> {
    static DIRS: OnceLock<Option<AppDirs>> = OnceLock::new();
    DIRS.get_or_init(|| {
        let dirs = AppDirs::new(APP_ID)?;
        // A `RUNE_DIRS_ROOT` run is apart already, and the harness seeds `imoy-desktop` there.
        if dirs.is_rooted() {
            return Some(dirs);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let root = opencode_kit::local_service::imoy_home(|k| std::env::var_os(k))?;
            let id = if cfg!(debug_assertions) {
                DEBUG_APP_ID
            } else {
                release_id()
            };
            Some(AppDirs::rooted(root.join("desktop"), id))
        }
        #[cfg(target_arch = "wasm32")]
        Some(dirs)
    })
    .as_ref()
}

/// A release build's folders' name: `imoy-desktop`, or a pull request's build's own
/// `imoy-desktop.pr-<N>` (its bundle id, `com.imoy.rune.pr.<N>`, is set at build time).
fn release_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(pr_id)
}

fn pr_id() -> String {
    let pr = option_env!("IMOY_RUNE_BUNDLE_ID").and_then(|id| {
        id.strip_prefix("com.imoy.desktop.pr.")
            .or_else(|| id.strip_prefix("com.imoy.rune.pr."))
    });
    match pr {
        Some(n) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => format!("{APP_ID}.pr-{n}"),
        // Stable and beta are apps of their own beside dev's (`win_install::side_by_side`), each
        // with its own `userData` as OpenCode Desktop's channels have; dev keeps `imoy-desktop`.
        _ => match option_env!("IMOY_RUNE_BUILD_CHANNEL") {
            Some(c @ ("stable" | "beta")) => format!("{APP_ID}.{c}"),
            _ => APP_ID.to_owned(),
        },
    }
}

/// Whether `RUNE_DIRS_ROOT` put every folder this app writes under one scratch root.
pub fn rooted() -> bool {
    std::env::var_os("RUNE_DIRS_ROOT").is_some_and(|root| !root.is_empty())
}

/// The app's database (`imoy.sqlite`) and the files it imported from, retired beside it.
pub fn data() -> Option<PathBuf> {
    Some(app()?.data().to_owned())
}

/// Desktop plugin overrides.
#[cfg(not(target_arch = "wasm32"))]
pub fn config() -> Option<PathBuf> {
    Some(app()?.config().to_owned())
}

/// Rebuildable caches; safe to delete.
pub fn cache() -> Option<PathBuf> {
    Some(app()?.cache().to_owned())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn logs() -> Option<PathBuf> {
    Some(app()?.logs().to_owned())
}

/// The motion log (`motion.jsonl`).
#[cfg(not(target_arch = "wasm32"))]
pub fn motion_log() -> Option<PathBuf> {
    Some(logs()?.join("motion.jsonl"))
}

pub fn updates() -> Option<PathBuf> {
    Some(app()?.cache().join("Updates"))
}

pub fn official() -> Vec<PathBuf> {
    Vec::new()
}

/// Windows 本地安装包早于正式版。只在正式版首次建库时提供旧库作为导入源，
/// 不改变各渠道的写入目录，也不让隔离运行读取用户目录。
#[cfg(windows)]
pub(crate) fn local_profile() -> Option<PathBuf> {
    let app = app()?;
    (app.id() == "imoy-desktop.stable").then(|| app.sibling(APP_ID).data().join("imoy.sqlite"))
}

/// The browser and office engines' folders (installed versions, profiles, sockets), shared
/// with every Rune app: beside this app's, so `RUNE_DIRS_ROOT` moves them too.
#[cfg(not(target_arch = "wasm32"))]
pub fn engine() -> Option<AppDirs> {
    Some(app()?.sibling("com.imoy.engines"))
}

/// The folder the Hex dictation app writes its endpoint file to.
#[cfg(not(target_arch = "wasm32"))]
pub fn hex_support() -> Option<PathBuf> {
    Some(AppDirs::new("hex")?.data().to_owned())
}

/// Where Export saves a session or debug logs.
/// On Windows, honors the user's Downloads known folder (including OneDrive or custom drive
/// redirection) unless `RUNE_DIRS_ROOT` roots all folders under a scratch directory.
pub fn downloads() -> Option<PathBuf> {
    let app = AppDirs::new(APP_ID)?;
    #[cfg(target_os = "windows")]
    if !app.is_rooted()
        && let Some(dir) = win_install::downloads()
    {
        return Some(dir);
    }
    Some(app.downloads()?.to_owned())
}

/// The user's home folder as text (`USERPROFILE` on Windows), or empty when there is none.
pub fn home() -> String {
    app().and_then(AppDirs::home).map(|h| h.to_string_lossy().into_owned()).unwrap_or_default()
}

impl App {
    /// `dir` on `server` with that server's home folder shown as `~`: this machine's (the
    /// fixture's, in a fixture run) for the app's own server, another's as it reported it
    /// (`servers::health::home`), else the folder as it is (`previewPath`, `tab-nav.tsx:146-155`).
    pub(crate) fn tilde(&self, server: &opencode_kit::servers::ServerKey, dir: &str) -> String {
        if crate::servers::runtime::is_local_sidecar(server) {
            return opencode_kit::path::tilde(dir, &self.home);
        }
        crate::servers::health::home(server).map_or_else(|| dir.to_owned(), |home| opencode_kit::path::tilde(dir, &home))
    }
}
