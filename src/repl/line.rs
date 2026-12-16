// @arch module ui: The inline prompt: editing, highlighting and history
//! The REPL's prompt: `tui::editor::Editor` drawn inline below what is already on the terminal,
//! not on a screen of its own, so a session reads like a shell's. The input is highlighted as Lean
//! as it is typed, a pending `\name` is underlined with its symbol shown below, and Enter adds a
//! line while the input is visibly unfinished.
//!
//! Drawing is a pure function of the editor (`frame`), and keys are a pure function on it (`key`),
//! so only `read` touches the terminal.

use super::paint::{self, Colors};
use super::Got;
use crate::auth::clean;
use crate::tui::editor::Editor;
use crate::tui::highlight::{highlight, LeanState};
use crate::tui::theme::{theme, Theme};
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers,
};
use ratatui::crossterm::{execute, terminal};
use ratatui::style::{Modifier, Style};
use std::io::Write;
use std::path::PathBuf;
use unicode_width::UnicodeWidthChar;

const PROMPT: &str = "lean> ";
const MORE: &str = "  ... ";
const WRAP: &str = "      ";
const PROMPT_W: usize = 6;

/// A drawn row: the prompt it starts with, then characters in their styles.
#[derive(Debug, PartialEq)]
pub struct Row {
    pub prompt: &'static str,
    pub cells: Vec<(char, Style)>,
}

/// What `frame` draws: rows, the hint under them, and where the cursor goes.
pub struct Frame {
    pub rows: Vec<Row>,
    pub hint: Option<String>,
    pub cursor: (usize, usize),
}

/// The width the editor wraps at: the terminal less the prompt, and one column spare so the
/// cursor never sits past the edge.
fn text_width(cols: usize) -> usize {
    cols.saturating_sub(PROMPT_W + 1).max(1)
}

/// The input, highlighted and wrapped. `cursor` is (row, column) in terminal cells.
pub fn frame(ed: &Editor, cols: usize, th: &Theme) -> Frame {
    let w = text_width(cols);
    let text = &ed.text;
    // Each character's style, line by line, so a block comment carries over.
    let mut styles = Vec::with_capacity(text.len());
    let mut st = LeanState::default();
    for (i, l) in ed.string().split('\n').enumerate() {
        if i > 0 {
            styles.push(Style::default());
        }
        for span in highlight(l, &mut st, th, Style::default()) {
            styles.extend(span.content.chars().map(|_| span.style));
        }
    }
    if let Some((s, e)) = ed.abbr() {
        for st in &mut styles[s..e] {
            *st = st.add_modifier(Modifier::UNDERLINED);
        }
    }
    let cells = ed.cells(w);
    let n = cells.last().map_or(0, |c| c.1) + 1;
    let mut rows: Vec<Row> = (0..n)
        .map(|y| Row {
            prompt: if y == 0 { PROMPT } else { WRAP },
            cells: Vec::new(),
        })
        .collect();
    for (i, c) in text.iter().enumerate() {
        if *c == '\n' {
            rows[cells[i + 1].1].prompt = MORE;
        } else {
            rows[cells[i].1].cells.push((*c, styles[i]));
        }
    }
    let (x, y) = cells[ed.cur.min(text.len())];
    let hint = ed
        .abbr_hint()
        .map(|(typed, sym)| format!("{typed} → {sym}   Tab converts it"));
    let hint = match (ed.mode(), hint) {
        (Some(mode), Some(s)) => Some(format!("{mode} · {s}")),
        (Some(mode), None) => Some(mode.to_string()),
        (_, hint) => hint,
    };
    Frame {
        rows,
        hint,
        cursor: (y, PROMPT_W + x),
    }
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '\'' | '!' | '?' | '.')
}

fn closer(c: char) -> Option<char> {
    Some(match c {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '⟨' => '⟩',
        '⦃' => '⦄',
        '⟦' => '⟧',
        '«' => '»',
        '⁅' => '⁆',
        _ => return None,
    })
}

/// A line without its `--` comment.
fn code(line: &str) -> &str {
    let mut string = false;
    let mut escaped = false;
    let mut dash = None;
    for (i, c) in line.char_indices() {
        if string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => string = false,
                _ => (),
            }
        } else if c == '"' {
            string = true;
        } else if c == '-' && dash.is_some_and(|d| d + 1 == i) {
            return &line[..i - 1];
        } else if c == '-' {
            dash = Some(i);
        }
    }
    line
}

