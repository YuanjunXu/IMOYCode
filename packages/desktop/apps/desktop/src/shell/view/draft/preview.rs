use opencode_i18n::t;
use opencode_ui::focus::FocusExt;
use opencode_ui::widgets::{SHELL_GAP, SHELL_RADIUS};
use rune::{El, SurfaceFit, TextStyle, col, el, icon, row, text};
use rune_theme_opencode::icons as ic;

use crate::shell::view::text_left;
use crate::panels::PanelsHost;
use crate::palette::Pal;
use crate::App;

pub(in crate::shell::view) fn visible(s: &App) -> bool {
    crate::panels::state::draft_preview_open(s)
}

pub(in crate::shell::view) fn view(s: &App, p: &Pal, win_w: f32) -> El {
    let title = t!("navigation.layout.preview");
    let chrome = s.panel_chrome();
    let attach = &s.composer_ext.attach;
    let body = if attach.files.is_empty() && attach.paths.is_empty() && attach.context.is_empty() {
        empty(s, p)
    } else {
        attachments(s, p)
    };
    col()
        .key("draft-preview")
        .role("region")
        .label_static(title)
        .w(s.side_width(win_w))
        .mr(SHELL_GAP)
        .mt(chrome.top)
        .mb(chrome.foot + SHELL_GAP)
        .min_h(0.0)
        .fill(p.bg_base)
        .border(1.0, p.border)
        .border_layout()
        .radius(SHELL_RADIUS)
        .clip_corners([SHELL_RADIUS; 4])
        .child(row().w_full().h(47.0).px(17.0).center_y()
            .child(text(title).role("heading").level(2).shrink().truncate().mr(72.0)
                .font(TextStyle::new(16.0, 620.0).lh(22.0)).color(p.text)))
        .child(el().w_full().h(1.0).fill(p.border).a11y_hidden())
        .child(body)
}

fn empty(s: &App, p: &Pal) -> El {
    let body = col().w_full().grow(1.0).min_h(0.0).center().gap(14.0).px(16.0);
    if !crate::dropzone::accepts_attachments(s) {
        return body.child(icon(&ic::FILE_DOCUMENT, 30.0).color(p.icon_muted));
    }
    let label = t!("prompt.action.attachFile");
    body.child(el().size(54.0, 54.0).center().radius(16.0).fill(p.layer2)
            .child(icon(&ic::CLOUD_UPLOAD, 26.0).color(p.accent_hover)))
        .child(text(t!("ui.promptInput.dropFiles")).font(TextStyle::new(14.0, 460.0).lh(21.0)).color(p.muted))
        .child(row().key("draft-attach").role("button").label_static(label)
            .h(34.0).px(14.0).gap(6.0).center().radius(10.0)
            .border(1.0, p.border).hover(p.hover).press(p.pressed).focus_inset(p)
            .on_press(App::pick_attachment)
            .child(icon(&ic::PLUS, 15.0).color(p.icon_muted))
            .child(text(label).font(TextStyle::new(13.0, 520.0).lh(20.0)).color(p.text)))
}

fn file(p: &Pal, name: &str, path: &str, image: Option<El>) -> El {
    col().w_full().radius(12.0).border(1.0, p.border).padding(10.0).gap(8.0)
        .children(image)
        .child(row().w_full().h(22.0).gap(8.0).center_y().help(path.to_owned())
            .child(icon(&ic::FILE_DOCUMENT, 16.0).color(p.icon_muted))
            .child(text(name.to_owned()).font(TextStyle::new(13.0, 480.0).lh(20.0))
                .color(p.text).grow(1.0).min_w(0.0).truncate().align(text_left())))
}

fn thumbnail(p: &Pal, name: &str, image: rune::Image, height: f32) -> Option<El> {
    image.error().is_none().then(|| {
        el().w_full().h(height).radius(8.0).fill(p.layer2)
            .role("img").label(name.to_owned()).pixels_fit(image.pixels(), SurfaceFit::Fit)
    })
}

fn attachments(s: &App, p: &Pal) -> El {
    let attach = &s.composer_ext.attach;
    let (height, max_pt) = if s.preview_fullscreen() {
        let [w, h] = rune::memo::layout_size("draft-preview-scroll").unwrap_or([480.0, 262.0]);
        // 扣除列表和卡片内边距，给文件名留出一行。
        let height = (h - 2.0 * (16.0 + 10.0) - 8.0 - 22.0).max(1.0);
        (height, w.max(height).min(2048.0 / opencode_ui::scroller::device_scale()))
    } else {
        (180.0, 480.0)
    };
    let mut list = col().w_full().padding(16.0).gap(10.0);
    for item in &attach.files {
        let image = attach.store.image_sized(item, max_pt)
            .and_then(|img| thumbnail(p, &item.name, img, height));
        list = list.child(file(p, &item.name, &item.name, image));
    }
    for item in &attach.paths {
        let path = std::path::Path::new(&item.path);
        let image = if s.can_reveal_outside() && path.is_absolute() && session_view::images::decodable(&item.mime) {
            let img = attach.store.image_cache().file_scaled(path, max_pt, opencode_ui::scroller::device_scale());
            thumbnail(p, &item.name, img, height)
        } else {
            None
        };
        list = list.child(file(p, &item.name, &item.path, image));
    }
    for item in &attach.context {
        let name = item.path.rsplit(['/', '\\']).next().unwrap_or(&item.path);
        list = list.child(file(p, name, &item.path, None));
    }
    let viewport = col().w_full().grow(1.0).min_h(0.0);
    session_view::scroller::scroller("draft-preview-scroll").build::<App>(p, viewport, list)
}
