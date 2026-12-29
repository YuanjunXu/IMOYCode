//! Desktop's v2 controls the provider, model and MCP views share (`@opencode/ui`): `button-v2`,
//! the overlay dialog over its scrim, `Badge`, the loader's status row, provider marks and the
//! MCP status dot.

use rune::{Color, Curve, Easing, El, Icon, MotionIntent, Spring, TextStyle, Transition, col, el, icon, row, text};
use rune_kit::{Badge, Button, ButtonVariant, headless};
use crate::focus::FocusExt;
use crate::palette::{Elevate as _, Pal, kit};
use crate::virtual_key::with_prefixed_key;

pub use crate::dialog::DialogSize;

/// Desktop's body copy in its views: 13 on 20 at 440, tracking -0.04.
pub const BODY: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0).tracking(-0.04);
/// 13 on 20 at 530.
pub const BODY_MED: TextStyle = TextStyle::new(13.0, 530.0).lh(20.0).tracking(-0.04);
/// 13 on 16 at 530 (`line-height-compact`).
pub const LABEL: TextStyle = TextStyle::new(13.0, 530.0).lh(16.0).tracking(-0.04);

pub const SIDEBAR_WIDTH: f32 = 260.0;
pub const MIN_CONTENT_WIDTH: f32 = 600.0;
pub const SHELL_GAP: f32 = 8.0;
pub const SHELL_RADIUS: f32 = 18.0;
/// 对话标题栏和消息列表的背景在滚动时自行避开面板上沿的圆角边框。
pub const SHELL_TOP_CORNERS: [f32; 4] = [SHELL_RADIUS, SHELL_RADIUS, 0.0, 0.0];
pub const SIDEBAR_LABEL: TextStyle = TextStyle::new(14.0, 530.0).lh(20.0);

