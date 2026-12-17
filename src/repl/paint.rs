// @arch module ui: Styled text as plain SGR escapes
//! Styled text for a terminal that is not ratatui's: the REPL draws inline, so its colours are
//! plain SGR escapes. 24-bit colour when the terminal says it has it (`COLORTERM`), else the
//! nearest of the 256 xterm colours. No colour at all when `NO_COLOR` is set or nobody is looking.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use std::io::IsTerminal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colors {
    None,
    Xterm256,
    True,
}

impl Colors {
    // @arch node: How many colors this terminal shows
    /// What a terminal on stdout can show, as https://no-color.org asks.
    pub fn detect() -> Colors {
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        if no_color || !std::io::stdout().is_terminal() {
            return Colors::None;
        }
        let truecolor =
            std::env::var("COLORTERM").is_ok_and(|v| matches!(v.trim(), "truecolor" | "24bit"));
        if truecolor {
            Colors::True
        } else {
            Colors::Xterm256
        }
    }
}

fn cube(v: u8) -> u8 {
    if v < 48 {
        0
    } else if v < 115 {
        1
    } else {
        (v - 35) / 40
    }
}

/// The nearest xterm colour: the 6×6×6 cube or the grey ramp, whichever is closer.
fn xterm(r: u8, g: u8, b: u8) -> u8 {
    let level = |i: u8| if i == 0 { 0 } else { 55 + 40 * i as i32 };
    let (cr, cg, cb) = (cube(r), cube(g), cube(b));
    let dist = |x: i32, y: i32, z: i32| {
        (x - r as i32).pow(2) + (y - g as i32).pow(2) + (z - b as i32).pow(2)
    };
    let c = dist(level(cr), level(cg), level(cb));
    let avg = (r as i32 + g as i32 + b as i32) / 3;
    let gi = ((avg - 8).max(0) / 10).min(23);
    let gv = 8 + 10 * gi;
    if dist(gv, gv, gv) < c {
        232 + gi as u8
    } else {
        16 + 36 * cr + 6 * cg + cb
    }
}

fn color(c: Color, colors: Colors, ground: u8) -> Option<String> {
    let basic = |n: u8| Some(format!("{}", ground + n));
    match c {
        Color::Reset => None,
        Color::Black => basic(0),
        Color::Red => basic(1),
        Color::Green => basic(2),
        Color::Yellow => basic(3),
        Color::Blue => basic(4),
        Color::Magenta => basic(5),
        Color::Cyan => basic(6),
        Color::Gray => basic(7),
        Color::DarkGray => Some(format!("{};5;8", ground + 8)),
        Color::LightRed
        | Color::LightGreen
        | Color::LightYellow
        | Color::LightBlue
        | Color::LightMagenta
        | Color::LightCyan
        | Color::White => {
            let n = match c {
                Color::LightRed => 9,
                Color::LightGreen => 10,
                Color::LightYellow => 11,
                Color::LightBlue => 12,
                Color::LightMagenta => 13,
                Color::LightCyan => 14,
                _ => 15,
            };
            Some(format!("{};5;{n}", ground + 8))
        }
        Color::Indexed(n) => Some(format!("{};5;{n}", ground + 8)),
        Color::Rgb(r, g, b) if colors == Colors::True => {
            Some(format!("{};2;{r};{g};{b}", ground + 8))
        }
        Color::Rgb(r, g, b) => Some(format!("{};5;{}", ground + 8, xterm(r, g, b))),
    }
}

/// The escape that starts `style`, or nothing for the plain style.
pub fn sgr(style: Style, colors: Colors) -> String {
    if colors == Colors::None {
        return String::new();
    }
    let mut parts: Vec<String> = Vec::new();
    let m = style.add_modifier;
    for (bit, code) in [
        (Modifier::BOLD, "1"),
        (Modifier::DIM, "2"),
        (Modifier::ITALIC, "3"),
        (Modifier::UNDERLINED, "4"),
        (Modifier::REVERSED, "7"),
    ] {
        if m.contains(bit) {
            parts.push(code.into());
        }
    }
    parts.extend(style.fg.and_then(|c| color(c, colors, 30)));
    parts.extend(style.bg.and_then(|c| color(c, colors, 40)));
    if parts.is_empty() {
        String::new()
    } else {
        format!("\x1b[{}m", parts.join(";"))
    }
}

/// One run of text in its style, reset after.
pub fn run(text: &str, style: Style, colors: Colors) -> String {
    let start = sgr(style, colors);
    if start.is_empty() {
        text.to_owned()
    } else {
        format!("{start}{text}\x1b[0m")
    }
}

/// A line of spans as terminal text, with no line break.
pub fn line(l: &Line<'_>, colors: Colors) -> String {
    l.spans
        .iter()
        .filter(|s| !s.content.is_empty())
        .map(|s| run(&s.content, l.style.patch(s.style), colors))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::text::Span;

    #[test]
    fn styles_become_escapes_only_when_wanted() {
        let s = Style::default()
            .fg(Color::Rgb(0xf7, 0xcf, 0x4a))
            .add_modifier(Modifier::BOLD);
        assert_eq!(
            run("def", s, Colors::True),
            "\x1b[1;38;2;247;207;74mdef\x1b[0m"
        );
        assert_eq!(
            run("def", s, Colors::Xterm256),
            "\x1b[1;38;5;221mdef\x1b[0m"
        );
        assert_eq!(run("def", s, Colors::None), "def");
        assert_eq!(run("x", Style::default(), Colors::True), "x");
        let l = Line::from(vec![Span::raw("a "), Span::styled("b", s)]);
        assert_eq!(line(&l, Colors::None), "a b");
        // A word keeps its own color on a styled line.
        let l = l.style(Style::default().fg(Color::Red));
        assert_eq!(
            line(&l, Colors::True),
            "\x1b[31ma \x1b[0m\x1b[1;38;2;247;207;74mb\x1b[0m"
        );
    }

    #[test]
    fn greys_and_colours_find_their_nearest() {
        assert_eq!(xterm(0, 0, 0), 16);
        assert_eq!(xterm(255, 255, 255), 231);
        assert_eq!(xterm(0x80, 0x80, 0x80), 244);
        assert_eq!(xterm(255, 0, 0), 196);
    }
}
