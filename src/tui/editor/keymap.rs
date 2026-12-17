// @arch module ui: Emacs and Vim keys for every editor
//! Shared key handling for the chat, spec and REPL editors.
use super::{is_word, Editor};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Default)]
pub(super) struct Keys {
    vim: bool,
    pub(super) normal: bool,
    pub(super) pending: Option<char>,
    register: Option<(String, bool)>,
}

impl Keys {
    // @arch node: Pick a keymap from ENDO_KEYMAP or ~/.endo/keymap
    // @arch io dot-endo: Reads keymap
    fn configured() -> Self {
        let value = std::env::var("ENDO_KEYMAP")
            .ok()
            .or_else(|| std::fs::read_to_string(std::env::home_dir()?.join(".endo/keymap")).ok());
        Self {
            vim: value.is_some_and(|v| v.trim().eq_ignore_ascii_case("vim")),
            ..Self::default()
        }
    }
}

fn class(c: char) -> u8 {
    if c.is_whitespace() {
        0
    } else if is_word(c) {
        1
    } else {
        2
    }
}

impl Editor {
    pub fn configured() -> Self {
        Self {
            keys: Keys::configured(),
            ..Self::default()
        }
    }

    pub fn reset_buffer(&mut self) {
        self.keys.pending = None;
        let keys = std::mem::take(&mut self.keys);
        *self = Self {
            keys,
            ..Self::default()
        };
    }

