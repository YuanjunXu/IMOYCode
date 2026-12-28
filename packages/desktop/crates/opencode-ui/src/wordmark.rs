pub const TARGET: [u8; 4] = [0, 1, 2, 3];
pub const NAMES: [char; 4] = ['I', 'M', 'O', 'Y'];

pub fn letter_colors(p: &crate::palette::Pal) -> (rune::Color, rune::Color) {
    (p.accent, p.accent.alpha(0.28))
}

// 每个字形占 24 × 42，最后一项标记阴影。
type LetterRect = (u8, u8, u8, u8, bool);
pub const LETTERS: [&[LetterRect]; 4] = [
    &[(3, 0, 18, 6, false), (9, 6, 6, 24, false), (3, 30, 18, 6, false)],
    &[(0, 0, 6, 36, false), (18, 0, 6, 36, false), (6, 6, 3, 9, false), (15, 6, 3, 9, false), (9, 12, 6, 9, false), (6, 21, 12, 15, true)],
    &[(0, 0, 24, 6, false), (0, 6, 6, 30, false), (18, 6, 6, 30, false), (6, 30, 12, 6, false), (6, 18, 12, 12, true)],
    &[(0, 0, 6, 15, false), (18, 0, 6, 15, false), (6, 15, 12, 6, false), (9, 21, 6, 15, false), (6, 9, 12, 6, true)],
];

fn letter_x(index: usize) -> f32 {
    60.0 + index as f32 * 30.0
}

pub fn blocks() -> impl Iterator<Item = (f32, f32, f32, f32, bool)> {
    LETTERS.iter().enumerate().flat_map(|(i, glyph)| {
        glyph.iter().map(move |&(x, y, w, h, shadow)| {
            (letter_x(i) + f32::from(x), f32::from(y), f32::from(w), f32::from(h), shadow)
        })
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn outlines() -> [rune::Path; LETTERS.len()] {
    use std::collections::BTreeSet;

    std::array::from_fn(|i| {
        // 沿像素网格拆分笔画，抵消相邻色块的公共边。
        let mut edges = BTreeSet::new();
        let mut edge = |a, b| {
            if !edges.remove(&(b, a)) {
                edges.insert((a, b));
            }
        };
        for &(x, y, w, h, shadow) in LETTERS[i] {
            if shadow {
                continue;
            }
            for u in (x..x + w).step_by(3) {
                edge([u, y], [u + 3, y]);
                edge([u + 3, y + h], [u, y + h]);
            }
            for v in (y..y + h).step_by(3) {
                edge([x + w, v], [x + w, v + 3]);
                edge([x, v + 3], [x, v]);
            }
        }

        // Y 的分叉共用顶点，逐边取出才能保留所有轮廓。
        let point = |[x, y]: [u8; 2]| [letter_x(i) + f32::from(x), f32::from(y)];
        let mut path = rune::Path::new();
        while let Some((start, mut at)) = edges.pop_first() {
            path = path.move_to(point(start));
            let mut prev = start;
            while at != start {
                let Some(&(_, to)) = edges.range((at, [0; 2])..=(at, [u8::MAX; 2])).next() else {
                    break;
                };
                edges.remove(&(at, to));
                if prev[0] != to[0] && prev[1] != to[1] {
                    path = path.line_to(point(at));
                }
                prev = at;
                at = to;
            }
            path = path.close();
        }
        path
    })
}
