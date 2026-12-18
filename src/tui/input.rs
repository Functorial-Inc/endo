// @arch module ui: Keys, commands and completion in the chat
use super::{Action, Chat, Item};
use crate::{auth::clean, backend, changelog, mention, update};
use ratatui::crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};

const COMMANDS: &[(&str, &str)] = &[
    ("/help", "Show commands and keys"),
    ("/agents", "Switch between endo, claude, codex and your own"),
    ("/models", "List prices or use /models NAME to switch"),
    ("/effort", "Choose low, medium, high, xhigh, max or default"),
    ("/clear", "Clear the conversation and keep session spend"),
    ("/restart", "Reload Endo and resume this conversation"),
    ("/update", "Install the latest release of Endo"),
    ("/changelog", "Show what the recent releases changed"),
    ("/quit", "Exit Endo"),
    ("/spec", "Open the linked specification editor"),
    ("/lean repl", "Open a Lean session"),
];

const LEVELS: &[&str] = &["default", "low", "medium", "high", "xhigh", "max"];

const KEYS: &str = r#"Enter sends · Alt/Shift+Enter or Ctrl+J inserts a newline · Esc stops
Ctrl+G shows the latest rating question · 0–3 rates · Esc skips
Tab completes · Ctrl+V pastes · ! runs shell and shares output next turn
↑ ↓ or Ctrl+P/N moves by line, then history · PgUp/PgDn scrolls
Ctrl+A/E moves to line start/end · Ctrl+B/F by character · Alt+B/F by word
Alt+Backspace/D cuts a word back/forward · Ctrl+W cuts to whitespace
Ctrl+U/K cut · Ctrl+Y yank · Ctrl+_ undo · Ctrl+L clear · Ctrl+D delete/quit"#;

// @arch node: The agents whose name starts with what was typed, for the menu in both editors
pub(crate) fn agent_rows(typed: &str) -> Vec<(String, String)> {
    backend::agents()
        .0
        .into_iter()
        .filter(|a| a.id.starts_with(typed.trim_start()))
        .map(|a| {
            let missing = if a.installed { "" } else { " · not installed" };
            (a.id.to_owned(), format!("{}{missing}", a.about))
        })
        .collect()
}

pub(super) enum MenuType {
    Commands,
    Files,
    Effort,
    Agents,
}
pub(super) struct Choices {
    pub kind: MenuType,
    pub rows: Vec<(String, String)>,
}

impl Chat {
    pub(super) fn choices(&self) -> Choices {
        let ed = &self.editor;
        let (kind, rows) = if ed.text.first() == Some(&'/') {
            let s = ed.string();
            if let Some(rest) = s.strip_prefix("/agents ") {
                (MenuType::Agents, agent_rows(rest))
            } else if let Some(rest) = s.strip_prefix("/effort ") {
                (
                    MenuType::Effort,
                    LEVELS
                        .iter()
                        .filter(|p| p.starts_with(rest))
                        .map(|p| (p.to_string(), String::new()))
                        .collect(),
                )
            } else {
                (
                    MenuType::Commands,
                    COMMANDS
                        .iter()
                        .filter(|(name, _)| name.starts_with(&s))
                        .map(|(c, d)| (c.to_string(), d.to_string()))
                        .collect(),
                )
            }
        } else if let Some((_, _, query)) = ed.at_token() {
            (
                MenuType::Files,
                mention::rank(&self.files, &query, 8)
                    .into_iter()
                    .map(|p| (p, String::new()))
                    .collect(),
            )
        } else {
            (MenuType::Commands, Vec::new())
        };
        Choices { kind, rows }
    }