/// 主窗口和设置共用的侧栏导航项。
pub fn sidebar_item(p: &Pal, glyph: rune::IconSource, label: El, selected: bool) -> El {
    let ink = p.row_ink(selected, p.text);
    row()
        .w_full()
        .h(38.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .radius(10.0)
        .focus_inset(p)
        .fill(p.row_fill(selected))
        .hover(p.row_hover(selected))
        .press(p.pressed)
        .child(icon(glyph, 17.0).color(if selected { ink } else { p.icon_muted }))
        .child(label.font(SIDEBAR_LABEL).color(ink).grow(1.0).min_w(0.0).truncate())
}

/// 搜索框和筛选框共用底色与聚焦描边，保留各自的布局。
pub fn search_surface(p: &Pal, field: El, focused: bool, typed: bool) -> El {
    let field = if focused || typed {
        field.fill(p.layer2)
    } else {
        field.fill(p.search_bg).hover(p.layer2)
    };
    field_focus(p, field, focused)
}

/// 输入框聚焦时在内部描边，保持原有布局。
pub fn field_focus(p: &Pal, field: El, focused: bool) -> El {
    if focused {
        field.box_shadow(rune::Shadow { spread: 1.0, color: p.v2.border_focus, inset: true, ..rune::Shadow::default() })
    } else {
        field
    }
}

pub fn search_field(p: &Pal, edit: &rune::TextEdit, field: El) -> El {
    search_surface(p, field, edit.focused, !edit.text.is_empty())
}

/// 基础开关，按下时滑块向轨道中心伸展。
pub fn basic_switch(p: &Pal, on: bool, disabled: bool) -> headless::Switch {
    const HIT_WIDTH: f32 = 52.0;
    const HIT_HEIGHT: f32 = 28.0;
    const WIDTH: f32 = 40.0;
    const HEIGHT: f32 = 22.0;
    const INSET: f32 = 2.0;
    const THUMB: f32 = HEIGHT - 2.0 * INSET;
    const PRESS_SCALE_X: f32 = 1.18;
    const PRESS_OFFSET: f32 = THUMB * (PRESS_SCALE_X - 1.0) / 2.0;
    const SLIDE: Curve = Curve::tween(0.28, Easing::cubic(0.28, 1.38, 0.44, 1.0));
    const PRESS: Curve = Curve::tween(0.12, Easing::cubic(0.2, 0.8, 0.22, 1.0));

    let (fill, knob) = match (on, p.forced) {
        (true, _) => (p.bg_accent, p.switch_thumb),
        (false, true) => (p.text, p.bg_base),
        (false, false) => (p.switch_off, Color::WHITE),
    };
    let thumb = el()
        .key("thumb")
        .absolute(if on { WIDTH - INSET - THUMB } else { INSET }, INSET)
        .size(THUMB, THUMB)
        .radius(THUMB / 2.0)
        .fill(knob)
        .frame_motion(SLIDE)
        .group_press_scale_xy(PRESS_SCALE_X, 0.96)
        .press_offset(if on { -PRESS_OFFSET } else { PRESS_OFFSET }, 0.0)
        .press_motion(PRESS, PRESS);
    let track = el()
        .key("control")
        .size(WIDTH, HEIGHT)
        .mx((HIT_WIDTH - WIDTH) / 2.0)
        .my((HIT_HEIGHT - HEIGHT) / 2.0)
        .radius(HEIGHT / 2.0)
        .fill(fill)
        .motion(Spring::new(0.2, 0.0))
        .a11y_hidden()
        .child(thumb);
    let k = kit(p);
    let root = row()
        .center()
        .radius(HIT_HEIGHT / 2.0)
        .focus_default(p)
        .press_group()
        .child(k.disabled_dim_alpha(track, disabled, 0.48));
    let root = if k.touch_controls() { root.min_h(44.0) } else { root };
    let root = if disabled { not_allowed(root, true) } else { root.cursor(rune::Cursor::Pointer) };
    headless::Switch::new(on, root).disabled(disabled)
}

/// `button-v2` at size normal: 28 tall, 11 in from each side, 6 pt corners. rune-kit's older
/// `Normal` size keeps exactly these metrics; its `ControlSize` ones are AppKit's. Its label sets
/// figures at one width (`button.css:21`, `font-variant-numeric: tabular-nums`), which in Inter moves
/// some letters too (`Check now` 69.375 against 69.281).
#[inline]
pub fn button(label: impl Into<String>, variant: ButtonVariant) -> Button {
    button_inner(label.into(), variant)
}

#[inline(never)]
#[allow(deprecated)]
fn button_inner(label: String, variant: ButtonVariant) -> Button {
    let button = Button::new(label.clone())
        .variant(variant)
        .size(rune_kit::ButtonSize::Normal)
        .label_with(move |font, ink| text(label).key("label").font(font.features("\"tnum\"")).color(ink));
    match variant {
        ButtonVariant::Contrast | ButtonVariant::Submit => button.skin_with(|mut skin| {
            skin.sheen = None;
            skin
        }),
        _ => button,
    }
}

/// 选中或展开时沿用导航项配色，保留按钮原有的尺寸和交互。
pub fn choice_button(p: &Pal, button: Button, selected: bool) -> Button {
    if !selected {
        return button;
    }
    let (fill, hover, ink) = (p.row_active, p.row_hover(true), p.accent_hover);
    button.skin_with(move |skin| rune_kit::ButtonSkin { fill, hover, ink, icon: ink, ..skin })
}

/// Rune 的下拉框展开时使用悬停色，只覆盖当前触发器的取色。
pub fn select_trigger(p: &Pal, select: rune_kit::Select, open: bool) -> El {
    let mut k = kit(p);
    if open {
        let c = &mut std::sync::Arc::make_mut(&mut k).c;
        c.hover = p.row_active;
        c.text_base = p.accent_hover;
        c.icon_muted = p.accent_hover;
    }
    select.open(open).trigger(&k)
}

/// A disabled control under the pointer: official's `cursor: not-allowed` (`button.css:112-344`,
/// `submit.css:79`, `icon-button.css:74-126`), which Desktop's cursor reset leaves alone
/// (`packages/desktop/src/renderer/styles.css:44`, `:not(:disabled)`). A `loading` button is not
/// one: it keeps the arrow (`button.css:232`). The control takes the pointer so the cursor shows.
pub fn not_allowed(control: El, disabled: bool) -> El {
    if disabled { control.hit().cursor(rune::Cursor::NotAllowed) } else { control }
}

/// Stable layout key for a file card and its lightbox's return flight.
pub fn file_diagram_key(id: u64) -> String {
    format!("file-diagram-{id}")
}

/// Keep the drawing mounted while its lightbox is open. A wide diagram scrolls under
/// the column's edges instead of shrinking its labels below the minimum scale.
pub fn diagram_frame(card: El) -> El {
    let scroll = el().key("diagram-scroll").w_full().scroll_x().scroll_edge_fade(16.0).child(card);
    el().w_full().opacity_motion(crate::style::INSTANT).child(scroll)
}

/// Let the gesture arena reject drags and scrolls. Only keyboard and accessibility
/// activation go through `on_press`; a pointer press must not also open the lightbox.
#[inline]
pub fn zoomable<S: 'static>(p: &Pal, card: El, open: impl Fn(&mut S, &mut rune::Tx) + Clone + 'static) -> El {
    let tap = open.clone();
    zoomable_card(p, card)
        .on_gesture_arena(
            |arena| {
                arena.add(rune::TapRecognizer::new());
            },
            move |s: &mut S, out, tx| {
                if matches!(out.output, rune::RecognizerOutput::Tap { .. }) {
                    tap(s, tx);
                }
            },
        )
        .on_press(move |s: &mut S, tx: &mut rune::Tx| {
            if tx.press_point().is_none() {
                open(s, tx);
            }
        })
}

