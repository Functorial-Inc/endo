//! Colour Rust and Lean as HTML. Lean goes through the highlighter Endo uses in the terminal.
use crate::tui::highlight::{highlight, is_lean, LeanState};
use crate::tui::theme::{Theme, DARK, LIGHT};
use ratatui::style::{Color, Modifier, Style};
use std::fmt::Write;

/// Each colour is its own index into `NAMES`, so a style says which CSS class it needs.
const MARKS: Theme = Theme {
    kw: Color::Indexed(0),
    tactic: Color::Indexed(1),
    ty: Color::Indexed(2),
    num: Color::Indexed(3),
    string: Color::Indexed(4),
    op: Color::Indexed(5),
    muted: Color::Indexed(6),
    bad: Color::Indexed(7),
    lean: Color::Indexed(8),
    ..DARK
};

const NAMES: [&str; 9] = [
    "kw", "tactic", "ty", "num", "string", "op", "comment", "bad", "goal",
];

#[rustfmt::skip]
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if",
    "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct",
    "super", "trait", "true", "type", "unsafe", "use", "where", "while",
];

#[rustfmt::skip]
const PRIMITIVES: &[&str] = &[
    "bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "str", "u8", "u16", "u32", "u64", "u128", "usize",
];

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The syntax colours of one palette, as CSS variables.
fn variables(th: &Theme) -> String {
    let colors = [
        th.kw, th.tactic, th.ty, th.num, th.string, th.op, th.muted, th.bad, th.lean,
    ];
    let mut s = String::new();
    for (name, c) in NAMES.iter().zip(colors) {
        if let Color::Rgb(r, g, b) = c {
            write!(s, "--s-{name}: #{r:02x}{g:02x}{b:02x}; ").unwrap();
        }
    }
    s.trim_end().to_owned()
}

pub fn light() -> String {
    variables(&LIGHT)
}

pub fn dark() -> String {
    variables(&DARK)
}

pub fn classes() -> String {
    NAMES
        .iter()
        .map(|n| format!(".s-{n} {{ color: var(--s-{n}); }}\n"))
        .collect()
}

fn span(out: &mut String, text: &str, style: Style) {
    let mut class = match style.fg {
        Some(Color::Indexed(i)) => format!("s-{}", NAMES[i as usize]),
        _ => String::new(),
    };
    for (bit, name) in [
        (Modifier::BOLD, " b"),
        (Modifier::ITALIC, " i"),
        (Modifier::UNDERLINED, " u"),
    ] {
        if style.add_modifier.contains(bit) {
            class.push_str(name);
        }
    }
    let text = escape(text);
    if class.is_empty() {
        out.push_str(&text);
    } else {
        write!(out, "<span class=\"{}\">{text}</span>", class.trim()).unwrap();
    }
}

/// A fenced block. A language with no highlighter is only escaped.
pub fn block(lang: &str, text: &str) -> String {
    if is_lean(lang, text.lines().next()) {
        lean(text)
    } else if matches!(lang.trim(), "rust" | "rs") {
        rust(text)
    } else {
        escape(text)
    }
}

fn lean(text: &str) -> String {
    let mut state = LeanState::default();
    let mut out = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        for s in highlight(line, &mut state, &MARKS, Style::default()) {
            span(&mut out, &s.content, s.style);
        }
    }
    out
}

pub fn rust(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    let word = |ch: char| ch.is_alphanumeric() || ch == '_';
    let plain = Style::default();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let start = i;
        let ch = c[i];
        let mut style = plain;
        if ch == '/' && at(i + 1) == '/' {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            style = plain.fg(MARKS.muted).add_modifier(Modifier::ITALIC);
        } else if ch == '/' && at(i + 1) == '*' {
            let mut depth = 0;
            while i < c.len() {
                match (c[i], at(i + 1)) {
                    ('/', '*') => depth += 1,
                    ('*', '/') => depth -= 1,
                    _ => {
                        i += 1;
                        continue;
                    }
                }
                i += 2;
                if depth == 0 {
                    break;
                }
            }
            style = plain.fg(MARKS.muted).add_modifier(Modifier::ITALIC);
        } else if let Some(end) = string(&c, i) {
            i = end;
            style = plain.fg(MARKS.string);
        } else if ch == '\'' {
            // A lifetime is a quote and a name with no closing quote.
            if word(at(i + 1)) && at(i + 2) != '\'' {
                i += 1;
                while word(at(i)) {
                    i += 1;
                }
                style = plain.fg(MARKS.ty);
            } else {
                i = quoted(&c, i);
                style = plain.fg(MARKS.string);
            }
        } else if ch == '#' && (at(i + 1) == '[' || at(i + 1) == '!' && at(i + 2) == '[') {
            let mut depth = 0;
            while i < c.len() {
                if let Some(end) = string(&c, i) {
                    i = end;
                    continue;
                }
                match c[i] {
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    _ => {}
                }
                i += 1;
                if depth == 0 && c[i - 1] == ']' {
                    break;
                }
            }
            style = plain.fg(MARKS.muted);
        } else if ch.is_ascii_digit() {
            while word(at(i)) || at(i) == '.' && at(i + 1).is_ascii_digit() {
                i += 1;
            }
            style = plain.fg(MARKS.num);
        } else if word(ch) {
            while word(at(i)) {
                i += 1;
            }
            let name: String = c[start..i].iter().collect();
            if KEYWORDS.contains(&name.as_str()) {
                style = plain.fg(MARKS.kw).add_modifier(Modifier::BOLD);
            } else if at(i) == '!' && at(i + 1) != '=' {
                i += 1;
                style = plain.fg(MARKS.tactic);
            } else if PRIMITIVES.contains(&name.as_str()) || ch.is_uppercase() {
                style = plain.fg(MARKS.ty);
            }
        } else if ch.is_ascii_punctuation() && !"(){}[],;".contains(ch) {
            i += 1;
            while "+-*/%=<>&|^!?.:@".contains(at(i))
                && !(at(i) == '/' && matches!(at(i + 1), '/' | '*'))
            {
                i += 1;
            }
            style = plain.fg(MARKS.op);
        } else {
            i += 1;
        }
        i = i.min(c.len());
        span(&mut out, &c[start..i].iter().collect::<String>(), style);
    }
    out
}