fn ends_with_word(line: &str, words: &[&str]) -> bool {
    let last = code(line).trim_end();
    words.iter().any(|w| {
        last.strip_suffix(w)
            .is_some_and(|head| !head.chars().next_back().is_some_and(is_ident))
    })
}

/// The line opens a block that indented lines go on: `:=`, `by`, `where`, `=>` and the like.
fn opens(line: &str) -> bool {
    let last = code(line).trim_end();
    [":=", "=>", "↦"].iter().any(|s| last.ends_with(s))
        || ends_with_word(
            line,
            &[
                "by", "where", "do", "then", "else", "with", "fun", "λ", "calc", "from",
            ],
        )
}

/// The line ends where Lean expects more: a block opener, or an arrow, operator, colon or comma.
fn continues(line: &str) -> bool {
    let last = code(line).trim_end();
    opens(line)
        || [
            ":", "->", "→", "←", "↔", "<|", "|>", "$", ",", "=", "+", "*", "∧", "∨", "×", "∘",
            "<;>",
        ]
        .iter()
        .any(|s| last.ends_with(s))
}

// @arch node: Whether Enter should add a line instead of running
/// The input is visibly unfinished: a bracket, string or block comment open, a last line that
/// ends in `:=`, `by`, `where` or the like, or an indented block under such a line that no empty
/// line has ended yet.
pub fn unfinished(text: &str) -> bool {
    if text.trim_start().starts_with(':') {
        return false;
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let n = lines.len();
    // Two empty lines end anything, so a stray bracket cannot hold the prompt.
    if n >= 3 && lines[n - 1].trim().is_empty() && lines[n - 2].trim().is_empty() {
        return false;
    }
    let cs: Vec<char> = text.chars().collect();
    let mut open: Vec<char> = Vec::new();
    let (mut comment, mut string, mut broken) = (0u32, false, false);
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let next = cs.get(i + 1).copied();
        if comment > 0 {
            if c == '/' && next == Some('-') {
                comment += 1;
                i += 1;
            } else if c == '-' && next == Some('/') {
                comment -= 1;
                i += 1;
            }
        } else if string {
            if c == '\\' {
                i += 1;
            } else if c == '"' {
                string = false;
            }
        } else if c == '-' && next == Some('-') {
            i = cs[i..]
                .iter()
                .position(|c| *c == '\n')
                .map_or(cs.len(), |n| i + n);
            continue;
        } else if c == '/' && next == Some('-') {
            comment = 1;
            i += 1;
        } else if c == '"' {
            string = true;
        } else if c == '\'' && (i == 0 || !is_ident(cs[i - 1])) && cs.get(i + 2) == Some(&'\'') {
            // A character literal such as '(' holds no bracket.
            i += 2;
        } else if let Some(close) = closer(c) {
            open.push(close);
        } else if matches!(c, ')' | ']' | '}' | '⟩' | '⦄' | '⟧' | '»' | '⁆')
            && open.pop() != Some(c)
        {
            broken = true;
        }
        i += 1;
    }
    if comment > 0 || string || (!open.is_empty() && !broken) {
        return true;
    }
    let last = lines[n - 1];
    if code(last).trim().is_empty() {
        return false;
    }
    continues(last) || (last.starts_with([' ', '\t']) && lines[..n - 1].iter().any(|l| opens(l)))
}

/// The indentation for a line added after `text`: the last line's, and two more after an opener.
fn indent(text: &str) -> String {
    let last = text.rsplit('\n').next().unwrap_or("");
    let mut s: String = last.chars().take_while(|c| *c == ' ').collect();
    if unfinished(last.trim_start()) {
        s.push_str("  ");
    }
    s
}

/// What a key did.
#[derive(Debug, PartialEq)]
pub enum Did {
    Edit,
    Submit,
    Eof,
    Interrupt,
    Redraw,
}

