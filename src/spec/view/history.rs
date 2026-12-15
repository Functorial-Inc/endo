use super::*;

impl Desk {
    pub(super) fn history(&mut self, f: &mut Frame) {
        self.hits.clear();
        let t = theme();
        let screen = f.area();
        let area = screen.inner(Margin {
            horizontal: screen.width / 14,
            vertical: screen.height / 10,
        });
        self.modal = area;
        f.buffer_mut()
            .set_style(screen, Style::default().add_modifier(Modifier::DIM));
        f.render_widget(ratatui::widgets::Clear, area);
        let block = Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .title(" ⑂  PROJECT HISTORY ")
            .border_style(t.base().fg(t.neural))
            .style(t.base());
        let a = block.inner(area);
        f.render_widget(block, area);
        let [body, buttons] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(a);
        let [tree, preview] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Percentage(if a.width >= 60 { 48 } else { 0 }),
        ])
        .areas(body);
        self.preview_area = preview;
        let start = self
            .selected
            .saturating_sub(tree.height as usize / 2)
            .min(self.graph.len().saturating_sub(tree.height as usize));
        for (off, (i, (id, label))) in self
            .graph
            .iter()
            .enumerate()
            .skip(start)
            .take(tree.height.into())
            .enumerate()
        {
            let r = Rect::new(tree.x, tree.y + off as u16, tree.width, 1);
            let active = *id == self.head;
            let style = if i == self.selected {
                t.base().fg(t.neural).bg(t.panel).bold()
            } else if active {
                t.base().fg(t.good)
            } else {
                t.base()
            };
            let prefix = if active { "◆" } else { " " };
            f.render_widget(Paragraph::new(format!(" {prefix} {label}")).style(style), r);
            self.hits.push((r, Hit::Revision(i)));
        }
        if let Some((id, text)) = &self.preview {
            let panel = Block::bordered()
                .title(format!(" Revision {id} "))
                .style(t.dim());
            let inside = panel.inner(preview);
            f.render_widget(panel, preview);
            if !inside.is_empty() {
                let p = Paragraph::new(text.as_str())
                    .style(t.base())
                    .wrap(Wrap { trim: false });
                self.preview_scroll = self.preview_scroll.min(
                    p.line_count(inside.width)
                        .saturating_sub(inside.height.into())
                        .min(65535) as u16,
                );
                f.render_widget(p.scroll((self.preview_scroll, 0)), inside);
            }
        }
        let k = |code| KeyEvent::new(code, KeyModifiers::NONE);
        self.buttons(
            f,
            buttons,
            &[
                (" Enter Restore ", k(KeyCode::Enter)),
                (" Esc Close ", k(KeyCode::Esc)),
                (" ↑ ", k(KeyCode::Up)),
                (" ↓ ", k(KeyCode::Down)),
                (" ◀ Parent ", k(KeyCode::Left)),
                (" Child ▶ ", k(KeyCode::Right)),
            ],
        );
    }
    pub(super) fn update_preview(&mut self, p: &Project) -> Result<()> {
        let Some(&(id, _)) = self.graph.get(self.selected) else {
            self.preview = None;
            return Ok(());
        };
        if self.preview.as_ref().is_none_or(|(old, _)| *old != id) {
            let s = p.preview(id)?;
            let status = match s.checked {
                Some(true) => "● passed",
                Some(false) => "● failed",
                None => "○ unchecked",
            };
            self.preview = Some((
                id,
                format!(
                    "INTENT\n{}\n\nLEAN  {status}\n{}\n\nAGENT · {} entries\n{}",
                    s.doc.spec,
                    s.doc.lean,
                    s.logs.len(),
                    s.logs.join("\n\n")
                ),
            ));
            self.preview_scroll = 0;
        }
        Ok(())
    }
    pub(super) fn graph_event(&mut self, event: Event, project: &Project) -> Result<Option<i64>> {
        let mut step = 0;
        match event {
            Event::Key(k) => match k.code {
                KeyCode::Esc | KeyCode::Char('o')
                    if k.code == KeyCode::Esc || k.modifiers.contains(KeyModifiers::CONTROL) =>
                {
                    self.graph.clear()
                }
                KeyCode::Enter => return Ok(Some(self.graph[self.selected].0)),
                KeyCode::Up | KeyCode::Down if k.modifiers.contains(KeyModifiers::SHIFT) => {
                    self.preview_scroll = self
                        .preview_scroll
                        .saturating_add_signed(if k.code == KeyCode::Up { -3 } else { 3 });
                }
                KeyCode::Up => step = -1,
                KeyCode::Down => step = 1,
                KeyCode::PageUp => step = -10,
                KeyCode::PageDown => step = 10,
                KeyCode::Home => self.selected = 0,
                KeyCode::End => self.selected = self.graph.len() - 1,
                KeyCode::Left | KeyCode::Right => {
                    let id = self.graph[self.selected].0;
                    if let Some(next) = project.neighbor(id, k.code == KeyCode::Right)? {
                        if let Some(i) = self.graph.iter().position(|(n, _)| *n == next) {
                            self.selected = i;
                        }
                    }
                }
                _ => {}
            },
            Event::Mouse(m) => {
                let pos = (m.column, m.row).into();
                match m.kind {
                    MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                        let n = if m.kind == MouseEventKind::ScrollUp {
                            -3
                        } else {
                            3
                        };
                        if self.preview_area.contains(pos) {
                            self.preview_scroll = self.preview_scroll.saturating_add_signed(n);
                        } else {
                            step = n as isize;
                        }
                    }
                    MouseEventKind::Down(MouseButton::Left) => {
                        if !self.modal.contains(pos) {
                            self.graph.clear();
                        } else if let Some((_, Hit::Revision(i))) =
                            self.hits.iter().find(|(r, _)| r.contains(pos))
                        {
                            self.selected = *i;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.selected = self
            .selected
            .saturating_add_signed(step)
            .min(self.graph.len().saturating_sub(1));
        Ok(None)
    }
}

#[test]
fn explore_branches_without_checkout() -> Result<()> {
    let mut d = Desk::default();
    let mut project = Project::new(Path::new("demo"), &d.snapshot(""))?;
    d.editors[0].set("left");
    let left = project.record(1, "left", &d.snapshot(""), true)?;
    d.editors[0].set("right");
    let right = project.record(1, "right", &d.snapshot(""), true)?;
    d.graph = project.graph()?;
    d.head = right;
    d.selected = 2;
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(110, 30))?;
    d.update_preview(&project)?;
    t.draw(|f| d.draw(f, &[], false))?;
    assert!(d.modal.width < 110 && d.modal.height < 30);
    let (rect, _) = d
        .hits
        .iter()
        .find(|(_, h)| matches!(h, Hit::Revision(1)))
        .unwrap();
    let click = Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x + 1,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(d.graph_event(click, &project)?, None);
    d.update_preview(&project)?;
    assert!(d.preview.as_ref().unwrap().1.contains("left"));
    assert_eq!(project.head, right);
    let key = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
    assert_eq!(d.graph_event(key(KeyCode::Enter), &project)?, Some(left));
    d.graph_event(key(KeyCode::Left), &project)?;
    d.graph_event(key(KeyCode::Right), &project)?;
    assert_eq!(d.graph[d.selected].0, right);
    d.graph_event(key(KeyCode::Esc), &project)?;
    assert!(d.graph.is_empty());
    assert_eq!(project.head, right);
    Ok(())
}