    // @arch node: Sort a submission into a command, a shell command or a prompt
    fn submit(&mut self, prompt: String) -> Option<Action> {
        let line = prompt.trim();
        if line.is_empty() {
            return None;
        }
        self.scroll = 0;
        self.selected = 0;
        let (command, arg) = line
            .split_once(char::is_whitespace)
            .map_or((line, ""), |(cmd, a)| (cmd, a.trim()));
        self.editor.remember(line);
        if let Some(path) = &self.history_path {
            self.editor.save_history(path);
        }
        if let Some(staging) = update::request(line) {
            return Some(Action::Update(staging));
        }
        if let Some(cmd) = line.strip_prefix('!') {
            if !cmd.trim().is_empty() {
                let cmd = cmd.trim().to_owned();
                return Some(Action::Shell(cmd));
            }
        } else if line.starts_with('/') {
            match (command, arg) {
                ("/spec", "") => return Some(Action::Open(&[])),
                ("/lean", "repl") => return Some(Action::Open(&["lean", "repl"])),
                ("/quit", "") => return Some(Action::Quit),
                // @arch step restart 10: user -> tui: /restart
                ("/restart", "") => return Some(Action::Restart),
                ("/clear", "") => return Some(Action::Clear),
                ("/update", _) => self.items.push(Item::Error(update::USAGE.into())),
                ("/changelog", arg) => match changelog::show(arg) {
                    Ok(text) => {
                        // Long replies start folded. This one was asked for.
                        self.open_tools.insert(self.items.len());
                        self.items.push(Item::Answer(text));
                    }
                    Err(e) => self.items.push(Item::Error(e.to_string())),
                },
                ("/help", "") => {
                    // No title: the whole list just fits 24 rows.
                    let mut help = String::new();
                    for (name, desc) in COMMANDS {
                        help.push_str(&format!("  {name:<10} {desc}\n"));
                    }
                    help.push_str(KEYS);
                    help.push_str(&format!(
                        "\nSession · {} input · {} cached · {} output · ~${:.6}",
                        self.meter.total.input,
                        self.meter.total.read,
                        self.meter.total.output,
                        self.meter.total.cost
                    ));
                    self.items.push(Item::Notice(help));
                }
                ("/agents", "") => self.items.push(Item::Notice(backend::listing())),
                // The next turn reads the choice, and finds the new agent's default model.
                ("/agents", name) => match backend::switch(name) {
                    Ok(note) => self.say(note),
                    Err(e) => self.items.push(Item::Error(clean(&format!("{e:#}")))),
                },
                ("/models", id) => {
                    return Some(Action::Models((!id.is_empty()).then(|| id.to_owned())))
                }
                ("/effort", "") => self.editor.set("/effort "),
                ("/effort", e) if LEVELS.contains(&e) => {
                    self.effort = (e != "default").then(|| e.to_owned());
                    self.items
                        .push(Item::Notice(format!("Reasoning effort · {e}")));
                }
                ("/effort", _) => self.items.push(Item::Error(format!(
                    "Choose an effort with /effort {}",
                    LEVELS.join("|")
                ))),
                _ => self
                    .items
                    .push(Item::Error(format!("Unknown command {line}. Use /help."))),
            }
        } else {
            self.feedback.clear();
            self.items.push(Item::User(prompt.clone()));
            // @arch step turn 10: user -> tui: a prompt
            return Some(Action::Send(prompt));
        }
        None
    }

    fn paste(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        self.editor.insert_str(&clean(&text).replace('\t', "    "));
        self.selected = 0;
        if self.editor.at_token().is_some() {
            self.files = mention::list(&self.root);
        }
    }

