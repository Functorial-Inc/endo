// @arch module ui: The dialog that changes the binding of a term
use super::*;

pub(super) struct Dialog {
    options: Vec<(Target, String)>,
    selected: usize,
    input: Editor,
    field: Rect,
    top: usize,
}

impl Desk {
    pub(super) fn right_click(&mut self, m: MouseEvent, ds: &[Decl]) {
        let pos = (m.column, m.row).into();
        let Some((_, target)) = self.terms.iter().find(|(r, _)| r.contains(pos)) else {
            return;
        };
        let mut options = vec![];
        let source = self.editors[1].string();
        for d in ds {
            for span in &d.links {
                if span.start == target.start && span.end == target.end {
                    let header = source.lines().nth(d.line).unwrap_or_default().to_owned();
                    options.push((
                        Target {
                            line: d.line,
                            ..*target
                        },
                        header,
                    ));
                }
            }
        }
        let Some(selected) = options.iter().position(|(t, _)| t == target) else {
            return;
        };
        self.dialog = Some(Dialog {
            options,
            selected,
            input: Editor::configured(),
            field: Rect::default(),
            top: 0,
        });
    }

    pub(super) fn draw_dialog(&mut self, f: &mut Frame) {
        let Some(d) = &mut self.dialog else { return };
        let t = theme();
        let full = f.area();
        let area = full.inner(Margin {
            horizontal: full.width.saturating_sub(78) / 2,
            vertical: full.height.saturating_sub(10) / 2,
        });
        f.buffer_mut()
            .set_style(full, Style::default().add_modifier(Modifier::DIM));
        f.render_widget(ratatui::widgets::Clear, area);
        let block = Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .title(" Change binding of term ")
            .style(t.base())
            .border_style(t.base().fg(t.neural).bold());
        let inner = block.inner(area);
        f.render_widget(block, area);
        let [term, header, field, help] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        let (target, decl) = &d.options[d.selected];
        let text: String = self.editors[0].text[target.start..target.end]
            .iter()
            .collect();
        let cycle = if d.options.len() > 1 {
            format!("   Tab · {}/{}", d.selected + 1, d.options.len())
        } else {
            String::new()
        };
        f.render_widget(
            Line::from(vec![
                format!(" {text}").fg(t.math).bold(),
                format!("  →  L{}{cycle}", target.line + 1).fg(t.muted),
            ]),
            term,
        );
        f.render_widget(
            Line::styled(format!(" {decl}"), t.base().fg(t.lean)),
            header,
        );
        f.render_widget(Line::styled(" Enter apply   Esc cancel", t.dim()), help);
        d.field = field;
        if field.width < 5 || field.height < 3 {
            return;
        }
        let width = usize::from(field.width - 3);
        let (runs, (x, y)) = d.input.layout(width);
        d.top = y.saturating_sub(usize::from(field.height - 3));
        let mut lines: Vec<_> = runs
            .into_iter()
            .skip(d.top)
            .map(|r| Line::raw(r.into_iter().map(|(s, _)| s).collect::<String>()))
            .collect();
        if d.input.is_empty() {
            lines = vec![Line::styled(
                "Describe the new interpretation…",
                t.dim().italic(),
            )];
        }
        f.render_widget(
            Paragraph::new(lines).block(
                Block::bordered()
                    .border_style(t.neural)
                    .title(" New interpretation "),
            ),
            field,
        );
        f.set_cursor_position((field.x + 1 + x as u16, field.y + 1 + (y - d.top) as u16));
    }

