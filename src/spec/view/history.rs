mod preview;
use super::*;
pub(super) use preview::Preview;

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
        let [tree, preview] = if a.width < 60 {
            Layout::vertical([Constraint::Percentage(35), Constraint::Fill(1)]).areas(body)
        } else {
            Layout::horizontal([Constraint::Percentage(38), Constraint::Fill(1)]).areas(body)
        };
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
            let mut label_area = r;
            if let Some(v) = self
                .preview
                .as_ref()
                .filter(|v| v.id == *id && v.parent.is_some() && !self.full_revision)
            {
                let counts = v.counts();
                if r.width as usize > counts.width() + 14 {
                    label_area.width -= counts.width() as u16;
                    f.render_widget(counts.style(style).right_aligned(), r);
                }
            }
            f.render_widget(
                Paragraph::new(format!(" {prefix} {label}")).style(style),
                label_area,
            );
            self.hits.push((r, Hit::Revision(i)));
        }
        if let Some(v) = &self.preview {
            let title = match v.parent {
                Some(parent) if !self.full_revision => format!(" Diff {parent} → {} ", v.id),
                _ => format!(" Revision {} ", v.id),
            };
            let panel = Block::bordered().title(title).style(t.dim());
            let inside = panel.inner(preview);
            f.render_widget(panel, preview);
            if !inside.is_empty() {
                let p = Paragraph::new(v.lines.clone())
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
                (
                    if self.full_revision {
                        " D Diff "
                    } else {
                        " D Full "
                    },
                    k(KeyCode::Char('d')),
                ),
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
        if self
            .preview
            .as_ref()
            .is_none_or(|v| v.id != id || v.palette != theme().panel)
        {
            self.preview = Some(Preview::load(p, id, self.full_revision)?);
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
                KeyCode::Char('d' | 'D') => {
                    self.full_revision = !self.full_revision;
                    self.preview = None;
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
    assert!(d
        .preview
        .as_ref()
        .unwrap()
        .lines
        .iter()
        .any(|l| l.to_string().contains("left")));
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

#[test]
fn diff_uses_parent_and_keeps_syntax_colors() -> Result<()> {
    let mut d = Desk::default();
    d.editors[1].set("def x := 1");
    let mut project = Project::new(Path::new("fork"), &d.snapshot(""))?;
    d.editors[1].set("def unrelated := 42");
    project.record(1, "sibling", &d.snapshot(""), true)?;
    d.editors[1].set("def x := 2");
    let child = project.record(1, "change", &d.snapshot(""), true)?;
    d.graph = project.graph()?;
    d.selected = d.graph.iter().position(|(id, _)| *id == child).unwrap();
    d.update_preview(&project)?;
    let mut term = Terminal::new(ratatui::backend::TestBackend::new(112, 28))?;
    term.draw(|f| d.history(f))?;
    let t = theme();
    let buffer = term.backend().buffer();
    let rows: Vec<_> = buffer
        .content
        .chunks(112)
        .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
        .collect();
    assert!(rows.iter().any(|row| row.contains("+1 −1")));
    assert!(!rows.iter().any(|row| row.contains("unrelated")));
    let mut backgrounds = vec![];
    for (mark, n, color) in [("−", 1, t.bad), ("+", 2, t.good)] {
        let (y, row) = rows
            .iter()
            .enumerate()
            .find(|(_, row)| row.contains(&format!("{mark} def x := {n}")))
            .unwrap();
        let x = row.chars().position(|c| c.to_string() == mark).unwrap();
        let cells = &buffer.content[y * 112 + x..];
        assert_eq!(cells[0].fg, color);
        assert_eq!(cells[2].fg, t.kw);
        assert_eq!(cells[11].fg, t.num);
        assert_eq!(cells[2].bg, cells[0].bg);
        backgrounds.push(cells[2].bg);
    }
    assert_ne!(backgrounds[0], backgrounds[1]);
    d.graph_event(
        Event::Key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE)),
        &project,
    )?;
    d.update_preview(&project)?;
    let lines = &d.preview.as_ref().unwrap().lines;
    assert!(lines.iter().any(|l| l.to_string().contains("def x := 2")));
    assert!(!lines.iter().any(|l| l.to_string().contains("def x := 1")));
    assert_eq!(project.head, child);
    Ok(())
}
