// @arch module ui: The line editor under every prompt, with no terminal in it
//! The input box as a line editor: readline's Emacs keys, a kill ring, undo, and a
//! history that keeps the draft you left. No terminal in here, so every key is testable.

mod keymap;
use super::symbols;
use unicode_width::UnicodeWidthChar;

/// Kills kept for Ctrl+Y and Alt+Y.
const RING: usize = 16;
/// Undo steps kept.
const UNDO: usize = 200;

type Runs = Vec<Vec<(String, bool)>>;

// @arch node: Text, cursor, undo, kill ring and history
#[derive(Default)]
pub struct Editor {
    keys: keymap::Keys,
    pub text: Vec<char>,
    pub cur: usize,
    ring: Vec<Vec<char>>,
    /// The last key was a kill, so the next kill joins it.
    killing: bool,
    /// The last key was a yank: where it starts, and which ring entry it took.
    yanked: Option<(usize, usize)>,
    undo: Vec<(Vec<char>, usize)>,
    /// The last key typed a character, so a run of typing is one undo step.
    typing: bool,
    pub hist: Vec<String>,
    pending_history: Vec<String>,
    hist_i: Option<usize>,
    /// What was in the box when the walk through history began.
    draft: Vec<char>,
    /// The text is a history entry exactly as recalled. Any edit clears it.
    recalled: bool,
    /// A Lean `\\name` is being typed: where its backslash is. The name runs from there to the cursor.
    abbr: Option<usize>,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Editor {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// True while Up and Down are walking history, so they keep walking it past a `/command`.
    pub fn recalled(&self) -> bool {
        self.recalled
    }

    /// The text is a `!command` for the shell.
    pub fn is_shell(&self) -> bool {
        self.text.first() == Some(&'!')
    }

    pub fn string(&self) -> String {
        self.text.iter().collect()
    }

    /// Every command but a kill, a yank or a typed character ends those runs.
    fn other(&mut self) {
        self.finish_abbr();
        self.killing = false;
        self.yanked = None;
        self.typing = false;
    }

    fn save(&mut self) {
        self.recalled = false;
        if self.text.len() < 16_384 && self.undo.last().is_none_or(|(t, _)| t != &self.text) {
            self.undo.push((self.text.clone(), self.cur));
            if self.undo.len() > UNDO {
                self.undo.remove(0);
            }
        }
    }

    /// Ctrl+_: take back the last edit.
    pub fn undo(&mut self) {
        self.abbr = None;
        self.other();
        while let Some((t, c)) = self.undo.pop() {
            if t != self.text {
                self.text = t;
                self.cur = c;
                return;
            }
        }
    }

    pub fn set(&mut self, s: &str) {
        self.abbr = None;
        self.other();
        self.save();
        self.text = s.chars().collect();
        self.cur = self.text.len();
    }

    pub fn clear(&mut self) {
        self.set("");
    }

    /// Empty the box after a send. The sent text is in history, so undo starts fresh.
    pub fn take(&mut self) -> String {
        self.keys.normal = false;
        self.keys.pending = None;
        self.finish_abbr();
        let s = self.string();
        self.other();
        self.text.clear();
        self.cur = 0;
        self.undo.clear();
        self.hist_i = None;
        self.recalled = false;
        self.draft.clear();
        s
    }

    /// A typed character. After a backslash it spells a Lean abbreviation, as in a Lean file:
    /// `\\N` and a space is ℕ, and `\\alpha` turns to α on its last letter because no name is longer.
    pub fn insert(&mut self, c: char) {
        if let Some(s) = self.abbr {
            let mut name: String = self.text[s + 1..self.cur].iter().collect();
            name.push(c);
            if symbols::is_prefix(&name) {
                self.put(c);
                if symbols::complete(&name) {
                    self.finish_abbr();
                }
                return;
            }
            // The name cannot grow by this character, so it is done and the character follows it.
            self.finish_abbr();
        }
        self.put(c);
        // A `!` line is a shell command, where a backslash is a backslash.
        if c == '\\' && !self.is_shell() {
            self.abbr = Some(self.cur - 1);
        }
    }

    /// The pending `\\name` as a range of the text, backslash included.
    pub fn abbr(&self) -> Option<(usize, usize)> {
        self.abbr
            .filter(|s| *s < self.cur && self.cur <= self.text.len())
            .map(|s| (s, self.cur))
    }

    /// The pending name as typed and the symbol it would become, for a hint under the box.
    pub fn abbr_hint(&self) -> Option<(String, String)> {
        let (s, e) = self.abbr()?;
        let (a, b) = symbols::symbol(&self.text[s + 1..e].iter().collect::<String>())?;
        Some((
            self.text[s..e].iter().collect(),
            a.into_iter().chain(b).collect(),
        ))
    }

    /// Turn the pending `\\name` into its symbol. A name that matches nothing stays as typed.
    /// The replacement is one undo step, so Ctrl+_ gives the typed text back.
    pub fn finish_abbr(&mut self) {
        let Some((s, e)) = self.abbr() else {
            self.abbr = None;
            return;
        };
        self.abbr = None;
        let name: String = self.text[s + 1..e].iter().collect();
        let Some((before, after)) = symbols::symbol(&name) else {
            return;
        };
        self.save();
        self.typing = false;
        let n = before.len();
        self.text.splice(s..e, before.into_iter().chain(after));
        self.cur = s + n;
    }

    fn put(&mut self, c: char) {
        if !self.typing || c.is_whitespace() {
            self.save();
        }
        self.killing = false;
        self.yanked = None;
        self.typing = true;
        self.text.insert(self.cur, c);
        self.cur += 1;
    }

    /// A paste: one undo step.
    pub fn insert_str(&mut self, s: &str) {
        self.other();
        self.save();
        let cs: Vec<char> = s.chars().collect();
        let n = cs.len();
        self.text.splice(self.cur..self.cur, cs);
        self.cur += n;
    }

    pub fn at_token(&self) -> Option<(usize, usize, String)> {
        if self.is_shell() || self.cur == 0 {
            return None;
        }
        let i = self.text[..self.cur].iter().rposition(|c| *c == '@')?;
        if i > 0 && !self.text[i - 1].is_whitespace() {
            return None;
        }
        let query = &self.text[i + 1..self.cur];
        if query.iter().any(|c| c.is_whitespace() || *c == '"') {
            return None;
        }
        let end = self.text[self.cur..]
            .iter()
            .position(|c| c.is_whitespace())
            .map_or(self.text.len(), |n| n + self.cur);
        Some((i, end, query.iter().collect()))
    }

    pub fn complete_file(&mut self, name: &str) {
        let Some((start, end, _)) = self.at_token() else {
            return;
        };
        self.other();
        self.save();
        let suffix = if self.text.get(end) == Some(&' ') {
            ""
        } else {
            " "
        };
        let path = if name.contains(char::is_whitespace) {
            format!("@\"{name}\"{suffix}")
        } else {
            format!("@{name}{suffix}")
        };
        self.text.splice(start..end, path.chars());
        self.cur = start + path.chars().count() + usize::from(suffix.is_empty());
    }

    // Movement.

    fn line_start(&self) -> usize {
        self.text[..self.cur]
            .iter()
            .rposition(|c| *c == '\n')
            .map(|i| i + 1)
            .unwrap_or(0)
    }

    fn line_end(&self) -> usize {
        self.text[self.cur..]
            .iter()
            .position(|c| *c == '\n')
            .map(|i| self.cur + i)
            .unwrap_or(self.text.len())
    }

    fn word_left(&self) -> usize {
        let mut i = self.cur;
        while i > 0 && !is_word(self.text[i - 1]) {
            i -= 1;
        }
        while i > 0 && is_word(self.text[i - 1]) {
            i -= 1;
        }
        i
    }

    fn word_right(&self) -> usize {
        let mut i = self.cur;
        while i < self.text.len() && !is_word(self.text[i]) {
            i += 1;
        }
        while i < self.text.len() && is_word(self.text[i]) {
            i += 1;
        }
        i
    }

    pub fn left(&mut self) {
        self.other();
        self.cur = self.cur.saturating_sub(1);
    }

    pub fn right(&mut self) {
        self.other();
        self.cur = (self.cur + 1).min(self.text.len());
    }

    pub fn home(&mut self) {
        self.other();
        self.cur = self.line_start();
    }

    pub fn end(&mut self) {
        self.other();
        self.cur = self.line_end();
    }

    pub fn back_word(&mut self) {
        self.other();
        self.cur = self.word_left();
    }

    pub fn forward_word(&mut self) {
        self.other();
        self.cur = self.word_right();
    }

    // Deleting and killing.

    pub fn backspace(&mut self) {
        // Inside a pending \\name Backspace shortens the name. Deleting the backslash drops it.
        let abbr = self.abbr.take().filter(|s| self.cur > s + 1);
        self.other();
        self.abbr = abbr;
        if self.cur > 0 {
            self.save();
            self.cur -= 1;
            self.text.remove(self.cur);
        }
    }

    pub fn delete(&mut self) {
        self.other();
        if self.cur < self.text.len() {
            self.save();
            self.text.remove(self.cur);
        }
    }

    /// Remove `from..to` into the kill ring. Kills in a row make one entry.
    fn kill(&mut self, from: usize, to: usize, backward: bool) {
        let joining = self.killing;
        self.abbr = None;
        self.yanked = None;
        self.typing = false;
        self.killing = true;
        if from >= to {
            return;
        }
        self.save();
        let cut: Vec<char> = self.text.drain(from..to).collect();
        self.cur = from;
        match self.ring.last_mut() {
            Some(top) if joining => {
                if backward {
                    top.splice(0..0, cut);
                } else {
                    top.extend(cut);
                }
            }
            _ => {
                self.ring.push(cut);
                if self.ring.len() > RING {
                    self.ring.remove(0);
                }
            }
        }
    }

    /// Ctrl+K: to the end of the line, or the line break itself when already there.
    pub fn kill_line(&mut self) {
        let e = self.line_end();
        let e = if e == self.cur {
            (e + 1).min(self.text.len())
        } else {
            e
        };
        self.kill(self.cur, e, false);
    }

    /// Ctrl+U: back to the start of the line, or the line break before it.
    pub fn kill_line_back(&mut self) {
        let s = self.line_start();
        let s = if s == self.cur {
            s.saturating_sub(1)
        } else {
            s
        };
        self.kill(s, self.cur, true);
    }

    /// Ctrl+W: back over one run of non-blanks.
    pub fn kill_blank_word_back(&mut self) {
        let mut i = self.cur;
        while i > 0 && self.text[i - 1].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !self.text[i - 1].is_whitespace() {
            i -= 1;
        }
        self.kill(i, self.cur, true);
    }

    /// Alt+Backspace.
    pub fn kill_word_back(&mut self) {
        self.kill(self.word_left(), self.cur, true);
    }

    /// Alt+D.
    pub fn kill_word(&mut self) {
        self.kill(self.cur, self.word_right(), false);
    }

    /// Ctrl+Y: put the last kill back.
    pub fn yank(&mut self) {
        self.other();
        let Some(top) = self.ring.last().cloned() else {
            return;
        };
        self.save();
        let n = top.len();
        self.text.splice(self.cur..self.cur, top);
        self.yanked = Some((self.cur, self.ring.len() - 1));
        self.cur += n;
    }

    /// Alt+Y right after a yank: swap what was put back for the kill before it.
    pub fn yank_pop(&mut self) {
        let Some((at, i)) = self.yanked else { return };
        if self.ring.len() < 2 {
            return;
        }
        let j = if i == 0 { self.ring.len() - 1 } else { i - 1 };
        let next = self.ring[j].clone();
        self.save();
        let n = next.len();
        self.text.splice(at..self.cur, next);
        self.cur = at + n;
        self.yanked = Some((at, j));
    }

    /// Ctrl+T: swap the two characters around the cursor.
    pub fn transpose(&mut self) {
        self.other();
        let n = self.text.len();
        if n < 2 || self.cur == 0 {
            return;
        }
        self.save();
        let i = if self.cur == n { n - 1 } else { self.cur };
        self.text.swap(i - 1, i);
        self.cur = i + 1;
    }

    // Layout: the same wrapping for drawing and for moving a line up or down.

    /// Where every cursor position lands in a box `width` cells wide: `len + 1` cells of (x, y).
    pub fn cells(&self, width: usize) -> Vec<(usize, usize)> {
        let width = width.max(1);
        let (mut x, mut y) = (0usize, 0usize);
        let mut out = Vec::with_capacity(self.text.len() + 1);
        for c in &self.text {
            if *c == '\n' {
                out.push((x, y));
                x = 0;
                y += 1;
                continue;
            }
            let cw = c.width().unwrap_or(0);
            if x + cw > width {
                x = 0;
                y += 1;
            }
            out.push((x, y));
            x += cw;
        }
        out.push((x, y));
        out
    }

    /// Split the wrapped draft into normal and pending abbreviation runs.
    pub fn layout(&self, width: usize) -> (Runs, (usize, usize)) {
        let cells = self.cells(width);
        let mark = self.abbr().unwrap_or((0, 0));
        let mut lines: Runs = vec![Vec::new(); cells.last().unwrap().1 + 1];
        for (i, (c, (_, y))) in self.text.iter().zip(&cells).enumerate() {
            if *c == '\n' {
                continue;
            }
            let on = (mark.0..mark.1).contains(&i);
            match lines[*y].last_mut() {
                Some((run, flag)) if *flag == on => run.push(*c),
                _ => lines[*y].push((c.to_string(), on)),
            }
        }
        (lines, cells[self.cur])
    }

    /// Move one drawn line up (-1) or down (1). False when there is no such line.
    fn vertical(&mut self, dir: isize, width: usize) -> bool {
        let cells = self.cells(width);
        let (x, y) = cells[self.cur.min(self.text.len())];
        let Some(ty) = y.checked_add_signed(dir) else {
            return false;
        };
        // The rightmost position on the target line that is not past the column we are in.
        let best = cells.iter().rposition(|c| c.1 == ty && c.0 <= x);
        let any = cells.iter().position(|c| c.1 == ty);
        match best.or(any) {
            Some(i) => {
                self.cur = i;
                true
            }
            None => false,
        }
    }

    // History.

    pub fn remember(&mut self, line: &str) {
        if !line.is_empty() {
            self.pending_history.push(line.into());
        }
        if !line.is_empty() && self.hist.last().map(String::as_str) != Some(line) {
            self.hist.push(line.to_string());
        }
        self.hist_i = None;
    }

    /// Up or Ctrl+P: a line up inside the text, and the older entry from the top line.
    pub fn place(&mut self, width: usize, x: usize, y: usize) {
        self.other();
        self.cur = self
            .cells(width)
            .iter()
            .rposition(|&(cx, cy)| cy < y || (cy == y && cx <= x))
            .unwrap_or(0);
    }
    pub fn scroll_lines(&mut self, width: usize, delta: isize) {
        self.other();
        for _ in 0..delta.unsigned_abs() {
            if !self.vertical(delta.signum(), width) {
                break;
            }
        }
    }
    pub fn up(&mut self, width: usize) {
        self.other();
        if self.vertical(-1, width) {
            return;
        }
        let i = match self.hist_i {
            Some(0) => return,
            Some(i) => i - 1,
            None if self.hist.is_empty() => return,
            None => {
                self.draft = self.text.clone();
                self.hist.len() - 1
            }
        };
        self.hist_i = Some(i);
        self.text = self.hist[i].chars().collect();
        self.cur = self.text.len();
        self.recalled = true;
    }

    /// Down or Ctrl+N: a line down, the newer entry from the bottom line, and the draft after the newest.
    pub fn down(&mut self, width: usize) {
        self.other();
        if self.vertical(1, width) {
            return;
        }
        let Some(i) = self.hist_i else { return };
        if i + 1 < self.hist.len() {
            self.hist_i = Some(i + 1);
            self.text = self.hist[i + 1].chars().collect();
            self.recalled = true;
        } else {
            self.hist_i = None;
            self.text = std::mem::take(&mut self.draft);
            self.recalled = false;
        }
        self.cur = self.text.len();
    }

    // @arch node: Read earlier submissions
    // @arch io dot-endo: Reads histories/ or lean_history
    /// History is one JSON string per line, so an entry can hold line breaks.
    pub fn load_history(&mut self, path: &std::path::Path) {
        use std::io::BufRead;
        if let Ok(file) = std::fs::File::open(path) {
            self.hist = std::io::BufReader::new(file)
                .lines()
                .map_while(Result::ok)
                .filter_map(|l| serde_json::from_str::<String>(&l).ok())
                .map(|s| crate::auth::clean(&s))
                .collect();
            self.hist.dedup();
        }
    }
    // @arch node: Append new submissions
    // @arch io dot-endo: Appends to histories/ or lean_history
    pub fn save_history(&mut self, path: &std::path::Path) {
        use std::io::Write;
        if self.pending_history.is_empty() {
            return;
        }
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut options = std::fs::OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        if let Ok(mut file) = options.open(path) {
            let mut body = Vec::new();
            for line in &self.pending_history {
                if serde_json::to_writer(&mut body, line).is_err() {
                    return;
                }
                body.push(b'\n');
            }
            if file.write_all(&body).is_ok() {
                self.pending_history.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concurrent_histories_keep_every_submission() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        let mut a = Editor::default();
        let mut b = Editor::default();
        for i in 0..510 {
            a.remember(&i.to_string());
        }
        b.remember("hello");
        b.save_history(&path);
        a.save_history(&path);
        b.remember("hello");
        b.save_history(&path);
        b.save_history(&path);
        let mut c = Editor::default();
        c.load_history(&path);
        assert_eq!(c.hist.len(), 512);
        assert_eq!(c.hist[0], "hello");
        assert_eq!(c.hist[511], "hello");
    }
    fn ed(s: &str) -> Editor {
        let mut e = Editor::default();
        e.set(s);
        e
    }

    fn typed(s: &str) -> Editor {
        let mut e = Editor::default();
        for c in s.chars() {
            e.insert(c);
        }
        e
    }

    #[test]
    fn a_backslash_name_becomes_its_lean_symbol() {
        // A name that could still grow waits for a character that cannot be part of it.
        assert_eq!(typed("\\N").string(), "\\N");
        assert_eq!(typed("(n : \\N) ").string(), "(n : ℕ) ");
        assert_eq!(
            typed("\\forall x \\in \\R, x^2 \\ge 0").string(),
            "∀ x ∈ ℝ, x^2 ≥ 0"
        );
        // A name nothing extends is replaced on its last character.
        assert_eq!(typed("\\alpha").string(), "α");
        assert_eq!(typed("\\exists").string(), "∃");
        assert_eq!(typed("x\\^2 + a\\_1").string(), "x² + a₁");
        assert_eq!(typed("x\\^C + a\\_д").string(), "xꟲ + a𞁕");
        // A backslash ends one name and starts the next. Two of them are one backslash.
        assert_eq!(typed("\\a\\b ").string(), "αβ ");
        assert_eq!(typed("a \\\\ b").string(), "a \\ b");
        // A shell line keeps its backslashes.
        assert_eq!(
            typed("!printf 'a\\to b\\n' ").string(),
            "!printf 'a\\to b\\n' "
        );
        // What is no name stays as typed.
        assert_eq!(typed("C:\\ ").string(), "C:\\ ");
    }

    #[test]
    fn brackets_leave_the_cursor_inside() {
        let mut e = typed("\\<>");
        assert_eq!((e.string().as_str(), e.cur), ("⟨⟩", 1));
        e.insert('x');
        assert_eq!(e.string(), "⟨x⟩");
        let e = typed("\\norm");
        assert_eq!((e.string().as_str(), e.cur), ("‖‖", 1));
        // Tab converts a name that could still grow.
        let mut e = typed("\\[[]");
        assert_eq!(e.abbr_hint(), Some(("\\[[]".into(), "⟦⟧".into())));
        e.finish_abbr();
        assert_eq!((e.string().as_str(), e.cur), ("⟦⟧", 1));
    }

    #[test]
    fn a_pending_name_can_be_shortened_undone_and_left() {
        let mut e = typed("\\to");
        assert_eq!(e.abbr(), Some((0, 3)));
        assert_eq!(e.layout(80).0, vec![vec![("\\to".to_string(), true)]]);
        e.backspace();
        e.backspace();
        e.backspace();
        assert_eq!(e.abbr(), None);
        e.insert('N');
        assert_eq!(e.string(), "N");
        // Moving away converts, and undo gives the typed text back and leaves it alone.
        let mut e = typed("a \\to");
        e.home();
        assert_eq!(e.string(), "a →");
        e.undo();
        assert_eq!(e.string(), "a \\to");
        e.end();
        e.insert(' ');
        assert_eq!(e.string(), "a \\to ");
        // A paste is taken as it is.
        let mut e = Editor::default();
        e.insert_str("\\sum_{i=1}^n \\alpha_i");
        assert_eq!(e.string(), "\\sum_{i=1}^n \\alpha_i");
    }

    #[test]
    fn moves_by_word_and_line() {
        let mut e = ed("prove that foo_bar ≤ 2\nsecond line");
        e.home();
        assert_eq!(e.cur, 23);
        e.back_word();
        assert_eq!(e.cur, 21);
        e.back_word();
        assert_eq!(e.cur, 11);
        e.home();
        assert_eq!(e.cur, 0);
        e.forward_word();
        assert_eq!(e.cur, 5);
        e.end();
        assert_eq!(e.cur, 22);
    }

    #[test]
    fn kills_join_and_yank_back() {
        let mut e = ed("one two three four");
        e.kill_blank_word_back();
        e.kill_blank_word_back();
        assert_eq!(e.string(), "one two ");
        e.home();
        e.yank();
        assert_eq!(e.string(), "three fourone two ");
        // A kill after another command is its own ring entry, and Alt+Y reaches the older one.
        e.kill_line();
        assert_eq!(e.string(), "three four");
        e.yank();
        assert_eq!(e.string(), "three fourone two ");
        e.yank_pop();
        assert_eq!(e.string(), "three fourthree four");
    }

    #[test]
    fn ctrl_k_and_ctrl_u_stop_at_the_line() {
        let mut e = ed("ab\ncd");
        e.cur = 1;
        e.kill_line();
        assert_eq!(e.string(), "a\ncd");
        e.kill_line();
        assert_eq!(e.string(), "acd");
        e.end();
        e.kill_line_back();
        assert_eq!(e.string(), "");
        e.yank();
        assert_eq!(e.string(), "acd");
    }

    #[test]
    fn alt_d_and_alt_backspace_use_words() {
        let mut e = ed("lean_check(Paper.lean)");
        e.kill_word_back();
        assert_eq!(e.string(), "lean_check(Paper.");
        e.cur = 0;
        e.kill_word();
        assert_eq!(e.string(), "(Paper.");
    }

    #[test]
    fn undo_takes_back_a_run_of_typing() {
        let mut e = Editor::default();
        for c in "hello world".chars() {
            e.insert(c);
        }
        e.undo();
        assert_eq!(e.string(), "hello");
        e.undo();
        assert_eq!(e.string(), "");
        let mut e = ed("keep this");
        e.clear();
        e.undo();
        assert_eq!(e.string(), "keep this");
    }

    #[test]
    fn transposes() {
        let mut e = ed("teh");
        e.transpose();
        assert_eq!(e.string(), "the");
    }

    #[test]
    fn up_and_down_walk_lines_then_history() {
        let mut e = Editor::default();
        e.remember("/help");
        e.remember("first");
        e.remember("two\nlines");
        e.remember("two\nlines");
        assert_eq!(e.hist.len(), 3);
        e.set("draft");
        e.up(80);
        assert_eq!(e.string(), "two\nlines");
        // The first Up moves inside the two-line entry, the next one leaves it.
        e.up(80);
        assert_eq!(e.string(), "two\nlines");
        assert_eq!(e.cur, 3);
        e.up(80);
        assert_eq!(e.string(), "first");
        e.up(80);
        assert_eq!(e.string(), "/help");
        assert!(e.recalled());
        e.up(80);
        assert_eq!(e.string(), "/help");
        e.down(80);
        assert_eq!(e.string(), "first");
        e.down(80);
        e.down(80);
        assert_eq!(e.string(), "draft");
        e.down(80);
        assert_eq!(e.string(), "draft");
    }

    #[test]
    fn up_follows_wrapped_lines() {
        let mut e = ed("abcdefghij");
        // Four cells wide: "abcd", "efgh", "ij".
        assert_eq!(
            e.layout(4)
                .0
                .into_iter()
                .map(|l| l[0].0.clone())
                .collect::<Vec<_>>(),
            ["abcd", "efgh", "ij"]
        );
        e.up(4);
        assert_eq!(e.cur, 6);
        e.up(4);
        assert_eq!(e.cur, 2);
        e.down(4);
        assert_eq!(e.cur, 6);
    }

    #[test]
    fn history_survives_a_round_trip() {
        let p = std::env::temp_dir().join(format!("endo-hist-{}", std::process::id()));
        let mut e = Editor::default();
        e.remember("a\nb");
        e.remember("/models");
        e.save_history(&p);
        // Inputs can hold anything typed, so only their owner reads them.
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&p).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let mut f = Editor::default();
        f.load_history(&p);
        assert_eq!(f.hist, vec!["a\nb", "/models"]);
        let _ = std::fs::remove_file(&p);
    }
}