#[inline(never)]
fn zoomable_card(p: &Pal, card: El) -> El {
    card.role("button")
        .focusable(true)
        .focus_default(p)
        .cursor(rune::Cursor::ZoomIn)
}

pub fn badge(p: &Pal, label: impl Into<String>) -> El {
    // `badge.css:2-13` uses CSS `border: 0.5px` which snaps to 1 device px in layout (`+2 px` width).
    Badge::new(label).build(&kit(p)).border_layout()
}

/// Desktop's `Loader` beside muted words: a sign-in or a check under way.
pub fn status_row(p: &Pal, key: &str, label: &str) -> El {
    row()
        .key(key.to_owned())
        .role("status")
        .label(label.to_owned())
        .gap(8.0)
        .center_y()
        .child(crate::style::busy_glyph(&kit(p), 16.0))
        .child(text(label.to_owned()).font(BODY).color(p.muted))
}

/// `opencode-logo.tsx`: OpenCode's mark, which Desktop draws for the `opencode` provider.
pub static IMOY_LOGO: Icon = Icon {
    name: "opencode-logo",
    view: 16.0,
    body: r#"<g transform="translate(1.2 1.2) scale(0.85)"><path opacity="0.2" d="M11.1999 12.8H4.79993V6.40002H11.1999V12.8Z" fill="currentColor"/><path d="M11.2 3.2H4.79998V12.8H11.2V3.2ZM14.4 16H1.59998V0H14.4V16Z" fill="currentColor"/></g>"#,
};

/// The dialog's own close cross (`overlays/dialog/dialog.tsx`): a 1 pt stroke corner to corner.
pub static DIALOG_CLOSE: Icon = Icon {
    name: "dialog-close",
    view: 16.0,
    body: r#"<path d="M12.4446 3.55469L3.55566 12.4436M3.55566 3.55469L12.4446 12.4436" stroke="currentColor" stroke-linejoin="round"/>"#,
};