// @arch node: Apply one key to the editor
/// A key on the editor. `w` is the width the editor wraps at.
pub fn key(ed: &mut Editor, k: KeyEvent, w: usize) -> Did {
    use KeyCode::*;
    let Some(k) = ed.map_key(k) else {
        return Did::Edit;
    };
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let alt = k.modifiers.contains(KeyModifiers::ALT);
    let shift = k.modifiers.contains(KeyModifiers::SHIFT);
    if ed.abbr().is_some() && matches!(k.code, Tab | Enter) {
        ed.finish_abbr();
        if k.code == Tab {
            return Did::Edit;
        }
    }
    match k.code {
        Char('c') if ctrl => return Did::Interrupt,
        Char('d') if ctrl && ed.is_empty() => return Did::Eof,
        Char('d') if ctrl => ed.delete(),
        Char('l') if ctrl => return Did::Redraw,
        Enter if alt || shift => ed.insert('\n'),
        Char('j') if ctrl => ed.insert('\n'),
        Enter if ed.cur > 0 && ed.text[ed.cur - 1] == '\\' => {
            ed.backspace();
            ed.insert('\n');
        }
        Enter if ed.cur == ed.text.len() && unfinished(&ed.string()) => {
            let pad = indent(&ed.string());
            ed.insert('\n');
            ed.insert_str(&pad);
        }
        Enter => return Did::Submit,
        Tab => ed.insert_str("  "),
        Up => ed.up(w),
        Down => ed.down(w),
        Char('p') if ctrl => ed.up(w),
        Char('n') if ctrl => ed.down(w),
        Left if alt || ctrl => ed.back_word(),
        Right if alt || ctrl => ed.forward_word(),
        Left => ed.left(),
        Right => ed.right(),
        Home => ed.home(),
        End => ed.end(),
        Char('a') if ctrl => ed.home(),
        Char('e') if ctrl => ed.end(),
        Char('b') if ctrl => ed.left(),
        Char('f') if ctrl => ed.right(),
        Char('u') if ctrl => ed.kill_line_back(),
        Char('k') if ctrl => ed.kill_line(),
        Char('w') if ctrl => ed.kill_blank_word_back(),
        Char('d') | Delete if alt => ed.kill_word(),
        Backspace if alt || ctrl => ed.kill_word_back(),
        Char('y') if ctrl => ed.yank(),
        Char('y') if alt => ed.yank_pop(),
        Char('t') if ctrl => ed.transpose(),
        Char('_' | '7' | '/') if ctrl => ed.undo(),
        Char('h') if ctrl => ed.backspace(),
        Backspace => ed.backspace(),
        Delete => ed.delete(),
        Char(c) if !ctrl && !alt && !c.is_control() => ed.insert(c),
        _ => (),
    }
    Did::Edit
}

/// Pasted text, as one edit: line breaks kept, escapes gone, tabs as spaces.
pub fn paste(ed: &mut Editor, s: &str) {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    ed.insert_str(&clean(&s).replace('\t', "  "));
}

// @arch node: The prompt and its history file
pub struct Reader {
    ed: Editor,
    history: Option<PathBuf>,
    colors: Colors,
    /// The row the cursor is on, counted from the first row drawn.
    at: usize,
}

/// Leaves raw mode and bracketed paste however `read` ends.
struct Raw;

impl Raw {
    fn on() -> std::io::Result<Raw> {
        terminal::enable_raw_mode()?;
        let _ = execute!(std::io::stdout(), EnableBracketedPaste);
        Ok(Raw)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        let _ = execute!(std::io::stdout(), DisableBracketedPaste);
        let _ = terminal::disable_raw_mode();
    }
}

impl Reader {
    // @arch node: Load history and start an empty prompt
    pub fn new(history: Option<PathBuf>, colors: Colors) -> Reader {
        let mut ed = Editor::configured();
        if let Some(p) = &history {
            ed.load_history(p);
        }
        Reader {
            ed,
            history,
            colors,
            at: 0,
        }
    }

    fn size() -> (usize, usize) {
        terminal::size()
            .map(|(c, r)| (c.max(10) as usize, r.max(3) as usize))
            .unwrap_or((80, 24))
    }

