//! IMOY 简介、版本和许可声明。

pub mod notices;
#[cfg(target_arch = "wasm32")]
pub mod split_bridge;

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

use opencode_i18n::t;
use opencode_ui::focus::FocusExt;
use opencode_ui::palette::Pal;
use opencode_ui::style::H1;
use opencode_ui::virtual_key::{format_u64, with_stack_key_parts};
use opencode_ui::widgets::BODY;
use opencode_ui::wordmark::{LETTERS, NAMES, TARGET, letter_colors};
use rune::{Align, Cursor, El, Tx, WakeKey, col, el, row, text};

pub use self::notices::NoticesState;
#[cfg(not(target_arch = "wasm32"))]
pub use self::notices::{close as close_notices, dialog as notices_dialog};
use crate::host::SettingsHost;

/// Closes the Third-party notices dialog if open (delegates through `split_bridge` on `wasm32`).
#[cfg(target_arch = "wasm32")]
pub fn close_notices(host: &mut dyn SettingsHost) {
    split_bridge::close_notices(host);
}

/// The Third-party notices modal dialog, while open (delegates through `split_bridge` on `wasm32`).
#[cfg(target_arch = "wasm32")]
pub fn notices_dialog<H: SettingsHost + 'static>(s: &H, p: &Pal, cx: &rune::Cx<H>) -> Vec<El> {
    split_bridge::notices_dialog(s, p, cx)
}

fn copy_version(host: &mut dyn SettingsHost, value: &str, tx: &mut Tx) {
    tx.copy(value.to_owned());
    host.mark_copied("settings-about-version", tx);
}

pub fn view<H: SettingsHost + 'static>(s: &H, p: &Pal) -> El {
    #[cfg(target_arch = "wasm32")]
    {
        split_bridge::view(s, p)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        view_impl(s, p)
    }
}

fn view_impl<H: SettingsHost + 'static>(s: &H, p: &Pal) -> El {
    let info = s.about_info();
    let version = if info.version.is_empty() { crate::build_version().to_owned() } else { info.version };
    let label = t!("settings.about.version", version = version);
    let copied = s.is_copied("settings-about-version");
    let copy = label.clone();
    let version_button = row()
        .key("settings-about-version")
        .role("button")
        .label(if copied { t!("common.copied").to_owned() } else { format!("{label}, {}", t!("ui.message.copy")) })
        .help(if copied { t!("common.copied") } else { t!("ui.message.copy") })
        .help_side(rune::Side::Right)
        .help_open(copied)
        .h(24.0)
        .my(-2.0)
        .px(6.0)
        .mx(-6.0)
        .radius(4.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .hover_group_focus()
        .hover(p.layer2)
        // The ring follows the hover fill, which reaches past the label (`settings.css`, opencode#65215).
        .focus_default(p)
        .on_press(move |s: &mut H, tx: &mut Tx| copy_version(s, &copy, tx))
        .child(text(label).font(BODY).color(p.muted).group_color(p.text));
    let notices_words = t!("settings.about.notices.title");
    let notices = row()
        .key(notices::TRIGGER_KEY)
        .role("button")
        .label_static(notices_words)
        .cursor(Cursor::Pointer)
        .focus_default(p)
        .hover_group_focus()
        .radius(4.0)
        .on_press(|s: &mut H, tx: &mut Tx| notices::open(s, tx))
        .child(
            col()
                .child(text(notices_words).font(BODY).color(p.accent).group_color(p.text))
                .child(
                    el()
                        .pin(Some(0.0), None, Some(0.0), Some(1.0))
                        .h(1.0)
                        .fill(p.text)
                        .group_opacity(0.0, 1.0),
                ),
        );
    build_about_page(&s.settings_pages().wordmark.letters, p, version_button, notices)
}

