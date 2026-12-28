//! Browser (`wasm32`) host stub for `Dep::Browser` invalidation.
//!
//! No CEF sidecar runs in a browser and the `Browser` JS service + `ui.browserSurface` node are
//! omitted on `wasm32`; only [`version`] stays so `Layout.RegionOpen` preserves its side-region
//! invalidation stamp.

use std::hash::{Hash, Hasher};

use crate::App;

/// Preserves `Dep::Browser` invalidation for `Layout.RegionOpen` even without `browser-pane`.
pub fn version(app: &App) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    let side = app.kernel.slots.get(&crate::panels::SIDE);
    (
        rune::Tracked::untracked(&app.composer).focused,
        side.focus.is_focused(),
        side.active_pane_focus,
    )
        .hash(&mut h);
    app.panel_session_id()
        .map(|sid| side.preview_open(sid, app.settings.shared_side_panel))
        .hash(&mut h);
    h.finish()
}
