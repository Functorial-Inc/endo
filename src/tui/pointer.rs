// @arch module ui: Mouse input in the chat
use super::*;
use ratatui::{
    crossterm::event::{
        Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    },
    layout::Rect,
};

#[derive(Default)]
pub(crate) struct Pointer {
    pub prompt: Rect,
    pub top: usize,
    pub menu: Rect,
    pub first: usize,
    pub action: Rect,
    pub groups: Vec<(Rect, usize)>,
}

impl Chat {
    pub(super) fn toggle_group(&mut self, group: usize) {
        if !self.toggled.insert(group) {
            self.toggled.remove(&group);
        }
        self.tool_anchor = Some(group);
    }
    pub(super) fn pointer_input(&mut self, m: MouseEvent, busy: bool) -> Option<Action> {
        let pos = (m.column, m.row).into();
        let click = m.kind == MouseEventKind::Down(MouseButton::Left);
        let wheel = match m.kind {
            MouseEventKind::ScrollUp => -3,
            MouseEventKind::ScrollDown => 3,
            _ if click => 0,
            _ => return None,
        };
        let p = &self.pointer;
        let press = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        if p.menu.contains(pos) {
            let len = self.choices().rows.len();
            if !click {
                self.selected = self
                    .selected
                    .saturating_add_signed(wheel)
                    .min(len.saturating_sub(1));
            } else {
                let index = p.first + usize::from(m.row - p.menu.y);
                if index < len {
                    self.selected = index;
                    return self.input(press(KeyCode::Tab), busy);
                }
            }
        } else if click && p.action.contains(pos) {
            return if busy {
                Some(Action::Cancel)
            } else {
                self.input(press(KeyCode::Enter), false)
            };
        } else if p.prompt.contains(pos) && (click || p.prompt.height > 1) {
            if click {
                self.editor.place(
                    self.width,
                    usize::from(m.column.saturating_sub(p.prompt.x + 3)),
                    p.top + usize::from(m.row - p.prompt.y),
                );
            } else {
                self.editor.scroll_lines(self.width, wheel);
            }
        } else if !click {
            self.scroll = self.scroll.saturating_add_signed(-wheel);
        } else if let Some((_, group)) = p.groups.iter().find(|(r, _)| r.contains(pos)) {
            self.toggle_group(*group);
        }
        None
    }
}

#[test]
fn compact_reply_preserves_chat() -> Result<()> {
    use ratatui::{backend::TestBackend, Terminal};
    let mut c = Chat::default();
    let reply = "Proof complete.\nDetails\nMore details\nFinal step";
    c.update(Update::Text(reply.into()));
    let mut t = Terminal::new(TestBackend::new(90, 32))?;
    for open in [true, false, true] {
        t.draw(|f| c.draw(f, false))?;
        let text: String = t
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("Proof complete."));
        assert_eq!(text.contains("▸ Proof complete."), !open);
        assert_eq!(text.contains("Final step"), open);
        assert!(matches!(c.items.as_slice(),[Item::Answer(s)] if s==reply));
        c.input(
            Event::Key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL)),
            false,
        );
    }
    Ok(())
}

#[test]
fn long_replies_wrap_between_words() {
    use ratatui::text::Line;
    let rows = |text: &str| -> Vec<String> {
        screen::indent(vec![Line::raw(text.to_owned())], 13)
            .iter()
            .map(|l| l.to_string())
            .collect()
    };
    assert_eq!(rows(" alpha beta gamma"), ["    alpha", "   beta gamma"]);
    assert_eq!(rows("abcdefghijklm"), ["   abcdefghij", "   klm"]);
    assert_eq!(rows(""), ["   "]);
}

#[test]
fn clickable_chat_and_tools() -> Result<()> {
    use ratatui::{backend::TestBackend, Terminal};
    let mut c = Chat::default();
    let mut t = Terminal::new(TestBackend::new(90, 24))?;
    c.update(Update::Tool("check Lean".into()));
    c.update(Update::Result {
        ok: true,
        text: "verified".into(),
    });
    c.editor.set("aλb");
    t.draw(|f| c.draw(f, false))?;
    let click = |column, row| {
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column,
            row,
            modifiers: KeyModifiers::NONE,
        })
    };
    let zone = c.pointer.groups[0].0;
    c.input(click(zone.x + 1, zone.y), false);
    assert!(c.toggled.contains(&0));
    t.draw(|f| c.draw(f, false))?;
    let rendered: String = t
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(rendered.contains("verified"));
    c.input(click(5, c.pointer.prompt.y), false);
    assert_eq!(c.editor.cur, 1);
    c.editor.set("/sp");
    t.draw(|f| c.draw(f, false))?;
    c.input(click(c.pointer.menu.x, c.pointer.menu.y), false);
    assert_eq!(c.editor.string(), "/spec ");
    Ok(())
}