    /// Draw the input over the last drawing. `last` draws it whole, with no hint, and leaves the
    /// cursor after it for whatever is printed next.
    fn draw(&mut self, last: bool) -> std::io::Result<()> {
        let (cols, height) = Self::size();
        let th = theme();
        let f = frame(&self.ed, cols, th);
        let mut rows: Vec<String> = f
            .rows
            .iter()
            .map(|r| {
                let prompt = if r.prompt == PROMPT {
                    Style::default().fg(th.lean).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(th.muted)
                };
                let mut s = paint::run(r.prompt, prompt, self.colors);
                let mut i = 0;
                while i < r.cells.len() {
                    let style = r.cells[i].1;
                    let run: String = r.cells[i..]
                        .iter()
                        .take_while(|c| c.1 == style)
                        .map(|c| c.0)
                        .collect();
                    i += run.chars().count();
                    s.push_str(&paint::run(&run, style, self.colors));
                }
                s
            })
            .collect();
        let (mut cy, cx) = f.cursor;
        if last {
            cy = rows.len() - 1;
        } else {
            // A long input shows the rows around the cursor.
            let room = height - 1 - usize::from(f.hint.is_some());
            if rows.len() > room {
                let top = (cy + 1).saturating_sub(room).min(rows.len() - room);
                rows = rows.split_off(top);
                rows.truncate(room);
                cy -= top;
            }
            if let Some(h) = &f.hint {
                let h: String = h
                    .chars()
                    .scan(0, |w, c| {
                        *w += c.width().unwrap_or(0);
                        (*w < cols).then_some(c)
                    })
                    .collect();
                rows.push(paint::run(&h, Style::default().fg(th.muted), self.colors));
            }
        }
        let mut s = String::new();
        if self.at > 0 {
            s.push_str(&format!("\x1b[{}A", self.at));
        }
        s.push_str("\r\x1b[J");
        s.push_str(&rows.join("\r\n"));
        if last {
            s.push_str("\r\n");
            self.at = 0;
        } else {
            let up = rows.len() - 1 - cy;
            if up > 0 {
                s.push_str(&format!("\x1b[{up}A"));
            }
            s.push('\r');
            if cx > 0 {
                s.push_str(&format!("\x1b[{cx}C"));
            }
            self.at = cy;
        }
        let mut so = std::io::stdout().lock();
        so.write_all(s.as_bytes())?;
        so.flush()
    }

