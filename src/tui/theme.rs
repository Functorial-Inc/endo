// @arch module ui: Light and dark palettes that follow the system
//! Functorial's light and dark palettes.
//! Navy paper and cream ink at night, cream paper and navy ink by day: the palette follows
//! the system appearance, and switches while endo runs when the system switches.
//! Two hues carry meaning: the site's accent blue is the model, its "pending" yellow is Lean.

use ratatui::style::{Color, Modifier, Style};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// Paint this behind everything. None leaves the terminal's own background alone.
    pub bg: Option<Color>,
    /// The popup and code-block background.
    pub panel: Color,
    pub fg: Color,
    pub muted: Color,
    pub rule: Color,
    /// The model speaking: the site's --accent.
    pub neural: Color,
    /// Lean and the other tools, as text.
    pub lean: Color,
    /// The yellow status card, as a background. Text on it is always `on_pending`.
    pub pending: Color,
    pub on_pending: Color,
    pub bad: Color,
    pub good: Color,
    /// Typeset math.
    pub math: Color,
    // Lean syntax.
    pub kw: Color,
    pub tactic: Color,
    pub ty: Color,
    pub num: Color,
    pub string: Color,
    pub op: Color,
}

const NAVY: Color = Color::Rgb(0x0b, 0x10, 0x20);
const CREAM: Color = Color::Rgb(0xf6, 0xf4, 0xee);
const YELLOW: Color = Color::Rgb(0xf7, 0xcf, 0x4a);

pub const DARK: Theme = Theme {
    bg: Some(NAVY),
    panel: Color::Rgb(0x11, 0x17, 0x2b),
    fg: CREAM,
    muted: Color::Rgb(0xa2, 0xa4, 0xb3),
    rule: Color::Rgb(0x3a, 0x40, 0x58),
    neural: Color::Rgb(0x7e, 0xa1, 0xff),
    lean: YELLOW,
    pending: YELLOW,
    on_pending: NAVY,
    bad: Color::Rgb(0xef, 0x6b, 0x73),
    good: Color::Rgb(0x6f, 0xd0, 0xa0),
    math: Color::Rgb(0xc9, 0xd6, 0xff),
    kw: YELLOW,
    tactic: Color::Rgb(0xe8, 0xb0, 0x4b),
    ty: Color::Rgb(0x8a, 0xb4, 0xf8),
    num: Color::Rgb(0xb3, 0x9b, 0xff),
    string: Color::Rgb(0x6f, 0xd0, 0xa0),
    op: Color::Rgb(0xa2, 0xa4, 0xb3),
};

pub const LIGHT: Theme = Theme {
    bg: Some(CREAM),
    panel: Color::Rgb(0xfb, 0xfa, 0xf6),
    fg: NAVY,
    muted: Color::Rgb(0x5d, 0x5d, 0x66),
    rule: Color::Rgb(0xc8, 0xc4, 0xb8),
    neural: Color::Rgb(0x2f, 0x6b, 0xff),
    lean: Color::Rgb(0x8a, 0x5a, 0x00),
    pending: YELLOW,
    on_pending: NAVY,
    bad: Color::Rgb(0xc4, 0x3b, 0x45),
    good: Color::Rgb(0x1d, 0x6b, 0x45),
    math: Color::Rgb(0x1e, 0x3a, 0x8a),
    kw: Color::Rgb(0x8a, 0x5a, 0x00),
    tactic: Color::Rgb(0xa8, 0x52, 0x0a),
    ty: Color::Rgb(0x2f, 0x6b, 0xff),
    num: Color::Rgb(0x6b, 0x4b, 0xd6),
    string: Color::Rgb(0x1d, 0x6b, 0x45),
    op: Color::Rgb(0x5d, 0x5d, 0x66),
};

/// `term` keeps the dark palette's ink but leaves the terminal's own background showing.
pub const TERM: Theme = Theme { bg: None, ..DARK };

const UNSET: u8 = 0;
const DARK_MODE: u8 = 1;
const LIGHT_MODE: u8 = 2;
const TERM_MODE: u8 = 3;

/// The palette on screen. It is read on every draw, so when the system appearance
/// changes the next frame is painted in the other palette.
static MODE: AtomicU8 = AtomicU8::new(UNSET);

/// ENDO_THEME=dark|light|term|system. Unset or `system`, the palette follows the system
/// appearance (macOS: System Settings, Appearance; Linux: the GNOME colour scheme), and
/// where the system says nothing, COLORFGBG.
pub fn theme() -> &'static Theme {
    let mut m = MODE.load(Ordering::Relaxed);
    if m == UNSET {
        m = pick(
            std::env::var("ENDO_THEME").ok().as_deref(),
            system_is_light(),
            std::env::var("COLORFGBG").ok().as_deref(),
        );
        MODE.store(m, Ordering::Relaxed);
    }
    by_mode(m)
}

