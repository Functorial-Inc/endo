// @arch module ui: Print the answer of `endo run` as it streams
//! Outside the full-screen views a printed line cannot be redrawn, so each line waits until no
//! later text can change how it reads. Without color the Markdown goes out untouched.
use super::{
    latex, screen,
    theme::{theme, Theme},
};
use crate::repl::paint::{self, Colors};
use ratatui::{crossterm::terminal, text::Line};
use std::io::Write;

// @arch node: Format Markdown for a terminal, and leave it as written for a pipe or NO_COLOR
pub struct Printer {
    colors: Colors,
    theme: Theme,
    width: usize,
    /// Text that is not printed yet.
    held: String,
    fence: Option<screen::Fence>,
    /// Whether the message has any text, when it is printed as written.
    raw: bool,
}

impl Printer {
    pub fn new() -> Self {
        let colors = Colors::detect();
        let theme = match colors {
            Colors::None => super::theme::TERM,
            _ => *theme(),
        };
        let width = terminal::size().map_or(0, |(w, _)| usize::from(w));
        // Some terminals report no size.
        let width = if width == 0 { 80 } else { width };
        Self::with(colors, theme, width)
    }

    fn with(colors: Colors, theme: Theme, width: usize) -> Self {
        Self {
            colors,
            // The terminal's own background stays, so only code gets one.
            theme: Theme { bg: None, ..theme },
            width,
            held: String::new(),
            fence: None,
            raw: false,
        }
    }

    pub fn push(&mut self, text: &str) {
        show(&self.add(text));
    }

    /// End the message. The next one starts outside any code block.
    pub fn finish(&mut self) {
        show(&self.end());
    }

    fn add(&mut self, text: &str) -> String {
        if self.colors == Colors::None {
            self.raw |= !text.is_empty();
            return text.to_owned();
        }
        let mut out = String::new();
        for piece in text.split_inclusive('\n') {
            let start = self.held.rfind('\n').map_or(0, |i| i + 1);
            self.held.push_str(piece);
            if !piece.ends_with('\n') {
                break;
            }
            let line = self.held[start..].trim();
            if self.fence.is_none() {
                if let Some(lang) = line.strip_prefix("```") {
                    // The first line of an unnamed block says whether it is Lean.
                    let unnamed = lang.is_empty();
                    let opener = self.held.split_off(start);
                    self.flush(&mut out);
                    self.held = opener;
                    if unnamed {
                        continue;
                    }
                } else if !line.is_empty()
                    && !self.held.trim_start().starts_with("```")
                    && latex::unfinished(&self.held)
                {
                    continue;
                }
            }
            self.flush(&mut out);
        }
        out
    }

    fn end(&mut self) -> String {
        let mut out = String::new();
        if std::mem::take(&mut self.raw) {
            out.push('\n');
        }
        self.flush(&mut out);
        self.fence = None;
        out
    }

    fn flush(&mut self, out: &mut String) {
        if self.held.is_empty() {
            return;
        }
        let held = std::mem::take(&mut self.held);
        let text = held.strip_suffix('\n').unwrap_or(&held);
        let mut rows = Vec::new();
        screen::rows(
            &mut rows,
            text,
            &self.theme,
            self.width,
            false,
            &mut self.fence,
        );
        for row in rows {
            self.line(row, out);
        }
    }

    fn line(&self, mut row: Line, out: &mut String) {
        // The views leave a margin of one cell. Here it would end up in copied text.
        if let Some(first) = row.spans.first_mut() {
            first.content = first
                .content
                .strip_prefix(' ')
                .unwrap_or("")
                .to_owned()
                .into();
        }
        out.push_str(&paint::line(&row, self.colors));
        let width = row.width();
        // Extend a code block to the right edge. Erasing on a full row would take its last letter.
        if row.style.bg.is_some() && (width == 0 || !width.is_multiple_of(self.width)) {
            out.push_str(&paint::sgr(row.style, self.colors));
            out.push_str("\x1b[K\x1b[0m");
        }
        out.push('\n');
    }
}

fn show(text: &str) {
    if !text.is_empty() {
        print!("{text}");
        let _ = std::io::stdout().flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::theme::DARK;

    const ANSWER: &str = "## Proof\n**Checked** with `rfl`, so $n^2$ is\n$$\n\\alpha\n$$\n\n- one\n\n```lean\ntheorem t : 1 = 1 := rfl -- $x^2$\n\n```\n```\ndef a := 1\n```\ncosts $5\nend";

    fn print(text: &str, size: usize, colors: Colors) -> String {
        let mut p = Printer::with(colors, DARK, 40);
        let chars: Vec<_> = text.chars().collect();
        let mut out: String = chars
            .chunks(size)
            .map(|c| p.add(&c.iter().collect::<String>()))
            .collect();
        out.push_str(&p.end());
        out
    }

    fn plain(text: &str) -> String {
        let mut parts = text.split('\x1b');
        let first = parts.next().unwrap().to_owned();
        parts.fold(first, |out, s| {
            out + s.split_once(['m', 'K']).map_or("", |(_, rest)| rest)
        })
    }

    #[test]
    fn an_answer_is_formatted_the_same_however_it_arrives() {
        let whole = print(ANSWER, usize::MAX, Colors::True);
        for size in [1, 2, 7] {
            assert_eq!(print(ANSWER, size, Colors::True), whole, "{size}");
        }
        let shown = plain(&whole);
        let rows: Vec<_> = shown.lines().filter(|l| !l.starts_with('─')).collect();
        assert_eq!(
            rows,
            [
                "Proof",
                "Checked with rfl, so n² is",
                "α",
                "",
                "• one",
                "",
                "theorem t : 1 = 1 := rfl -- $x^2$",
                "",
                "def a := 1",
                "costs $5",
                "end"
            ]
        );
        assert!(whole.contains("\x1b[1mChecked\x1b[0m"));
        // Both blocks are highlighted as Lean, also the one that does not say so.
        let keyword = DARK.base().fg(DARK.kw).bg(DARK.panel).bold();
        for word in ["theorem", "def"] {
            let colored = paint::run(word, keyword, Colors::True);
            assert!(whole.contains(&colored), "{word}");
        }
    }

    #[test]
    fn lines_appear_as_soon_as_they_are_settled() {
        let mut p = Printer::with(Colors::True, DARK, 40);
        assert_eq!(p.add("a **b"), "");
        assert_eq!(plain(&p.add("**\nc")), "a b\n");
        assert_eq!(plain(&p.add(" $x\n")), "");
        assert_eq!(plain(&p.add("^2$\n```lean\n")).lines().count(), 2);
        assert_eq!(plain(&p.add("def a := 1\n")), "def a := 1\n");
        // A message that stops inside a block does not color the next one.
        p.end();
        assert_eq!(p.add("plain\n"), "plain\n");
    }

    #[test]
    fn a_pipe_gets_the_markdown_as_written() {
        assert_eq!(print(ANSWER, 3, Colors::None), format!("{ANSWER}\n"));
        assert_eq!(print("", 1, Colors::None), "");
    }
}