fn build_about_page(letters: &[u8; TARGET.len()], p: &Pal, version: El, notices: El) -> El {
    let (stem, weak) = letter_colors(p);
    let brand = wordmark(letters, 1.0, stem, weak)
        .key("settings-about-wordmark")
        .role("heading")
        .level(1)
        .label(t!("rune.menu.about", app = "IMOY"));
    let intro = col()
        .key("settings-about-intro")
        .w_full()
        .items_center()
        .gap(10.0)
        .child(brand)
        .child(text(t!("rune.settings.about.tagline")).font(H1).color(p.text).wrap().align(Align::Center))
        .child(version);
    let description = text(t!("rune.settings.about.description"))
        .key("settings-about-description")
        .font(super::DESCRIPTION)
        .color(p.muted)
        .w_full()
        .wrap()
        .align(Align::Center);
    let licenses = row()
        .w_full()
        .center()
        .flex_wrap()
        .gap(16.0)
        .child(text(t!("settings.about.license")).font(BODY).color(p.faint).wrap().align(Align::Center))
        .child(notices);
    let legal = col()
        .key("settings-about-legal")
        .w_full()
        .items_center()
        .gap(8.0)
        .child(text(t!("rune.settings.about.attribution")).font(BODY).color(p.muted).wrap().align(Align::Center))
        .child(licenses);
    let narrow = crate::rows_wrap();
    let content = col()
        .key("settings-about-content")
        .w_full()
        .max_w(520.0)
        .py(if narrow { 16.0 } else { 32.0 })
        .gap(if narrow { 20.0 } else { 32.0 })
        .items_center()
        .child(intro)
        .child(description)
        .child(legal);
    col().key("settings-about").w_full().items_center().child(content)
}

const CHOICES: u8 = LETTERS.len() as u8;
/// A scramble's step (`tick * 75` ms).
const TICK: f64 = 0.075;

/// Per-instance even `WakeKey` allocator (`0x0700_0A00_...`, step `+2`) for wordmark scramble ticks.
static NEXT_ABOUT_WAKE_KEY: AtomicU64 = AtomicU64::new(0x0700_0A00_0000_0000);

/// The wordmark's letters while the page shows (`AnimatedWordmark`'s `active`): each opening
/// starts every letter on a random one, which changes each 75 ms tick until its own settle tick,
/// 6 to 13, then stays right. Under Reduce Motion it is spelled at once.
#[derive(Clone)]
pub struct Wordmark {
    pub letters: [u8; TARGET.len()],
    scramble: Scramble,
    /// Interior-mutable so idle `poll` frames update the clock without dirtying `SETTINGS_PAGES`.
    clock: Cell<f64>,
    /// Preserved across `Clone` so `poll`'s scratch clone keeps the same runtime wake slot.
    wake_key: WakeKey,
    wake_armed: Cell<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scramble {
    Still,
    Pending { since: f64 },
    Running { start: f64, settles: [u8; TARGET.len()], drawn: u8 },
}

#[derive(Default)]
struct Effects {
    drew: bool,
    wake: Option<f64>,
}

impl Default for Wordmark {
    fn default() -> Self {
        Wordmark {
            letters: TARGET,
            scramble: Scramble::Still,
            clock: Cell::new(0.0),
            wake_key: WakeKey::new(NEXT_ABOUT_WAKE_KEY.fetch_add(2, Ordering::Relaxed)),
            wake_armed: Cell::new(false),
        }
    }
}

impl Wordmark {
    pub fn activate(&mut self, active: bool, now: f64) {
        self.clock.set(now);
        // Inline so eager `show_page` / `open_page` callers do not pull `step` into `settings.wasm`.
        self.scramble = if active { Scramble::Pending { since: now } } else { Scramble::Still };
        self.letters = TARGET;
    }

    /// Formats the current letters as a string (for diagnostic traces).
    pub fn letters_string(&self) -> String {
        self.letters.iter().map(|&l| NAMES[usize::from(l) % NAMES.len()]).collect()
    }