fn by_mode(m: u8) -> &'static Theme {
    match m {
        LIGHT_MODE => &LIGHT,
        TERM_MODE => &TERM,
        _ => &DARK,
    }
}

/// True when ENDO_THEME names a palette, which then stays put.
fn pinned(name: Option<&str>) -> bool {
    matches!(
        name.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("light" | "dark" | "term" | "none")
    )
}

// @arch node: Watch the appearance from a background thread
/// Watch the system appearance for as long as the process runs, and switch palettes when it
/// changes. Does nothing when ENDO_THEME pins a palette.
pub fn follow_system() {
    if pinned(std::env::var("ENDO_THEME").ok().as_deref()) {
        return;
    }
    theme();
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if let Some(light) = system_is_light() {
            MODE.store(
                if light { LIGHT_MODE } else { DARK_MODE },
                Ordering::Relaxed,
            );
        }
    });
}

// @arch node: Ask the desktop for its appearance
// @arch io desktop: defaults read, or gsettings get
/// Whether the system is set to a light appearance. None when it does not say.
pub fn system_is_light() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        // The key is "Dark" in dark mode and absent in light mode. Under Auto it follows the switch.
        let out = Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .stderr(Stdio::null())
            .output()
            .ok()?;
        Some(
            !String::from_utf8_lossy(&out.stdout)
                .trim()
                .eq_ignore_ascii_case("dark"),
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        let out = Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "color-scheme"])
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout);
        if !out.status.success() {
            None
        } else if s.contains("dark") {
            Some(false)
        } else if s.contains("light") {
            Some(true)
        } else {
            None
        }
    }
}

fn pick(name: Option<&str>, system_light: Option<bool>, colorfgbg: Option<&str>) -> u8 {
    match name.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("light") => LIGHT_MODE,
        Some("dark") => DARK_MODE,
        Some("term") | Some("none") => TERM_MODE,
        _ => {
            // COLORFGBG is "fg;bg"; a bg of 7 or 15 is a light terminal.
            let light = system_light
                .or_else(|| {
                    colorfgbg
                        .and_then(|s| s.rsplit(';').next())
                        .map(|b| b == "7" || b == "15")
                })
                .unwrap_or(false);
            if light {
                LIGHT_MODE
            } else {
                DARK_MODE
            }
        }
    }
}

impl Theme {
    pub fn base(&self) -> Style {
        let s = Style::default().fg(self.fg);
        match self.bg {
            Some(b) => s.bg(b),
            None => s,
        }
    }
    pub fn dim(&self) -> Style {
        Style::default().fg(self.muted)
    }
    /// A faint wash of `ink` over the background, for added and removed lines.
    pub fn tint(&self, ink: Color) -> Color {
        match (self.bg.unwrap_or(self.panel), ink) {
            (Color::Rgb(a, b, c), Color::Rgb(x, y, z)) => {
                let blend =
                    |base: u8, color: u8| ((u16::from(base) * 7 + u16::from(color)) / 8) as u8;
                Color::Rgb(blend(a, x), blend(b, y), blend(c, z))
            }
            _ => self.panel,
        }
    }
    /// The yellow card: navy on yellow, like the site's "Coming soon" banner.
    pub fn card(&self) -> Style {
        Style::default().fg(self.on_pending).bg(self.pending)
    }
    pub fn math(&self) -> Style {
        Style::default()
            .fg(self.math)
            .add_modifier(Modifier::ITALIC)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_a_theme() {
        let fg = |m| by_mode(m).fg;
        assert_eq!(fg(pick(Some("light"), None, None)), LIGHT.fg);
        assert_eq!(fg(pick(None, None, Some("0;15"))), LIGHT.fg);
        assert_eq!(fg(pick(None, None, Some("15;0"))), DARK.fg);
        assert_eq!(fg(pick(None, None, None)), DARK.fg);
        assert!(by_mode(pick(Some("term"), None, None)).bg.is_none());
        // The system appearance wins over COLORFGBG, and ENDO_THEME wins over both.
        assert_eq!(fg(pick(None, Some(true), Some("15;0"))), LIGHT.fg);
        assert_eq!(fg(pick(Some("system"), Some(false), Some("0;15"))), DARK.fg);
        assert_eq!(fg(pick(Some("dark"), Some(true), None)), DARK.fg);
        assert!(pinned(Some("Light")) && !pinned(Some("system")) && !pinned(None));
    }
}