    // @arch node: Read one input in raw mode, then restore the terminal
    // @arch io user: Keys and pastes
    /// One input from the person.
    pub fn read(&mut self) -> std::io::Result<Got> {
        let _raw = Raw::on()?;
        self.at = 0;
        self.draw(false)?;
        loop {
            let did = match event::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    key(&mut self.ed, k, text_width(Self::size().0))
                }
                Event::Paste(s) => {
                    paste(&mut self.ed, &s);
                    Did::Edit
                }
                Event::Resize(..) => Did::Edit,
                _ => continue,
            };
            match did {
                Did::Edit => self.draw(false)?,
                Did::Redraw => {
                    print!("\x1b[2J\x1b[H");
                    self.at = 0;
                    self.draw(false)?;
                }
                Did::Eof => {
                    self.draw(true)?;
                    return Ok(Got::Eof);
                }
                Did::Interrupt => {
                    self.ed.finish_abbr();
                    self.draw(true)?;
                    self.ed.take();
                    return Ok(Got::Interrupted);
                }
                Did::Submit => {
                    self.draw(true)?;
                    let text = self.ed.take();
                    let text = text.trim_end().to_owned();
                    if !text.trim().is_empty() {
                        self.ed.remember(&text);
                        if let Some(p) = &self.history {
                            self.ed.save_history(p);
                        }
                    }
                    return Ok(Got::Input(text));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::theme::DARK;

    fn press(ed: &mut Editor, code: KeyCode, mods: KeyModifiers) -> Did {
        key(ed, KeyEvent::new(code, mods), 40)
    }

    fn typed(s: &str) -> (Editor, Did) {
        let mut ed = Editor::default();
        let mut last = Did::Edit;
        for c in s.chars() {
            last = match c {
                '\n' => press(&mut ed, KeyCode::Enter, KeyModifiers::NONE),
                '\t' => press(&mut ed, KeyCode::Tab, KeyModifiers::NONE),
                c => press(&mut ed, KeyCode::Char(c), KeyModifiers::NONE),
            };
            if last == Did::Submit {
                break;
            }
        }
        (ed, last)
    }

    #[test]
    fn enter_runs_a_finished_input_and_continues_an_unfinished_one() {
        assert_eq!(typed("#eval 1 + 1\n").1, Did::Submit);
        let (ed, did) = typed("example : 2 = 2 := by\n");
        assert_eq!(
            (ed.string().as_str(), did),
            ("example : 2 = 2 := by\n  ", Did::Edit)
        );
        // An indented block goes on until an empty line.
        let (ed, did) = typed("theorem t : True := by\nskip\ntrivial\n\n");
        assert_eq!(did, Did::Submit);
        assert_eq!(ed.string(), "theorem t : True := by\n  skip\n  trivial\n  ");
        // A trailing backslash, Alt+Enter and open brackets add a line too.
        let (ed, _) = typed("def x :=\\\n");
        assert_eq!(ed.string(), "def x :=\n");
        let (ed, did) = typed("#check (1 +\n2)\n");
        assert_eq!(
            (ed.string().as_str(), did),
            ("#check (1 +\n  2)", Did::Submit)
        );
        let mut ed = Editor::default();
        ed.set("#eval 1");
        assert_eq!(press(&mut ed, KeyCode::Enter, KeyModifiers::ALT), Did::Edit);
        assert_eq!(ed.string(), "#eval 1\n");
    }

    #[test]
    fn what_reads_as_unfinished() {
        for s in [
            "def f (n : Nat) :",
            "example : True := by",
            "def f : Nat → Nat :=\n  fun n =>\n    n + 1",
            "instance : Inhabited Nat where",
            "#eval [1, 2,",
            "/- a comment",
            "def s := \"open",
            "theorem t : ∀ n : Nat,",
            "def f := fun x =>",
        ] {
            assert!(unfinished(s), "{s:?}");
        }
        for s in [
            "#eval 1 + 1",
            "def x := 2",
            "example : x = 2 := rfl",
            "theorem t : True := by\n  trivial\n",
            "def f := 1 -- ends with by",
            "#eval '('",
            "def bad := )",
            ":load F.lean",
            "#eval (1 +\n\n\n",
            "def by_x := 1",
            "#check h'",
            "#check (1 +\n  2)",
            "theorem t : True := by\n  trivial\n  ",
        ] {
            assert!(!unfinished(s), "{s:?}");
        }
    }

    #[test]
    fn the_frame_highlights_wraps_and_shows_the_pending_symbol() {
        let mut ed = Editor::default();
        for c in "def f : Nat \\to".chars() {
            ed.insert(c);
        }
        let f = frame(&ed, 80, &DARK);
        assert_eq!(f.rows.len(), 1);
        assert_eq!(f.rows[0].prompt, PROMPT);
        let (c, style) = f.rows[0].cells[0];
        assert_eq!((c, style.fg), ('d', Some(DARK.kw)));
        // The pending name is underlined, and its symbol shown below.
        let last = f.rows[0].cells.last().unwrap();
        assert_eq!(last.0, 'o');
        assert!(last.1.add_modifier.contains(Modifier::UNDERLINED));
        assert_eq!(f.hint.as_deref(), Some("\\to → →   Tab converts it"));
        assert_eq!(f.cursor, (0, PROMPT_W + 15));
        // Tab converts it, and the hint goes.
        assert_eq!(key(&mut ed, KeyEvent::from(KeyCode::Tab), 40), Did::Edit);
        assert_eq!(ed.string(), "def f : Nat →");
        assert!(frame(&ed, 80, &DARK).hint.is_none());
        // A second line has the continuation prompt; a wrapped one has none.
        ed.set("a\nbcdefghijk");
        let f = frame(&ed, PROMPT_W + 1 + 4, &DARK);
        let prompts: Vec<_> = f.rows.iter().map(|r| r.prompt).collect();
        assert_eq!(prompts, [PROMPT, MORE, WRAP, WRAP]);
        assert_eq!(f.cursor, (3, PROMPT_W + 2));
    }

    #[test]
    fn a_paste_keeps_its_lines_and_loses_its_escapes() {
        let mut ed = Editor::default();
        paste(&mut ed, "theorem t :\r\n\tTrue\u{1b}[31m := trivial");
        assert_eq!(ed.string(), "theorem t :\n  True[31m := trivial");
    }
}