/// The end of a quoted literal that opens at `i`, minding escapes.
fn quoted(c: &[char], i: usize) -> usize {
    let mut j = i + 1;
    while j < c.len() && c[j] != c[i] {
        j += if c[j] == '\\' { 2 } else { 1 };
    }
    (j + 1).min(c.len())
}

/// The end of a plain, byte or raw string that opens at `i`.
fn string(c: &[char], i: usize) -> Option<usize> {
    let mut j = i;
    if matches!(c.get(j), Some('b' | 'c')) {
        j += 1;
    }
    if c.get(j) == Some(&'"') {
        return Some(quoted(c, j));
    }
    if c.get(j) != Some(&'r') {
        return None;
    }
    let hashes = c[j + 1..].iter().take_while(|&&h| h == '#').count();
    let open = j + 1 + hashes;
    if c.get(open) != Some(&'"') {
        return None;
    }
    let closes = |k: usize| c[k] == '"' && c[k + 1..].iter().take(hashes).all(|&h| h == '#');
    let end = (open + 1..c.len()).find(|&k| k + hashes < c.len() && closes(k));
    Some(end.map_or(c.len(), |k| k + 1 + hashes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text a browser would show.
    fn shown(html: &str) -> String {
        let mut out = String::new();
        let mut tag = false;
        for ch in html.chars() {
            match ch {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => out.push(ch),
                _ => {}
            }
        }
        out.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&amp;", "&")
    }

    #[test]
    fn colours_rust() {
        let html = rust(
            "#[a(\"]\")]\npub fn f<'a>(x: &'a str) -> u8 { b\"\\\"}\"; '\"'; go!(1) } // it's",
        );
        for part in [
            "<span class=\"s-comment\">#[a(&quot;]&quot;)]</span>",
            "<span class=\"s-kw b\">pub</span>",
            "<span class=\"s-ty\">'a</span>",
            "<span class=\"s-ty\">str</span>",
            "<span class=\"s-string\">b&quot;\\&quot;}&quot;</span>",
            "<span class=\"s-string\">'&quot;'</span>",
            "<span class=\"s-tactic\">go!</span>",
            "<span class=\"s-num\">1</span>",
            "<span class=\"s-comment i\">// it's</span>",
        ] {
            assert!(html.contains(part), "{part} in {html}");
        }
    }

    #[test]
    fn loses_nothing_from_real_source() {
        for text in [
            include_str!("code.rs"),
            include_str!("source.rs"),
            include_str!("../../src/auth.rs"),
            include_str!("../../src/spec/mod.rs"),
            "r#\"open",
            "'",
            "\"\\",
            "/* /* */",
        ] {
            assert_eq!(shown(&rust(text)), text);
        }
    }

    #[test]
    fn colours_lean_across_lines_and_leaves_other_text_alone() {
        let text = "def x : Nat := 1 /- a\nb -/\n  sorry";
        let html = block("lean", text);
        assert_eq!(shown(&html), text);
        assert!(html.contains("<span class=\"s-kw b\">def</span>"), "{html}");
        assert!(html.contains("<span class=\"s-comment i\">b -/</span>"));
        assert!(html.contains("<span class=\"s-bad b u\">sorry</span>"));
        assert_eq!(block("sh", "let a < b"), "let a &lt; b");
        assert_eq!(light().matches("--s-").count(), NAMES.len());
    }
}
