// @arch module ui: Keys, buttons, tabs and the pane layout
use super::*;

fn ctrl(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
}
fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

// Mouse and keyboard share the same commands. Keep legacy shortcuts working.
pub(super) fn normalize(k: KeyEvent) -> KeyEvent {
    use KeyCode::*;
    if k.kind == KeyEventKind::Release {
        return k;
    }
    if k.modifiers.contains(KeyModifiers::CONTROL) {
        return match k.code {
            Char('n') => key(Down),
            Char('p') => key(Up),
            Char('a') => key(Home),
            Char('e') => key(End),
            Char('b') => key(Left),
            Char('f') => key(Right),
            _ => k,
        };
    }
    match k.code {
        F(1) => ctrl('o'),
        F(2) => ctrl('t'),
        F(3) => ctrl('u'),
        F(4) => ctrl('k'),
        F(5) => ctrl('r'),
        F(6) => ctrl('d'),
        F(7) => ctrl('h'),
        F(8) => ctrl('j'),
        F(9) => ctrl('x'),
        _ => k,
    }
}

impl Desk {
    // @arch node: Share refinement and navigation actions between keyboard and mouse
    pub(super) fn input(&mut self, event: Event) -> Event {
        match event {
            Event::Key(k) => Event::Key(normalize(k)),
            Event::Mouse(m) if matches!(m.kind, MouseEventKind::Down(MouseButton::Left)) => {
                match self
                    .hits
                    .iter()
                    .find(|(r, _)| r.contains((m.column, m.row).into()))
                {
                    Some((_, Hit::Send)) => {
                        self.focus = 2;
                        self.bottom = 0;
                        Event::Key(key(KeyCode::Enter))
                    }
                    Some((_, Hit::Key(k))) => Event::Key(normalize(*k)),
                    _ => event,
                }
            }
            _ => event,
        }
    }
    pub(super) fn buttons(&mut self, f: &mut Frame, area: Rect, buttons: &[(&str, KeyEvent)]) {
        let t = theme();
        let mut x = area.x;
        for &(label, k) in buttons {
            let w = label.width() as u16;
            if x + w > area.right() {
                break;
            }
            let r = Rect::new(x, area.y, w, area.height.min(1));
            let style = if matches!(k.code, KeyCode::Char('r' | 'd' | 'o') | KeyCode::Enter) {
                t.base().fg(t.neural).bold()
            } else {
                t.base().fg(t.fg)
            };
            f.render_widget(Span::styled(label, style.bg(t.panel)), r);
            self.hits.push((r, Hit::Key(k)));
            x += w;
        }
    }
    pub(super) fn toolbar(&mut self, f: &mut Frame, area: Rect) {
        let t = theme();
        f.render_widget(Block::default().style(t.base().bg(t.panel)), area);
        let [a, b] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);
        if self.rating {
            let title = if self.model_score.is_some() {
                " Rate editor · save local training JSON"
            } else {
                " Rate the model · save spec, code and diagnostics in ~/.endo/reviews?"
            };
            f.render_widget(Span::styled(title, t.base().fg(t.math)), a);
            self.buttons(
                f,
                b,
                &[
                    (" 0 ", key(KeyCode::Char('0'))),
                    (" 1 ", key(KeyCode::Char('1'))),
                    (" 2 ", key(KeyCode::Char('2'))),
                    (" 3 ", key(KeyCode::Char('3'))),
                    (" Esc cancel ", key(KeyCode::Esc)),
                ],
            );
        } else if self.quit {
            f.render_widget(
                Span::styled(" History saved locally · JSON has unsaved changes", t.dim()),
                a,
            );
            self.buttons(
                f,
                b,
                &[
                    (" ^S Save ", ctrl('s')),
                    (" ^Q Quit ", ctrl('q')),
                    (" Esc Cancel ", key(KeyCode::Esc)),
                ],
            );
        } else {
            // While a message is being written, these three cut text in it.
            let cutting = self.focus == 2 && self.bottom < 2 && !self.editors[2].is_empty();
            let mut buttons = vec![
                (" ^R Refine ", ctrl('r')),
                (" ^V Workflow ", ctrl('v')),
                (" ^D Check ", ctrl('d')),
                (" ^H History ", ctrl('h')),
                (" ^J Chat ", ctrl('j')),
                (" ^U Suggest ", ctrl('u')),
                (" ^K Bind ", ctrl('k')),
                (" ^W Log fold ", ctrl('w')),
                (" ^G Rate ", ctrl('g')),
            ];
            buttons.retain(|(_, k)| !(cutting && matches!(k.code, KeyCode::Char('u' | 'k' | 'w'))));
            self.buttons(f, a, &buttons);
            let tab = if self.offered().is_some() {
                " Tab Accept "
            } else if self.focus == 0 && self.picked.is_some_and(|i| self.parent(i)) {
                " Tab Fold "
            } else {
                " Tab Jump/fold "
            };
            self.buttons(
                f,
                b,
                &[
                    (" ^S Save ", ctrl('s')),
                    (" ^O Open/New ", ctrl('o')),
                    (" ^Z Undo ", ctrl('z')),
                    (" ^Y Redo ", ctrl('y')),
                    (" ^Q Quit ", ctrl('q')),
                    (tab, key(KeyCode::Tab)),
                    (" ⇧Tab Pane ", key(KeyCode::BackTab)),
                    (" ^P ↑ ", ctrl('p')),
                    (" ^N ↓ ", ctrl('n')),
                ],
            );
        }
    }
    pub(super) fn toggle_split(&mut self) {
        self.split = !self.split;
        if self.bottom > 1 {
            self.show_tab(0);
        } else if !self.split {
            self.show_tab(usize::from(self.focus == 1));
        }
    }
    pub(super) fn layout(&mut self, body: Rect) -> [Rect; 7] {
        let (intent_w, upper_h, lean_w) = self.sizes.layout(body);
        let [upper, bridge, tabs, main] = Layout::vertical([
            Constraint::Length(upper_h),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(body);
        let [intent, advice] =
            Layout::horizontal([Constraint::Length(intent_w), Constraint::Fill(1)]).areas(upper);
        let [lean, agent] = if self.split && self.bottom < 2 {
            Layout::horizontal([Constraint::Length(lean_w), Constraint::Fill(1)]).areas(main)
        } else if self.bottom == 1 {
            [main, Rect::default()]
        } else {
            [Rect::default(), main]
        };
        let chat_h = if self.bottom >= 2 {
            0
        } else {
            let footer = u16::from(agent.height >= 7);
            self.sizes.chat_height(
                agent.height,
                footer
                    + screen::Composer::height(
                        &self.editors[2],
                        agent.width,
                        agent.height.saturating_sub(footer + 2),
                    ),
            )
        };
        let [log, chat] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(chat_h)]).areas(agent);
        [intent, advice, bridge, tabs, lean, log, chat]
    }
    pub(super) fn tabs(&mut self, f: &mut Frame, area: Rect) {
        let t = theme();
        let mut x = area.x;
        let narrow = area.width < 70;
        let split = if self.split { " ◀ " } else { " ▶ " };
        let buttons = if narrow {
            [" Agent ", " Lean ", " Checks ", " Links "]
        } else {
            [" ◆ Agent ", " λ Lean ", " ● Checks ", " ↗ Links "]
        };
        for (i, title) in buttons.iter().enumerate() {
            let width = (title.width() as u16).min(area.right() - x);
            let r = Rect::new(x, area.y, width, area.height);
            let style = if i == self.bottom {
                t.base().bg(t.neural).fg(t.on_pending).bold()
            } else {
                t.dim().bg(t.panel)
            };
            f.render_widget(Span::styled(*title, style), r);
            self.hits.push((r, Hit::Panel(i)));
            x += width;
        }
        let r = Rect::new(x, area.y, area.right() - x, area.height);
        let label = if narrow {
            split
        } else if self.split {
            " ◀ Join ^L "
        } else {
            " ▶ Split ^L "
        };
        self.buttons(f, r, &[(label, ctrl('l')), (" ^T Tabs ", ctrl('t'))]);
        if self.bottom == 3 && !narrow {
            let offset = (label.width() + 9) as u16;
            if r.width > offset {
                self.buttons(
                    f,
                    Rect::new(x + offset, r.y, r.width - offset, r.height),
                    &[(" ^X Clear stale ", ctrl('x'))],
                );
            }
        }
    }
}