/// A provider's 16 pt mark (`ProviderModelIcon`): OpenCode's logo, the provider's own icon by
/// id (less a `console-` prefix), else Desktop's custom provider mark.
pub fn provider_mark(id: &str, color: Color) -> El {
    if id == "opencode" {
        return icon(&IMOY_LOGO, 16.0).color(color);
    }
    if id == "google-ai-plan" {
        return icon(&crate::provider_mark::GOOGLE_AI_PLAN, 16.0).color(color);
    }
    let bare = id.strip_prefix("console-").unwrap_or(id);
    let mark = [id, bare].into_iter().filter(|i| *i != "synthetic").find_map(crate::provider_mark::named);
    match mark {
        Some(m) => icon(m, 16.0).color(color),
        None => icon(&crate::provider_mark::CUSTOM, 16.0),
    }
}

/// `--v2-elevation-overlay` on a dialog surface.
pub fn overlay(p: &Pal, e: El) -> El {
    e.elevate(p.overlay)
}

/// The window a dialog clamps its size to, in zoomed points, clear of phone safe-area insets
/// and any open on-screen keyboard.
pub fn dialog_window<S: 'static>(cx: &rune::Cx<S>, zoom: f32) -> [f32; 2] {
    let zoom = zoom.max(0.5);
    let [win_w, win_h] = cx.layout_size("zoom").unwrap_or([1280.0 / zoom, 820.0 / zoom]);
    let [top, right, bottom, left] = crate::style::safe_area();
    let top = top.max(crate::style::dialog_top_inset());
    let bottom = bottom.max(crate::style::keyboard_inset());
    [(win_w - left - right).max(0.0), (win_h - top - bottom).max(0.0)]
}

/// How a dialog's height follows its content (`<Dialog fit anchored>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// The size's height.
    Fixed,
    /// As tall as its content, up to the size's most (`fit`).
    Content,
    /// As tall as its content within the size's height, its top edge kept (`fit anchored`).
    Anchored,
}

/// `card` at preset `size` in a window `win`: its width, and its height or the most it grows to.
pub fn sized(card: El, size: DialogSize, fit: Fit, win: [f32; 2]) -> El {
    let [win_w, win_h] = win;
    let card = card.w(size.width(win_w));
    match fit {
        Fit::Fixed => card.h(size.height(win_h)),
        Fit::Content => card.max_h(size.max_height(win_h, false)),
        Fit::Anchored => card.max_h(size.max_height(win_h, true)),
    }
}

/// `card` at preset `size` in a window `win`, over its scrim (`modal`): centred, or with its top
/// edge kept where it fits its content and is large or anchored.
pub fn sized_modal(key: &str, p: &Pal, size: DialogSize, fit: Fit, win: [f32; 2], card: El) -> Vec<El> {
    let kept = fit == Fit::Anchored || (fit == Fit::Content && size != DialogSize::Normal);
    modal(key, p, sized(card, size, fit, win), kept.then(|| size.top(win[1])))
}

/// 表单和列表弹窗在深色模式下使用不同底色。
#[derive(Clone, Copy)]
pub enum DialogKind { Form, List }

pub fn dialog_card(p: &Pal, kind: DialogKind) -> El {
    let fill = match kind { DialogKind::Form => p.layer1, DialogKind::List => p.bg_base };
    col().role("dialog").radius(12.0).fill(p.popup_fill(fill)).elevate(p.overlay)
        .motion(rune::Spring::NONE)
}

/// Keep danger buttons quiet at rest, as in packages/ui/src/actions/button/button.css.
/// The semantic red label and neutral elevation stay; only hover adds a danger tint.
pub fn danger_surface(p: &Pal, button: El) -> El {
    button.fill(p.layer2).hover(crate::palette::flat(p.danger_bg, p.layer1))
}

/// Composer submit button.
pub fn submit_button(p: &Pal, live: bool) -> El {
    submit_surface(el().key("submit").role("button").size(28.0, 28.0).radius(6.0).center(), p, live)
}