    fn step(&mut self, now: f64, reduced: bool, mut next_unit: impl FnMut(u64) -> f64) -> Effects {
        match self.scramble {
            Scramble::Still => Effects::default(),
            _ if reduced => {
                self.scramble = Scramble::Still;
                let drew = self.letters != TARGET;
                self.letters = TARGET;
                Effects { drew, wake: None }
            }
            Scramble::Pending { since } => {
                let seed = now.to_bits();
                let starts: [u8; TARGET.len()] =
                    std::array::from_fn(|_| pick(&mut next_unit, seed, CHOICES));
                let settles: [u8; TARGET.len()] =
                    std::array::from_fn(|_| 6 + pick(&mut next_unit, seed, 8));
                self.letters = starts;
                self.scramble = Scramble::Running { start: since, settles, drawn: 0 };
                let fx = self.step(now, false, next_unit);
                Effects { drew: true, wake: fx.wake }
            }
            Scramble::Running { start, settles, drawn } => {
                let tick = ((now - start + 1e-9) / TICK).floor().clamp(0.0, 255.0) as u8;
                let last = settles.iter().copied().max().unwrap_or(0);
                let tick = tick.min(last);
                let seed = now.to_bits();
                for at in drawn + 1..=tick {
                    for i in 0..TARGET.len() {
                        self.letters[i] = if at >= settles[i] { TARGET[i] } else { pick(&mut next_unit, seed, CHOICES) };
                    }
                }
                let drew = tick > drawn;
                if tick >= last {
                    self.scramble = Scramble::Still;
                    return Effects { drew, wake: None };
                }
                self.scramble = Scramble::Running { start, settles, drawn: tick.max(drawn) };
                Effects { drew, wake: Some(start + f64::from(tick + 1) * TICK) }
            }
        }
    }
}

thread_local! {
    static LOCAL_RNG: Cell<u64> = const { Cell::new(0) };
}

fn local_unit(seed: u64) -> f64 {
    LOCAL_RNG.with(|cell| {
        let mut s = cell.get();
        if s == 0 {
            s = seed | 1;
        }
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        cell.set(s);
        (s.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    })
}

fn pick(next_unit: &mut impl FnMut(u64) -> f64, seed: u64, below: u8) -> u8 {
    (next_unit(seed).clamp(0.0, 0.999_999_999_999) * f64::from(below)).floor() as u8
}

/// Runs the scramble on the app's clock: an opening's first letters, then each tick's.
pub fn poll(s: &mut dyn SettingsHost, now: f64, tx: &mut Tx) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        split_bridge::poll(s, now, tx)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        poll_impl(s, now, tx)
    }
}

fn poll_impl(s: &mut dyn SettingsHost, now: f64, tx: &mut Tx) -> bool {
    #[cfg(target_arch = "wasm32")]
    let web_changed = notices::poll(s);
    #[cfg(target_arch = "wasm32")]
    if web_changed {
        tx.instant();
    }
    #[cfg(not(target_arch = "wasm32"))]
    let web_changed = false;
    let reduced = s.reduced_motion();
    let wm = &s.settings_pages().wordmark;
    if wm.scramble == Scramble::Still {
        wm.clock.set(now);
        if wm.wake_armed.get() {
            wm.wake_armed.set(false);
            tx.cancel_wake(wm.wake_key);
        }
        return web_changed;
    }
    let wake_key = wm.wake_key;
    let mut w = wm.clone();
    let fx = w.step(now, reduced, |seed| s.about_random_unit(seed).unwrap_or_else(|| local_unit(seed)));
    if fx.drew || w.scramble != wm.scramble || w.letters != wm.letters {
        w.clock.set(now);
        let letters = w.letters_string();
        s.settings_pages_mut().wordmark = w;
        s.on_wordmark_tick(now, &letters);
    } else {
        wm.clock.set(now);
    }
    if fx.drew {
        tx.instant();
    }
    let wm = &s.settings_pages().wordmark;
    match fx.wake {
        Some(due) if due.is_finite() => {
            wm.wake_armed.set(true);
            tx.wake_at_key(wake_key, due);
        }
        _ if wm.wake_armed.get() => {
            wm.wake_armed.set(false);
            tx.cancel_wake(wake_key);
        }
        _ => {}
    }
    fx.drew || web_changed
}

fn wordmark(letters: &[u8; TARGET.len()], k: f32, stem: rune::Color, weak: rune::Color) -> El {
    let mut logo = el().size(
            ((letters.len() as f32 * 30.0 - 6.0) * k).round(),
            (42.0 * k).round(),
        ).dir(rune::Direction::Ltr).pixel_snap(false);
    let (mut ib, mut xb, mut yb, mut wb, mut hb) =
        ([0u8; 20], [0u8; 20], [0u8; 20], [0u8; 20], [0u8; 20]);
    for (i, &letter) in letters.iter().enumerate() {
        let idx = format_u64(i as u64, &mut ib);
        for &(x, y, w, h, shadow) in LETTERS[usize::from(letter) % LETTERS.len()] {
            logo = logo.child(
                with_stack_key_parts(
                    &[
                        "l",
                        idx,
                        "-",
                        format_u64(u64::from(x), &mut xb),
                        "-",
                        format_u64(u64::from(y), &mut yb),
                        "-",
                        format_u64(u64::from(w), &mut wb),
                        "-",
                        format_u64(u64::from(h), &mut hb),
                    ],
                    |key| el().key(key),
                )
                .absolute((f32::from(x) + i as f32 * 30.0) * k, f32::from(y) * k)
                .size(f32::from(w) * k, f32::from(h) * k)
                .fill(if shadow { weak } else { stem }),
            );
        }
    }
    logo
}
