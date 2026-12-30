//! 子智能体活动行的缩进和层级连线。

use rune::{Color, El, el};
use session_view::palette::Pal;
use session_view::virtual_key::with_u64_key;

use crate::{Running, panel_row};

pub(super) const ROW_PAD: f32 = 4.0;
const INDENT: f32 = 16.0;

pub(super) fn indent(depth: u8) -> f32 {
    ROW_PAD + f32::from(depth) * INDENT
}

fn rail_x(level: u8) -> f32 {
    indent(level) + INDENT * 0.5 - 0.5
}

// 预混底色，避免交叠处颜色加深。
fn guide_ink(p: &Pal) -> Color {
    let ink = p.border_muted;
    let bg = p.popup_fill(p.layer1);
    let a = ink.a.clamp(0.0, 1.0);
    let over = |fg: f32, base: f32| fg * a + base * (1.0 - a);
    Color { r: over(ink.r, bg.r), g: over(ink.g, bg.g), b: over(ink.b, bg.b), a: 1.0 }
}

pub(super) fn guides(p: &Pal, item: &Running) -> impl Iterator<Item = El> {
    let ink = guide_ink(p);
    let depth = item.depth;
    let rails = item.rails;
    let lines = (0..depth).filter(move |level| rails & (1 << level) != 0).map(move |level| {
        let line = with_u64_key("guide-", level.into(), |key| el().key(key));
        line.absolute(rail_x(level), 0.0).w(1.0).h(panel_row()).fill(ink).a11y_hidden()
    });
    lines.chain((depth > 0).then(|| {
        let x = rail_x(depth - 1);
        el().key("branch").absolute(x, 0.0)
            .w(indent(depth) - x).h(panel_row() * 0.5)
            .corners([0.0, 0.0, 0.0, 4.0])
            .border_sides([0.0, 0.0, 1.0, 1.0], ink)
            .a11y_hidden()
    }))
}