/// Foreground ink for [`submit_button`] / [`submit_surface`] against `surface`: blends to 40%
/// when disabled, matching `.opacity(0.4)` without allocating an isolated GPU layer.
pub fn submit_ink(p: &Pal, surface: Color, live: bool) -> Color {
    if live { p.q.submit_text } else { crate::palette::over(surface, p.q.submit_text, 0.4) }
}

/// Shared submit surface for icon and labelled buttons.
pub fn submit_surface(base: El, p: &Pal, live: bool) -> El {
    let a = if live { 1.0 } else { 0.4 };
    let dim = |c: Color| c.alpha(c.a * a);
    let b = base.fill(dim(p.q.submit))
        .border(1.0, dim(p.q.submit_ring))
        .motion(Spring::NONE)
        .motion_intent(MotionIntent::CUT);
    if !live {
        // Disabled, so neither clickable nor a Tab stop (`editor.tsx:1548`), under the not-allowed cursor
        // (`packages/ui/src/actions/submit.css:79`; Desktop's cursor reset leaves `:disabled` alone).
        return not_allowed(b.disabled(true).focusable(false), true);
    }
    b.hover(p.v2.contrast_hover).press(p.v2.contrast_pressed).focus_default(p)
}

/// A dialog's scrim and centring layer; the card's modal callback handles outside presses.
pub fn modal(key: &str, p: &Pal, dialog: El, top: Option<f32>) -> Vec<El> {
    let [safe_top, safe_right, safe_bottom, safe_left] = crate::style::safe_area();
    let scrim = with_prefixed_key(key, "-scrim", |k| el().key(k));
    let scrim = if safe_top + safe_right + safe_bottom + safe_left > 0.0 {
        scrim.pin(Some(-safe_left), Some(-safe_top), Some(-safe_right), Some(-safe_bottom))
    } else {
        scrim.absolute(0.0, 0.0).w_full().h_full()
    }
    .fill(p.scrim)
    .transition(crate::dialog::scrim_transition())
    .enter_in_instant();
    let layer = with_prefixed_key(key, "-modal", |k| col().key(k)).items_center().transition(crate::dialog::transition()).enter_in_instant();
    // Presence belongs to the parent: Rune's rides_parent suppresses child presence tracks.
    // Anchored layers hug the card so the scale origin stays at the dialog's centre.
    let top_above_safe = (crate::style::dialog_top_inset() - safe_top).max(0.0);
    let kb_above_safe = (crate::style::keyboard_inset() - safe_bottom).max(0.0);
    let layer = match top {
        Some(t) => layer.w_full().absolute(0.0, top_above_safe + t),
        None if top_above_safe > 0.0 || kb_above_safe > 0.0 => layer
            .pin(
                Some(0.0),
                Some(top_above_safe),
                Some(0.0),
                Some(kb_above_safe),
            )
            .center(),
        None => layer.w_full().absolute(0.0, 0.0).h_full().center(),
    };
    vec![scrim, layer.child(dialog.transition(Transition::none()).escape_band(rune::EscapeBand::MODAL)).raise()]
}

/// MCP and session service status colours, using the active theme's semantic tokens.
pub fn status_ink(p: &Pal, status: &str) -> Color {
    match status {
        "connected" | "active" => p.success,
        "failed" => p.danger,
        "needs_auth" => p.warning,
        _ => p.icon_faint,
    }
}

/// The MCP status dot (`.mcp-status-dot`): filled green, red or amber, a ring when disabled,
/// faint while connecting.
pub fn status_dot(p: &Pal, status: &str) -> El {
    let ink = status_ink(p, status);
    let dot = el().key("mcp-status-dot").size(6.0, 6.0).radius(3.0);
    let dot = if status == "disabled" { dot.border(1.0, ink) } else { dot.fill(ink) };
    el().key("mcp-status").size(16.0, 16.0).center().child(dot)
}