    pub fn mode(&self) -> Option<&'static str> {
        self.keys
            .vim
            .then_some(if self.keys.normal { "NORMAL" } else { "INSERT" })
    }

    fn next_start(&self) -> usize {
        let mut i = self.cur;
        if let Some(&c) = self.text.get(i) {
            while i < self.text.len() && class(self.text[i]) == class(c) {
                i += 1;
            }
        }
        while i < self.text.len() && self.text[i].is_whitespace() {
            i += 1;
        }
        i
    }

    fn first_nonblank(&mut self) {
        self.home();
        while matches!(self.text.get(self.cur), Some(' ' | '\t')) {
            self.cur += 1;
        }
    }

    fn normal_cursor(&mut self) {
        self.cur = self
            .cur
            .min(self.line_end().saturating_sub(1).max(self.line_start()));
    }

    fn operator(&mut self, op: char, motion: char) {
        let linewise = op == motion;
        let (mut start, mut end) = match motion {
            _ if linewise => (self.line_start(), self.line_end()),
            'w' => (
                self.cur,
                if op == 'c' && self.text.get(self.cur).is_some_and(|c| is_word(*c)) {
                    self.word_right()
                } else {
                    self.next_start()
                },
            ),
            '$' => (self.cur, self.line_end()),
            _ => return,
        };
        if start < end || linewise {
            self.keys.register = Some((self.text[start..end].iter().collect(), linewise));
        }
        if op == 'y' {
            return;
        }
        if linewise && op == 'd' {
            if end < self.text.len() {
                end += 1;
            } else {
                start = start.saturating_sub(1);
            }
        }
        self.save();
        self.text.drain(start..end);
        self.cur = start;
        if op == 'c' {
            self.keys.normal = false;
        } else if linewise {
            self.home();
        }
    }

    fn put_register(&mut self, after: bool) {
        let Some((s, linewise)) = self.keys.register.clone() else {
            return;
        };
        if linewise {
            if after {
                self.end();
                self.insert_str(&format!("\n{s}"));
            } else {
                self.home();
                let start = self.cur;
                self.insert_str(&format!("{s}\n"));
                self.cur = start;
            }
            self.home();
        } else {
            if after && self.cur < self.line_end() {
                self.cur += 1;
            }
            self.insert_str(&s);
            self.cur = self.cur.saturating_sub(1);
        }
    }

    /// Move or cut by word, in every editor and in both keymaps.
    fn word_key(&mut self, k: &KeyEvent) -> bool {
        use KeyCode::*;
        let alt = k.modifiers.contains(KeyModifiers::ALT);
        if !alt && !k.modifiers.contains(KeyModifiers::CONTROL) {
            return false;
        }
        match k.code {
            Left => self.back_word(),
            Right => self.forward_word(),
            Backspace => self.kill_word_back(),
            Char('b') if alt => self.back_word(),
            Char('f') if alt => self.forward_word(),
            Char('d') | Delete if alt => self.kill_word(),
            Char('y') if alt => self.yank_pop(),
            _ => return false,
        }
        true
    }

    // @arch node: The Ctrl keys of a shell prompt, shared by the chat, the REPL and the Agent input
    /// False if the key is not one of them, so that the host can use it.
    pub fn readline(&mut self, k: &KeyEvent) -> bool {
        if !k.modifiers.contains(KeyModifiers::CONTROL) {
            return false;
        }
        let KeyCode::Char(c) = k.code else {
            return false;
        };
        match c {
            'a' => self.home(),
            'e' => self.end(),
            'b' => self.left(),
            'f' => self.right(),
            'h' => self.backspace(),
            'u' => self.kill_line_back(),
            'k' => self.kill_line(),
            'w' => self.kill_blank_word_back(),
            'y' => self.yank(),
            't' => self.transpose(),
            '_' | '7' | '/' => self.undo(),
            _ => return false,
        }
        true
    }

    // @arch node: Handle a key here, or pass it on
    // @arch states vim: Vim modes
    /// Consume buffer-local commands. Return keys that need the host's
    /// layout, history or application shortcuts.
    pub fn map_key(&mut self, k: KeyEvent) -> Option<KeyEvent> {
        use KeyCode::*;
        let key = |code| Some(KeyEvent::new(code, KeyModifiers::NONE));
        if self.word_key(&k) {
            self.keys.pending = None;
            return None;
        }
        if !self.keys.vim {
            return Some(k);
        }
        if k.code == Esc {
            // @arch state vim: Pending -> Normal: Esc, or a finished d or y
            if self.keys.pending.take().is_some() {
                return None;
            }
            if !self.keys.normal {
                self.other();
                if self.cur > self.line_start() {
                    self.cur -= 1;
                }
                // @arch state vim: [*] -> Insert: open
                // @arch state vim: Insert -> Normal: Esc
                self.keys.normal = true;
                return None;
            }
            return Some(k);
        }
        if !self.keys.normal {
            return Some(k);
        }
        let pending = self.keys.pending.take();
        if k.modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return Some(k);
        }
        let Char(c) = k.code else {
            return Some(k);
        };
        self.other();
        self.normal_cursor();
        if let Some(op) = pending {
            match (op, c) {
                ('g', 'g') => {
                    self.cur = 0;
                    self.first_nonblank();
                }
                // @arch state vim: Pending -> Insert: cc, cw or c$
                ('d' | 'c' | 'y', _) => self.operator(op, c),
                _ => {}
            }
        } else {
            match c {
                // @arch state vim: Normal -> Insert: i a o I A O C
                // @arch state vim: Normal -> Pending: d c y g
                'i' => self.keys.normal = false,
                'a' => {
                    self.cur = (self.cur + 1).min(self.line_end());
                    self.keys.normal = false;
                }
                'I' => {
                    self.first_nonblank();
                    self.keys.normal = false;
                }
                'A' => {
                    self.end();
                    self.keys.normal = false;
                }
                'o' | 'O' => {
                    if c == 'o' {
                        self.end();
                    } else {
                        self.home();
                    }
                    self.insert_str("\n");
                    if c == 'O' {
                        self.cur -= 1;
                    }
                    self.keys.normal = false;
                }
                'h' => self.cur = self.cur.saturating_sub(1).max(self.line_start()),
                'l' => self.cur = (self.cur + 1).min(self.line_end()),
                'j' => return key(Down),
                'k' => return key(Up),
                'w' => self.cur = self.next_start(),
                'b' => {
                    while self.cur > 0 && self.text[self.cur - 1].is_whitespace() {
                        self.cur -= 1;
                    }
                    if self.cur > 0 {
                        let kind = class(self.text[self.cur - 1]);
                        while self.cur > 0 && class(self.text[self.cur - 1]) == kind {
                            self.cur -= 1;
                        }
                    }
                }
                'e' => {
                    self.cur = (self.cur + 1).min(self.text.len());
                    while self.cur < self.text.len() && self.text[self.cur].is_whitespace() {
                        self.cur += 1;
                    }
                    while self.cur + 1 < self.text.len()
                        && class(self.text[self.cur]) == class(self.text[self.cur + 1])
                    {
                        self.cur += 1;
                    }
                }
                '0' => self.home(),
                '^' => self.first_nonblank(),
                '$' => self.end(),
                'G' => {
                    self.cur = self.text.len();
                    self.first_nonblank();
                }
                'd' | 'y' | 'c' | 'g' => self.keys.pending = Some(c),
                'D' | 'C' => self.operator(c.to_ascii_lowercase(), '$'),
                'x' if self.cur < self.line_end() => {
                    self.keys.register = Some((self.text[self.cur].to_string(), false));
                    self.delete();
                }
                'p' | 'P' => self.put_register(c == 'p'),
                'u' => return Some(KeyEvent::new(Char('_'), KeyModifiers::CONTROL)),
                _ => {}
            }
        }
        if self.keys.normal {
            self.normal_cursor();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;
    fn press(e: &mut Editor, k: KeyCode) {
        assert!(e.map_key(KeyEvent::new(k, KeyModifiers::NONE)).is_none());
    }
    #[test]
    fn alt_words_skip_punctuation_and_unicode_separators() {
        for vim in [false, true] {
            let mut e = Editor::default();
            e.keys.vim = vim;
            e.set("λ_x,  two\n界");
            for (key, pos) in [
                ('b', 10),
                ('b', 6),
                ('b', 0),
                ('b', 0),
                ('f', 3),
                ('f', 9),
                ('f', 11),
                ('f', 11),
            ] {
                assert!(e
                    .map_key(KeyEvent::new(Char(key), KeyModifiers::ALT))
                    .is_none());
                assert_eq!(e.cur, pos);
            }
            assert_eq!(e.string(), "λ_x,  two\n界");
        }
    }
    #[test]
    fn cuts_join_and_paste_back_in_both_keymaps() {
        let press = |e: &mut Editor, c: KeyCode, m: KeyModifiers| {
            let k = KeyEvent::new(c, m);
            e.map_key(k).is_none() || e.readline(&k)
        };
        let (ctrl, alt) = (KeyModifiers::CONTROL, KeyModifiers::ALT);
        for vim in [false, true] {
            let mut e = Editor::default();
            e.keys.vim = vim;
            e.set("sort the λ list");
            assert!(press(&mut e, Backspace, alt) && press(&mut e, Backspace, alt));
            assert_eq!(e.string(), "sort the ");
            assert!(press(&mut e, Char('y'), ctrl));
            assert_eq!(e.string(), "sort the λ list");
            assert!(press(&mut e, Char('a'), ctrl) && press(&mut e, Char('d'), alt));
            assert_eq!((e.string().as_str(), e.cur), (" the λ list", 0));
            assert!(press(&mut e, Char('f'), alt) && press(&mut e, Char('k'), ctrl));
            assert_eq!(e.string(), " the");
            assert!(press(&mut e, Char('y'), ctrl) && press(&mut e, Char('y'), alt));
            assert_eq!(e.string(), " thesort");
            assert!(!press(&mut e, Char('s'), ctrl));
        }
    }
    #[test]
    fn modal_words_operators_and_lines() {
        let mut e = Editor::default();
        e.keys.vim = true;
        e.set("one two\nthree");
        press(&mut e, Esc);
        assert_eq!(e.mode(), Some("NORMAL"));
        for (c, pos) in [
            ('g', 12),
            ('g', 0),
            ('w', 4),
            ('e', 6),
            ('b', 4),
            ('$', 6),
            ('0', 0),
        ] {
            press(&mut e, Char(c));
            assert_eq!(e.cur, pos);
        }
        for c in "ddP".chars() {
            press(&mut e, Char(c));
        }
        assert_eq!(e.string(), "one two\nthree");
        for c in "wcw".chars() {
            press(&mut e, Char(c));
        }
        assert_eq!(e.mode(), Some("INSERT"));
        assert_eq!(e.string(), "one \nthree");
        e.insert_str("四");
        press(&mut e, Esc);
        press(&mut e, Char('x'));
        press(&mut e, Char('P'));
        assert_eq!(e.string(), "one四 \nthree");
        press(&mut e, Char('d'));
        press(&mut e, Esc);
        press(&mut e, Char('w'));
        assert_eq!(e.string(), "one四 \nthree");
        e.take();
        assert_eq!(e.mode(), Some("INSERT"));
        e.set("  example");
        press(&mut e, Esc);
        press(&mut e, Char('I'));
        assert_eq!(e.cur, 2);
        assert_eq!(e.mode(), Some("INSERT"));
    }
}