    // @arch node: Turn one terminal event into an edit or an action
    pub(super) fn input(&mut self, event: Event, busy: bool) -> Option<Action> {
        if self
            .setup
            .as_ref()
            .is_some_and(super::setup::Modal::visible)
        {
            if let Some(notice) = super::setup::Modal::input(&mut self.setup, &event) {
                self.say(notice);
            }
            return None;
        }
        if let Event::Mouse(m) = event {
            return self.pointer_input(m, busy);
        }
        let armed = std::mem::take(&mut self.quit_armed);
        let key = match event {
            Event::Key(k) if k.kind != KeyEventKind::Release => k,
            Event::Paste(s) => {
                self.feedback.dismiss();
                self.paste(&s);
                return None;
            }
            _ => return None,
        };
        use KeyCode::*;
        if key.code == Esc {
            self.feedback.dismiss();
        }
        let key = self.editor.map_key(key)?;
        if key.code == Esc && !busy && self.editor.mode() == Some("NORMAL") {
            return None;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let code = match key.code {
            Char('p') if ctrl => Up,
            Char('n') if ctrl => Down,
            c => c,
        };
        // Only a fresh keypress at the visible question can submit a rating.
        // Ordinary typing dismisses it and continues into the editor below.
        if !busy && self.editor.is_empty() && key.kind == KeyEventKind::Press {
            if code == Char('g') && key.modifiers == KeyModifiers::CONTROL {
                self.feedback.open();
                if self.feedback.notice().is_some() {
                    self.scroll = 0;
                }
                return None;
            }
            if self.scroll == 0 && key.modifiers.is_empty() && self.feedback.notice().is_some() {
                match code {
                    Char(c @ '0'..='3') => {
                        return match self.feedback.rate(c as u8 - b'0') {
                            Ok(body) => Some(Action::Feedback(body)),
                            Err(e) => {
                                self.items.push(Item::Error(e.to_string()));
                                None
                            }
                        };
                    }
                    Tab => {
                        if let Err(e) = self.feedback.preview() {
                            self.items.push(Item::Error(e.to_string()));
                        }
                        return None;
                    }
                    Char('y') if self.feedback.allow_sharing() => return None,
                    _ => (),
                }
            }
        }
        if !(matches!(code, PageUp | PageDown | Home | End) || shift && matches!(code, Up | Down)) {
            self.feedback.dismiss();
        }
        if ctrl && code == Char('o') {
            if let Some(i) = self.last_group {
                self.toggle_group(i);
            }
            return None;
        }
        if self.editor.abbr().is_some() && matches!(code, Tab | Enter) {
            self.editor.finish_abbr();
            if code == Tab {
                return None;
            }
        }
        if matches!(code, Up | Down | Tab | Enter) && !shift && !alt {
            let choices = self.choices();
            if !choices.rows.is_empty() {
                let last = choices.rows.len() - 1;
                self.selected = self.selected.min(last);
                if matches!(code, Up | Down) && !self.editor.recalled() {
                    self.selected = if code == Up {
                        self.selected.saturating_sub(1)
                    } else {
                        (self.selected + 1).min(last)
                    };
                    return None;
                }
                if code == Tab || code == Enter {
                    let (pick, _) = &choices.rows[self.selected];
                    self.selected = 0;
                    match choices.kind {
                        MenuType::Files => {
                            self.editor.complete_file(pick);
                            return None;
                        }
                        MenuType::Commands
                            if code == Tab || matches!(pick.as_str(), "/effort" | "/agents") =>
                        {
                            self.editor.set(&format!("{pick} "));
                            return None;
                        }
                        MenuType::Commands => self.editor.set(pick),
                        MenuType::Effort => self.editor.set(&format!("/effort {pick}")),
                        MenuType::Agents => self.editor.set(&format!("/agents {pick}")),
                    }
                    if code == Tab {
                        return None;
                    }
                }
            }
        }

        let ed = &mut self.editor;
        let w = self.width;
        if !matches!(code, Up | Down) {
            self.selected = 0;
        }
        match code {
            Char('c') if ctrl && busy => return Some(Action::Cancel),
            Char('c') if ctrl && !ed.is_empty() => ed.clear(),
            Char('c') if ctrl && armed => return Some(Action::Quit),
            Char('c') if ctrl => self.quit_armed = true,
            Char('d') if ctrl && ed.is_empty() => return Some(Action::Quit),
            Char('d') if ctrl => ed.delete(),
            Char('l') if ctrl && !busy => return Some(Action::Clear),
            _ if ed.readline(&key) => (),
            Esc if busy => return Some(Action::Cancel),
            Esc => ed.clear(),
            Enter if alt || shift => ed.insert('\n'),
            Char('j') if ctrl => ed.insert('\n'),
            Enter if ed.cur > 0 && ed.text[ed.cur - 1] == '\\' => {
                ed.backspace();
                ed.insert('\n');
            }
            Enter
                if !busy
                    || ed.string().trim() == "/quit"
                    || (ed.is_shell() && !self.running_shell) =>
            {
                let prompt = ed.take();
                return self.submit(prompt);
            }
            PageUp => self.scroll = self.scroll.saturating_add(self.page),
            PageDown => self.scroll = self.scroll.saturating_sub(self.page),
            Up if shift => self.scroll = self.scroll.saturating_add(1),
            Down if shift => self.scroll = self.scroll.saturating_sub(1),
            Home if ed.is_empty() => self.scroll = usize::MAX,
            End if ed.is_empty() => self.scroll = 0,
            Up => ed.up(w),
            Down => ed.down(w),
            Left => ed.left(),
            Right => ed.right(),
            Home => ed.home(),
            End => ed.end(),
            Char('v') if ctrl => match clipboard() {
                Some(s) => self.paste(&s),
                None => self
                    .items
                    .push(Item::Notice("No clipboard text available.".into())),
            },
            Backspace => ed.backspace(),
            Delete => ed.delete(),
            Char(c) if !ctrl && !alt && !c.is_control() => {
                ed.insert(c);
                if c == '@' && ed.at_token().is_some() {
                    self.files = mention::list(&self.root);
                }
            }
            _ => (),
        }
        None
    }
}

// @arch node: Paste from the system clipboard
// @arch external desktop: Desktop · Appearance and clipboard, read through system commands
// @arch io desktop: pbpaste, wl-paste or xclip
fn clipboard() -> Option<String> {
    use std::process::Command;
    let tries: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbpaste", &[])]
    } else {
        &[
            ("wl-paste", &["--no-newline"]),
            ("xclip", &["-selection", "clipboard", "-o"]),
        ]
    };
    tries.iter().find_map(|(cmd, args)| {
        let o = Command::new(cmd).args(*args).output().ok()?;
        if o.status.success() {
            String::from_utf8(o.stdout).ok()
        } else {
            None
        }
    })
}