    // @arch node: Edit the new interpretation, and return it on Enter
    pub(super) fn dialog_event(&mut self, event: Event) -> Option<(Target, String)> {
        let dialog = self.dialog.as_mut()?;
        let e = &mut dialog.input;
        let width = usize::from(dialog.field.width.saturating_sub(3)).max(1);
        match event {
            Event::Paste(s) => e.insert_str(&clean(&s).replace(['\r', '\n', '\t'], " ")),
            Event::Mouse(m)
                if m.kind == MouseEventKind::Down(MouseButton::Left)
                    && dialog.field.contains((m.column, m.row).into()) =>
            {
                e.place(
                    width,
                    usize::from(m.column.saturating_sub(dialog.field.x + 1)),
                    dialog.top + usize::from(m.row.saturating_sub(dialog.field.y + 1)),
                );
            }
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                if k.code == KeyCode::Esc {
                    self.dialog = None;
                    return None;
                }
                if e.readline(&k) {
                    return None;
                }
                let k = e.map_key(controls::normalize(k))?;
                match k.code {
                    KeyCode::Enter => {
                        let text = e.string().trim().to_owned();
                        if !text.is_empty() {
                            let target = dialog.options[dialog.selected].0;
                            self.dialog = None;
                            // @arch step rebind 10: user -> spec::view: right-click a term and describe it
                            return Some((target, text));
                        }
                    }
                    KeyCode::Tab => dialog.selected = (dialog.selected + 1) % dialog.options.len(),
                    KeyCode::Char(c)
                        if !k
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        e.insert(c)
                    }
                    KeyCode::Left => e.left(),
                    KeyCode::Right => e.right(),
                    KeyCode::Up => e.scroll_lines(width, -1),
                    KeyCode::Down => e.scroll_lines(width, 1),
                    KeyCode::Home => e.home(),
                    KeyCode::End => e.end(),
                    KeyCode::Backspace => e.backspace(),
                    KeyCode::Delete => e.delete(),
                    _ => {}
                }
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    #[tokio::test]
    async fn right_click_and_enter_create_exactly_one_undoable_revision() -> Result<()> {
        let mut d = Desk::default();
        d.editors[0].set("λ returns zero");
        d.editors[1].set("def outcome := 1 -- @spec returns zero\n\ndef untouched := 7");
        let original = d.doc("");
        let mut project = Project::new(Path::new("test"), &d.snapshot(""))?;
        let initial = project.head;
        let ds = original.declarations();
        let mut t = Terminal::new(TestBackend::new(90, 30))?;
        t.draw(|f| d.draw(f, &ds, false))?;
        let click = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Right),
            column: 8,
            row: 2,
            modifiers: KeyModifiers::NONE,
        };
        d.right_click(click, &ds);
        assert!(d.dialog.is_some());
        t.draw(|f| d.draw(f, &ds, false))?;
        let key = |k| Event::Key(KeyEvent::new(k, KeyModifiers::NONE));
        d.dialog_event(key(KeyCode::Esc));
        assert!(d.dialog.is_none());
        d.right_click(click, &ds);
        d.dialog_event(Event::Paste("Return 0".into()));
        let (target, instruction) = d.dialog_event(key(KeyCode::Enter)).unwrap();
        assert_eq!(instruction, "Return 0");
        let mut task = Work {
            agent: "Endo",
            base: initial,
            kind: Job::Rebind(target),
            state: d.snapshot(""),
            log: vec!["Rebind · returns zero\nReturn 0".into()],
            partial: String::new(),
            flow: None,
            rx: mpsc::unbounded_channel().1,
            task: tokio::spawn(std::future::pending()),
        };
        task.commit(
            Err(anyhow::anyhow!("Lean failed")),
            false,
            &mut project,
            &mut d,
            &original,
        )?;
        assert_eq!(project.graph()?.len(), 1);
        assert!(d.doc("") == original);
        assert_eq!(d.logs.len(), 2);
        assert!(d.logs[1].contains("Lean failed"));
        task.log = vec!["Rebind · returns zero\nReturn 0".into()];
        let changed = target.apply(
            original.clone(),
            &instruction,
            "def outcome := 0 -- @spec returns zero",
        )?;
        task.commit(
            Ok(Response::Bound(changed.clone(), false)),
            false,
            &mut project,
            &mut d,
            &original,
        )?;
        assert_eq!(project.graph()?.len(), 2);
        assert_eq!(d.checked, Some(false));
        assert_eq!(
            d.editors[1].string(),
            "def outcome := 0 -- @spec returns zero\n\ndef untouched := 7"
        );
        assert_eq!(d.bindings[0].exact, "returns zero");
        assert_eq!(d.bindings[0].interpretation.as_deref(), Some("Return 0"));
        assert_eq!(project.adjacent(false)?, Some(initial));
        d.restore(project.checkout(initial)?, &original);
        assert!(d.doc("") == original && d.logs.is_empty());
        let redo = project.adjacent(true)?.unwrap();
        d.restore(project.checkout(redo)?, &original);
        assert!(d.doc("") == changed && d.snapshot("").context().contains("Return 0"));
        Ok(())
    }
}
