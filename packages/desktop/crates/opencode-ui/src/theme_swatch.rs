//! 内置主题读取预生成色样，自定义主题从实际配色取样。

use rune::{Color, El, el, row};

use crate::palette::Pal;
use crate::themes;

/// Five proportional bands of a theme swatch (`ThemeSwatchColors`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeSwatch {
    pub sidebar: Color,
    pub stage: Color,
    pub surface: Color,
    pub primary: Color,
    pub accent: Color,
}

fn rgb(hex: u32) -> Color {
    Color {
        r: rune::color::srgb_decode(((hex >> 16) & 0xff) as f32 / 255.0),
        g: rune::color::srgb_decode(((hex >> 8) & 0xff) as f32 / 255.0),
        b: rune::color::srgb_decode((hex & 0xff) as f32 / 255.0),
        a: 1.0,
    }
}

fn swatch_from_hex(b: [u32; 5]) -> ThemeSwatch {
    ThemeSwatch {
        sidebar: rgb(b[0]),
        stage: rgb(b[1]),
        surface: rgb(b[2]),
        primary: rgb(b[3]),
        accent: rgb(b[4]),
    }
}

pub fn resolve(id: &str, dark: bool, fallback: &Pal) -> ThemeSwatch {
    if let Some((_, light, night)) = themes::catalog::SWATCHES.iter().find(|(key, ..)| *key == id) {
        return swatch_from_hex(if dark { *night } else { *light });
    }
    let list = themes::all();
    if let Some(info) = list.iter().find(|t| t.id == id) {
        let tok = |k: &str| info.token(dark, k).filter(|s| s.is_ascii()).and_then(rune::color::hex);
        let sidebar = tok(if dark { "background-bg-base" } else { "grey-200" })
            .or_else(|| (!dark).then(|| tok("background-bg-deep").or_else(|| tok("background-bg-base"))).flatten())
            .unwrap_or(fallback.bg_base);
        let stage = tok(if dark { "background-bg-layer-01" } else { "background-bg-base" }).unwrap_or(fallback.layer1);
        let surface = tok(if dark { "background-bg-layer-02" } else { "grey-300" })
            .or_else(|| (!dark).then(|| tok("background-bg-layer-02")).flatten())
            .unwrap_or(fallback.layer2);
        let accent = tok("background-bg-accent").unwrap_or(fallback.accent);
        let primary = tok("text-text-base").unwrap_or(accent);
        return ThemeSwatch { sidebar, stage, surface, primary, accent };
    }
    ThemeSwatch {
        sidebar: fallback.bg_base,
        stage: fallback.layer1,
        surface: fallback.layer2,
        primary: fallback.text,
        accent: fallback.accent,
    }
}

/// Renders the 60 x 12 proportional 5-band swatch (`[data-component="theme-swatch"]`).
pub fn view(p: &Pal, s: ThemeSwatch) -> El {
    row()
        .size(54.0, 16.0)
        .radius(8.0)
        .border(1.0, p.border)
        .border_layout()
        .clip_rounded(8.0)
        .child(el().w(10.0).h_full().fill(s.sidebar))
        .child(el().w(10.0).h_full().fill(s.stage))
        .child(el().w(10.0).h_full().fill(s.surface))
        .child(el().grow(1.0).h_full().fill(s.primary))
        .child(el().w(6.0).h_full().fill(s.accent))
}
