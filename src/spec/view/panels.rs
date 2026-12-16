// @arch module ui: Show intent links, suggestions and the next open property in Checks
use super::*;

impl Desk {
    pub(super) fn pick(&mut self, index: usize) {
        if let Some(s) = self.suggestions.get(index) {
            let start = s.span.start;
            self.picked = Some(index);
            self.select(0, start);
            self.notice = "Choose a Lean declaration · ^K bind".into();
        }
    }
    // @arch node: Link the selected phrase to the declaration under the cursor
    pub(super) fn bind(&mut self, doc: &Document, ds: &[Decl]) {
        if self.focus == 0 {
            let pos = self.editors[0].cur;
            if let Some(i) = self
                .bindings
                .iter()
                .position(|b| (b.start..b.end).contains(&pos) && b.target(doc, ds).is_some())
            {
                self.bindings.remove(i);
                self.picked = None;
                self.notice = "Unlinked intent".into();
                return;
            }
            if let Some(i) = self.suggestions.iter().position(|s| s.span.contains(&pos)) {
                self.pick(i);
            }
        }
        if self.focus != 1 {
            self.notice = "Select a term · move to Lean · ^K bind".into();
            return;
        }
        let Some(s) = self.picked.and_then(|i| self.suggestions.get(i)) else {
            self.notice = "^U selects a suggestion".into();
            return;
        };
        let e = &self.editors[1];
        let line = e.text[..e.cur].iter().filter(|&&c| c == '\n').count();
        let Some(d) = ds.iter().find(|d| (d.line..d.end).contains(&line)) else {
            self.notice = "Move to a Lean declaration first".into();
            return;
        };
        let link = Binding::new(doc, s.span.clone(), d);
        if link.target(doc, ds).is_none() {
            self.notice = "Ambiguous declaration · give it a unique name".into();
            return;
        }
        self.notice = format!("{} → {}", s.term, d.name);
        self.bindings.push(link);
        self.picked = None;
        self.suggestion_start = 0;
    }
    pub(super) fn show_tab(&mut self, i: usize) {
        self.bottom = i;
        self.scroll = 0;
        if i == 1 {
            self.focus = 1;
            self.manual[1] = false;
        } else if i == 0 && self.focus == 1 {
            self.focus = 2;
        } else if i >= 2 {
            self.focus = 0;
        }
    }
    pub(super) fn suggestions_panel(&mut self, f: &mut Frame, area: Rect) {
        let t = theme();
        let block = Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(t.dim())
            .title(Span::styled(
                " ✦ SUGGESTIONS · ^U ",
                t.base().fg(t.math).bold(),
            ));
        let inner = block.inner(area);
        f.render_widget(block, area);
        if inner.is_empty() {
            return;
        }
        if self.suggestions.is_empty() {
            f.render_widget(Paragraph::new(" No open terms").style(t.dim()), inner);
            return;
        }
        let stride = if inner.height >= 6 && inner.width < 50 {
            2
        } else {
            1
        };
        let count = usize::from(inner.height / stride);
        self.suggestion_start = self
            .suggestion_start
            .min(self.suggestions.len().saturating_sub(count));
        for (row, (i, s)) in self
            .suggestions
            .iter()
            .enumerate()
            .skip(self.suggestion_start)
            .take(count)
            .enumerate()
        {
            let r = Rect::new(inner.x, inner.y + row as u16 * stride, inner.width, stride);
            let active = Some(i) == self.picked;
            let marker = if active { " ▸ " } else { " ◇ " };
            let style = if active {
                t.base().bg(t.panel)
            } else {
                t.base()
            };
            let mut line = Line::from(vec![
                Span::styled(marker, style.fg(t.math)),
                Span::styled(&s.term, style.fg(t.math).bold()),
            ]);
            let mut lines = Vec::new();
            if stride == 1 {
                line.push_span(Span::styled(format!("  {}", s.question), style.fg(t.muted)));
                lines.push(line);
            } else {
                lines.push(line);
                lines.push(Line::styled(
                    format!("   {}", s.question),
                    style.fg(t.muted),
                ));
            }
            f.render_widget(Paragraph::new(lines).style(style), r);
            self.hits.push((r, Hit::Suggestion(i)));
        }
    }
    pub(super) fn panel_messages(&self, ds: &[Decl]) -> Vec<String> {
        if self.bottom == 3 {
            let doc = self.doc("");
            let mut items = vec![];
            for b in &doc.bindings {
                if b.line.is_none() {
                    items.push(format!(
                        "× Review · {} → {} · quote or declaration changed",
                        b.exact, b.declaration
                    ));
                }
            }
            for d in ds {
                for span in &d.links {
                    let quote: String =
                        doc.spec.chars().skip(span.start).take(span.len()).collect();
                    items.push(format!(
                        "L{} · {} → {} {}",
                        d.line + 1,
                        quote,
                        d.kind,
                        d.name
                    ));
                }
            }
            if items.is_empty() {
                items.push("^U select term · move to Lean · ^K bind".into());
            }
            return items;
        }
        if self.bottom == 2 && !self.progress.goals.is_empty() {
            let doc = self.doc("");
            let mut items = doc.check_rows();
            if doc.progress.checked(&doc.lean) == Some(false) {
                if let Some(error) = self.logs.iter().rev().find(|m| m.starts_with("× Lean")) {
                    items.insert(0, error.clone());
                }
            }
            return items;
        }
        let mut items: Vec<_> = self
            .logs
            .iter()
            .chain(&self.live)
            .filter(|s| {
                self.bottom < 2
                    || s.starts_with("✓ Lean")
                    || s.starts_with("× Lean")
                    || s.starts_with("03  Lean")
                    || s.starts_with("04  Isolating")
                    || s.strip_prefix('L')
                        .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
            })
            .map(|s| match s.as_str() {
                "Write a task, then F5 to synthesize. F6 checks only Lean." => {
                    "Write a task, then ^R to synthesize. ^D checks only Lean.".to_owned()
                }
                _ => s.clone(),
            })
            .collect();
        if items.is_empty() {
            items.push("^D checks this file with Lean".into());
        }
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    #[test]
    fn full_width_tabs_and_binding_round_trip() -> Result<()> {
        let mut d = Desk::default();
        d.editors[0].set("Always return exit code 0");
        d.editors[1].set("def status := 0\ntheorem ok : status = 0 := rfl");
        d.log("› a chat message");
        d.log("✓ Lean passed\ncompiled");
        let before = d.doc("demo");
        let ds = before.declarations();
        let mut t = Terminal::new(TestBackend::new(120, 32))?;
        t.draw(|f| d.draw(f, &ds, false))?;
        assert_eq!(d.areas[3].width, 120);
        assert_eq!(d.areas[2].width, 120);
        assert!(d.areas[1].is_empty());
        assert_eq!(d.areas[0].right(), d.areas[4].x);
        assert!(d.areas[3].y > d.areas[0].bottom());
        let click = |r: Rect| MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: r.x + 1,
            row: r.y + 1,
            modifiers: KeyModifiers::NONE,
        };
        d.mouse(click(d.areas[4]));
        assert_eq!(d.picked, Some(0));
        assert_eq!(d.editors[0].cur, 14);
        d.show_tab(1);
        t.draw(|f| d.draw(f, &ds, false))?;
        assert_eq!(d.areas[1].width, 120);
        d.mouse(click(d.areas[1]));
        d.bind(&before, &ds);
        assert_eq!(d.bindings.len(), 1);
        let doc = d.doc("demo");
        assert_eq!(doc.lean, before.lean);
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("doc.json");
        doc.save(&path)?;
        let loaded: Document = serde_json::from_slice(&std::fs::read(path)?)?;
        assert!(loaded == doc);
        let ds = loaded.declarations();
        assert_eq!(ds[0].phrase, "exit code 0");
        for i in [2, 3, 0] {
            let hit = d
                .hits
                .iter()
                .find(|(_, h)| matches!(h,Hit::Panel(j) if *j==i))
                .unwrap()
                .0;
            d.mouse(MouseEvent {
                row: hit.y,
                ..click(hit)
            });
            t.draw(|f| d.draw(f, &ds, false))?;
            assert_eq!(d.bottom, i);
            let messages = d.panel_messages(&ds).join("\n");
            assert_eq!(messages.contains("a chat message"), i == 0);
            assert_eq!(messages.contains("exit code 0"), i == 3);
            assert_eq!(messages.contains("Lean passed"), i != 3);
        }
        d.select(0, 16);
        d.tab(&ds);
        assert_eq!(d.focus, 1);
        d.select(0, 16);
        d.bind(&doc, &ds);
        assert!(d.bindings.is_empty());
        Ok(())
    }
}
