// @arch module ui: The Agent input of the spec editor: slash commands, their menu and cut and paste
use super::*;

/// What the session has to do after a key in the Agent input.
pub(super) enum Typed {
    /// The key was used.
    Done,
    /// The key belongs to the editor.
    Pass,
    /// A command that is the same as this key.
    Press(KeyEvent),
    /// A command whose result belongs in the history.
    Record(&'static str),
    /// Update Endo, from staging or not.
    Update(bool),
}

impl Desk {
    /// The commands that complete what is typed, or nothing if it is not one.
    pub(super) fn commands(&self) -> Vec<(String, String)> {
        if self.focus != 2 || self.bottom > 1 || self.editors[2].text.first() != Some(&'/') {
            return vec![];
        }
        commands::menu(&self.editors[2].string())
    }

    pub(super) fn draw_commands(&mut self, f: &mut Frame, area: Rect) {
        let rows = self.commands();
        self.command = self.command.min(rows.len().saturating_sub(1));
        let Some((inner, first)) =
            screen::menu(f, area, " commands · Tab completes ", &rows, self.command)
        else {
            return;
        };
        // Before the transcript under it, because the first hit wins.
        let hits = (0..inner.height).map(|y| {
            let row = Rect::new(inner.x, inner.y + y, inner.width, 1);
            (row, Hit::Command(first + usize::from(y)))
        });
        self.hits.splice(0..0, hits.collect::<Vec<_>>());
    }

    pub(super) fn complete(&mut self, index: usize) {
        let Some((pick, _)) = self.commands().into_iter().nth(index) else {
            return;
        };
        let agents = self.editors[2].string().starts_with("/agents ");
        let line = match pick.as_str() {
            _ if agents => format!("/agents {pick}"),
            "/agents" | "/fix" | "/suggest" | "/explain" => format!("{pick} "),
            _ => pick,
        };
        self.editors[2].set(&line);
        self.command = 0;
        if line == "/agents " {
            if let Some(e) = crate::backend::agents().1 {
                self.notice = clean(&format!("× {e}"));
            }
        }
    }

    // @arch node: Use a key in the Agent input before the editor's own shortcuts see it
    pub(super) fn compose(&mut self, k: KeyEvent, keyboard: bool) -> Typed {
        if self.focus != 2 || self.bottom > 1 {
            return Typed::Pass;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let alt = k.modifiers.contains(KeyModifiers::ALT);
        let rows = self.commands();
        if !rows.is_empty() && !ctrl && !alt {
            match k.code {
                KeyCode::Up => {
                    self.command = (self.command + rows.len() - 1) % rows.len();
                    return Typed::Done;
                }
                KeyCode::Down => {
                    self.command = (self.command + 1) % rows.len();
                    return Typed::Done;
                }
                KeyCode::Tab => {
                    self.complete(self.command);
                    return Typed::Done;
                }
                KeyCode::Esc => {
                    self.editors[2].take();
                    return Typed::Done;
                }
                KeyCode::Enter if !k.modifiers.contains(KeyModifiers::SHIFT) => {
                    self.complete(self.command);
                    if self.editors[2].string() == "/agents " {
                        return Typed::Done;
                    }
                }
                _ => self.command = 0,
            }
        }
        if k.code == KeyCode::Enter && k.modifiers.is_empty() {
            return self.run_command();
        }
        let e = &mut self.editors[2];
        let cuts = ctrl && matches!(k.code, KeyCode::Char('u' | 'k' | 'w') | KeyCode::Backspace)
            || alt
                && matches!(
                    k.code,
                    KeyCode::Char('d') | KeyCode::Delete | KeyCode::Backspace
                );
        if keyboard && cuts && !e.is_empty() {
            let before = e.text.len();
            if !e.readline(&k) {
                e.map_key(k);
            }
            if e.text.len() < before {
                self.cut = true;
            }
            return Typed::Done;
        }
        // After an undo, Ctrl+Y is redo again.
        if keyboard && ctrl && k.code == KeyCode::Char('y') && self.cut {
            e.yank();
            return Typed::Done;
        }
        Typed::Pass
    }

    // @arch node: Run a command the editor can do alone. Questions for the agent pass through
    fn run_command(&mut self) -> Typed {
        let line = self.editors[2].string().trim().to_owned();
        if let Some(staging) = crate::update::request(&line) {
            return Typed::Update(staging);
        }
        let (name, rest) = line
            .split_once(char::is_whitespace)
            .map_or((line.as_str(), ""), |(c, r)| (c, r.trim()));
        let is_command = name
            .strip_prefix('/')
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase()));
        if !is_command || commands::expand(name) != name {
            return Typed::Pass;
        }
        if !commands::COMMANDS.iter().any(|(c, _)| *c == name) {
            self.notice = format!("× There is no {name} · / lists the commands");
            return Typed::Done;
        }
        self.editors[2].take();
        self.notice.clear();
        let ctrl = |c| Typed::Press(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
        match name {
            "/refine" => ctrl('r'),
            "/check" => ctrl('d'),
            "/undo" => ctrl('z'),
            "/redo" => ctrl('y'),
            "/history" => ctrl('h'),
            "/workflow" => ctrl('v'),
            "/open" => ctrl('o'),
            "/save" => ctrl('s'),
            "/quit" => ctrl('q'),
            "/chats" => Typed::Press(KeyEvent::new(KeyCode::F(10), KeyModifiers::NONE)),
            "/agents" => {
                // @arch step spec-chat 5: opt /agents NAME
                // @arch step spec-chat 6: user -> spec::view: the next message goes to another agent
                // @arch step spec-chat 7: end
                match crate::backend::switch(rest) {
                    Ok(note) => self.notice = note,
                    Err(e) => self.notice = clean(&format!("× {e:#}")),
                }
                Typed::Done
            }
            "/dismiss" => {
                self.notice = "Dismissed the offered wordings".into();
                self.picked = None;
                let wordings = self.progress.drop_wordings(|_| true);
                self.dirty |= wordings;
                if self.proposals.is_empty() && !wordings {
                    return Typed::Done;
                }
                self.proposals.clear();
                Typed::Record("Dismiss proposals")
            }
            "/clear" => {
                // The agent still has to know why the file fails.
                let failure = (self.checked == Some(false))
                    .then(|| Snapshot::last_failure(&self.logs).map(|f| format!("× {f}")))
                    .flatten();
                self.logs = failure.into_iter().collect();
                self.expanded.clear();
                self.scroll = 0;
                self.notice = "New conversation · ^Z brings the old one back".into();
                Typed::Record("New conversation")
            }
            "/update" => {
                self.notice = format!("× {}", crate::update::USAGE);
                Typed::Done
            }
            "/changelog" => {
                match crate::changelog::show(rest) {
                    Ok(text) => self.show_card(text),
                    Err(e) => self.notice = format!("× {e}"),
                }
                Typed::Done
            }
            _ => {
                let rows: Vec<_> = commands::COMMANDS
                    .iter()
                    .map(|(c, about)| format!("{c:<11}{about}"))
                    .collect();
                self.show_card(format!(
                    "Help\n```\n{}\n\n{}\n```",
                    rows.join("\n"),
                    commands::KEYS
                ));
                Typed::Done
            }
        }
    }