#[test]
fn tab_reveals_lean_and_split_keeps_both_visible() -> Result<()> {
    let mut d = Desk::default();
    d.editors[0].set("first\nsecond");
    d.editors[1].set("def first := 1\ndef second :=\n  2");
    d.select(0, 0);
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(112, 32))?;
    let ds = d.doc("").declarations();
    t.draw(|f| d.draw(f, &ds, false))?;
    assert!(d.areas[1].is_empty() && !d.areas[3].is_empty());
    for (key, pos) in [('n', 6), ('p', 0), ('n', 6)] {
        d.edit(normalize(ctrl(key)).code, None);
        assert_eq!(d.editors[0].cur, pos);
    }
    d.tab(&ds);
    t.draw(|f| d.draw(f, &ds, false))?;
    assert_eq!((d.focus, d.bottom), (1, 1));
    assert!(d.open.contains(&1));
    assert_eq!(d.editors[1].cur, 15);
    assert!(d.areas[3].is_empty() && !d.areas[1].is_empty());
    let rect = d
        .hits
        .iter()
        .find(|(_, h)| matches!(h,Hit::Key(k) if *k==ctrl('l')))
        .unwrap()
        .0;
    let event = d.input(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x + 1,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(event, Event::Key(ctrl('l')));
    d.toggle_split();
    t.draw(|f| d.draw(f, &ds, true))?;
    assert!(
        !d.areas[3].is_empty()
            && d.areas[1].right() == d.areas[3].x
            && d.areas[1].y == d.areas[3].y
    );
    d.toggle_split();
    assert_eq!(d.bottom, 1);
    Ok(())
}

#[test]
fn project_and_history_shortcuts_match_the_toolbar() -> Result<()> {
    let mut desk = Desk::default();
    let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(100, 30))?;
    terminal.draw(|f| desk.draw(f, &[], false))?;
    for (alias, shortcut, label) in [(1, 'o', "^O Open/New"), (7, 'h', "^H History")] {
        assert_eq!(normalize(key(KeyCode::F(alias))), ctrl(shortcut));
        let row = desk
            .hits
            .iter()
            .find_map(|(area, hit)| {
                if !matches!(hit,Hit::Key(k) if *k==ctrl(shortcut)) {
                    return None;
                }
                let text: String = (area.x..area.right())
                    .map(|x| terminal.backend().buffer()[(x, area.y)].symbol())
                    .collect();
                (text.trim() == label).then_some(*area)
            })
            .expect("toolbar shortcut");
        let click = Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: row.x,
            row: row.y,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(desk.input(click), Event::Key(ctrl(shortcut)));
    }
    Ok(())
}