    fn show_card(&mut self, text: String) {
        self.card = Some(text);
        self.scroll = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    fn ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }
    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn the_menu_completes_and_runs_commands() -> Result<()> {
        let mut d = Desk {
            focus: 2,
            ..Default::default()
        };
        d.editors[2].set("/");
        let mut t = Terminal::new(TestBackend::new(110, 32))?;
        t.draw(|f| d.draw(f, &[], false))?;
        let screen: String = t
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(screen.contains("/fix") && screen.contains("repair the Lean failures"));
        let second = d
            .hits
            .iter()
            .find(|h| matches!(h.1, Hit::Command(1)))
            .unwrap()
            .0;
        d.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: second.x,
            row: second.y,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(d.editors[2].string(), "/suggest ");
        d.editors[2].set("/ag");
        assert!(matches!(d.compose(key(KeyCode::Enter), true), Typed::Done));
        assert_eq!(d.editors[2].string(), "/agents ");
        assert_eq!(d.commands()[0].0, "endo");
        d.editors[2].set("/agents nobody");
        d.compose(key(KeyCode::Enter), true);
        assert!(
            d.notice.contains("There is no agent nobody"),
            "{}",
            d.notice
        );
        d.editors[2].set("/und");
        assert!(matches!(d.compose(key(KeyCode::Enter), true), Typed::Press(k) if k == ctrl('z')));
        assert!(d.editors[2].is_empty());
        d.editors[2].set("/nope");
        d.compose(key(KeyCode::Enter), true);
        assert_eq!(
            (
                d.editors[2].string().as_str(),
                d.notice.contains("no /nope")
            ),
            ("/nope", true)
        );
        for (line, staging) in [("/up", false), ("endo update --staging", true)] {
            d.editors[2].set(line);
            let typed = d.compose(key(KeyCode::Enter), true);
            assert!(matches!(typed, Typed::Update(s) if s == staging));
            // The session takes it once no other job is in the way.
            assert!(!d.editors[2].is_empty());
        }
        d.editors[2].set("/changelog");
        assert!(matches!(d.compose(key(KeyCode::Enter), true), Typed::Done));
        assert!(d.card.take().unwrap().starts_with("Changelog\n"));
        d.editors[2].set("/changelog 9");
        d.compose(key(KeyCode::Enter), true);
        assert!(d.card.is_none() && d.notice.contains("/changelog all"));
        // The agent answers these.
        for line in ["/fix only L3", "/usr/bin is a path", "why?"] {
            d.editors[2].set(line);
            assert!(matches!(d.compose(key(KeyCode::Enter), true), Typed::Pass));
            assert_eq!(d.editors[2].string(), line);
        }
        Ok(())
    }

    #[test]
    fn cuts_edit_the_message_and_shortcuts_work_when_it_is_empty() {
        let mut d = Desk {
            focus: 2,
            ..Default::default()
        };
        for c in ['u', 'k', 'w', 'y'] {
            assert!(matches!(d.compose(ctrl(c), true), Typed::Pass));
        }
        d.editors[2].set("why is this open");
        d.compose(KeyEvent::new(KeyCode::Backspace, KeyModifiers::ALT), true);
        assert_eq!(d.editors[2].string(), "why is this ");
        d.compose(ctrl('u'), true);
        assert!(d.editors[2].is_empty());
        d.compose(ctrl('y'), true);
        assert_eq!(d.editors[2].string(), "why is this open");
        // A toolbar button is always the shortcut.
        assert!(matches!(d.compose(ctrl('k'), false), Typed::Pass));
        d.focus = 1;
        assert!(matches!(d.compose(ctrl('k'), true), Typed::Pass));
    }

    #[test]
    fn a_new_conversation_keeps_the_failure_the_agent_must_fix() {
        let mut d = Desk {
            focus: 2,
            checked: Some(false),
            ..Default::default()
        };
        d.log("› old question");
        d.log("× Lean failed\n1:0: error: x");
        d.editors[2].set("/clear");
        d.compose(key(KeyCode::Enter), true);
        assert_eq!(d.logs, ["× Lean failed\n1:0: error: x"]);
        assert_eq!(
            Snapshot::last_failure(&d.logs),
            Some("Lean failed\n1:0: error: x")
        );
    }
}
