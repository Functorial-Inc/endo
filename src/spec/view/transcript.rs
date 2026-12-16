// @arch module ui: Fold agent stages and link current checks to source lines
use super::*;

fn stage(msg: &str) -> Option<&'static str> {
    if msg.starts_with("Rebind · ") {
        Some("Change binding")
    } else if msg.starts_with("01  Properties") {
        Some("Identify properties")
    } else if msg.starts_with("02  Synthesis") {
        Some("Write Lean definitions")
    } else if msg.starts_with("Proof · ") {
        Some("Prove one property")
    } else if msg.starts_with("03  Lean") {
        Some("Check Lean file")
    } else if msg.starts_with("Tool ·") {
        Some("Run verifier")
    } else if msg == "Lean edit" {
        Some("Edit Lean")
    } else if msg == "Intent edit" {
        Some("Edit intent")
    } else if msg == "Intent link" {
        Some("Link intent")
    } else {
        None
    }
}

fn groups(messages: &[String]) -> Vec<(usize, usize, Option<String>)> {
    let mut out = vec![];
    let mut i = 0;
    while i < messages.len() {
        let first = i;
        let start = &messages[i];
        i += 1;
        let title = stage(start).map(|label| {
            let mut calls = usize::from(start.starts_with("Tool ·"));
            let mut claims = 0;
            while let Some(s) = messages.get(i) {
                if s.starts_with("› ")
                    || s.starts_with("Ergo\n")
                    || s.starts_with("Ergo ·")
                    || s.starts_with("Next · ")
                    || s.starts_with("Open · ")
                    || s.starts_with('⚠')
                    || (stage(s).is_some() && !s.starts_with("Tool ·"))
                {
                    break;
                }
                if s.starts_with("Tool ·") {
                    calls += 1;
                }
                if s.starts_with("L") && s.contains(" → ") {
                    claims += 1;
                }
                i += 1;
            }
            let mut title = label.to_string();
            if calls > 0 {
                title.push_str(&format!(
                    " · {calls} tool call{}",
                    if calls == 1 { "" } else { "s" }
                ));
            }
            if claims > 0 {
                title.push_str(&format!(
                    " · {claims} contract{}",
                    if claims == 1 { "" } else { "s" }
                ));
            }
            if let Some(last) = messages.get(i - 1) {
                if last.starts_with("×") {
                    title.push_str(" · failed");
                } else if last.starts_with("✓") {
                    title.push_str(" · passed");
                } else if last.starts_with("Streaming") {
                    title.push_str(&format!(
                        " · {} chars",
                        last.chars().count().saturating_sub(10)
                    ));
                }
            }
            title
        });
        out.push((first, i, title));
    }
    out
}

/// Underline a diagnostic's first line and return where it points in the Lean file.
fn diagnostic(line: &mut Line) -> Option<Hit> {
    let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    let (row, col, message) = crate::lean::position(text.strip_prefix(' ')?)?;
    let t = theme();
    let color = if message.starts_with("error") {
        t.bad
    } else {
        t.lean
    };
    // The first span is the margin.
    for span in line.spans.iter_mut().skip(1) {
        span.style = Style::new().fg(color).patch(span.style).underlined();
    }
    Some(Hit::Diagnostic(row.checked_sub(1)?, col))
}

impl Desk {
    pub(super) fn toggle_log(&mut self, i: usize) {
        if !self.expanded.insert(i) {
            self.expanded.remove(&i);
        }
        self.anchor = Some(i);
    }
    // @arch node: Draw the log, with clickable diagnostics
    pub(super) fn transcript(&mut self, f: &mut Frame, area: Rect, ds: &[Decl]) {
        if area.is_empty() {
            return;
        }
        let t = theme();
        let block = Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(t.dim())
            .title(Span::styled(
                match self.bottom {
                    2 => " ● CHECKS ",
                    3 => " ↗ INTENT LINKS ",
                    _ => "",
                },
                t.base().fg(t.neural).bold(),
            ));
        let block = if self.bottom < 2 || area.height < 5 {
            Block::default()
        } else {
            block
        };
        let mut inner = block.inner(area);
        f.render_widget(block, area);
        if self.bottom < 2 && inner.height >= 3 {
            f.render_widget(screen::brand(), Rect::new(inner.x, inner.y, inner.width, 1));
            inner.y += 1;
            inner.height -= 1;
        }
        if inner.is_empty() {
            return;
        }
        let messages = self.panel_messages(ds);
        let wrap = Wrap { trim: false };
        let mut lines = Vec::new();
        let mut rows = 0usize;
        let mut buttons = vec![];
        self.last_group = None;
        for (index, end, title) in groups(&messages) {
            let nested = title.is_some() && self.bottom < 2;
            if let Some(title) = title.filter(|_| self.bottom < 2) {
                let open = self.expanded.contains(&index);
                self.last_group = Some(index);
                let header = screen::summary(&title, open, inner.width.into());
                buttons.push((rows, Hit::Rollup(index)));
                rows += 1;
                lines.push(header);
                if !open {
                    continue;
                }
            }
            for msg in &messages[index..end] {
                let color = if msg.starts_with('›') {
                    t.math
                } else if msg.starts_with('×') || msg.ends_with("unknown") {
                    t.bad
                } else if msg.starts_with('✓') || msg.contains("compiled") {
                    t.good
                } else if msg.starts_with(['0', 'L', '⚠']) {
                    t.lean
                } else {
                    t.neural
                };
                if self.bottom == 3 || self.bottom == 2 {
                    if let Some(line) = msg
                        .strip_prefix('L')
                        .and_then(|s| s.split_whitespace().next())
                        .and_then(|s| s.parse::<usize>().ok())
                        .and_then(|n| n.checked_sub(1))
                    {
                        if ds.iter().any(|d| d.line == line) {
                            buttons.push((rows, Hit::Jump(line)));
                        }
                    }
                }
                let entry = if let Some(user) = msg.strip_prefix("› ") {
                    screen::user_message(user)
                } else if let Some(text) = msg
                    .strip_prefix("Ergo\n")
                    .or_else(|| msg.strip_prefix("Ergo · typing\n"))
                {
                    let (entry, folded) =
                        screen::reply(text, inner.width.into(), self.expanded.contains(&index));
                    if folded {
                        self.last_group = Some(index);
                        buttons.push((rows, Hit::Rollup(index)));
                    }
                    entry
                } else {
                    let mut entry = vec![Line::from(vec![
                        " ◆ ".fg(color),
                        Span::styled(
                            msg.lines().next().unwrap_or_default(),
                            t.base().fg(color).bold(),
                        ),
                    ])];
                    if let Some((_, tail)) = msg.split_once('\n') {
                        screen::answer(
                            &mut entry,
                            tail,
                            t,
                            usize::from(inner.width).saturating_sub(if nested { 3 } else { 0 }),
                        );
                    }
                    entry
                };
                // Positions in a rejected binding change refer to a file that was discarded.
                let checked = ["× Lean", "✓ Lean", "No new Lean errors"]
                    .iter()
                    .any(|s| msg.starts_with(s));
                for mut line in entry {
                    let hit = checked.then(|| diagnostic(&mut line)).flatten();
                    let wrapped = if nested {
                        screen::indent(vec![line], inner.width.into())
                    } else {
                        vec![line]
                    };
                    let height = Paragraph::new(wrapped.clone())
                        .wrap(wrap)
                        .line_count(inner.width);
                    if let Some(hit) = hit {
                        buttons.extend((rows..rows + height).map(|row| (row, hit)));
                    }
                    rows += height;
                    lines.extend(wrapped);
                }
            }
        }
        let end = rows
            .saturating_sub(inner.height as usize)
            .min(u16::MAX as usize) as u16;
        if self.scroll > 0 {
            self.scroll = self
                .scroll
                .saturating_add(end.saturating_sub(self.previous_end))
                .min(end);
        }
        self.previous_end = end;
        if let Some(index) = self.anchor.take() {
            if let Some((row, _)) = buttons
                .iter()
                .find(|(_, h)| matches!(h,Hit::Rollup(i) if *i==index))
            {
                self.scroll = end.saturating_sub((*row).min(65535) as u16);
            }
        }
        let top = end - self.scroll;
        for (row, hit) in buttons {
            if let Some(y) = row
                .checked_sub(top as usize)
                .filter(|&y| y < inner.height as usize)
            {
                self.hits
                    .push((Rect::new(inner.x, inner.y + y as u16, inner.width, 1), hit));
            }
        }
        f.render_widget(Paragraph::new(lines).wrap(wrap).scroll((top, 0)), inner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    fn screen(t: &Terminal<TestBackend>) -> String {
        t.backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect()
    }
    #[test]
    fn checks_distinguish_open_and_stale_from_checked() -> Result<()> {
        let mut d = Desk::default();
        let mut doc = Document::parse(include_bytes!("../../../examples/partial.spec.json"))?;
        doc.progress.record(&doc.lean, Some(true), vec![]);
        let mut snap = d.snapshot("");
        snap.doc = doc.clone();
        d.restore(snap, &doc);
        d.show_tab(2);
        let mut term = Terminal::new(TestBackend::new(132, 60))?;
        term.draw(|f| d.draw(f, &doc.declarations(), false))?;
        assert!(screen(&term).contains("Lean checked"));
        assert!(screen(&term).contains("Open · print_double"));
        assert!(d.hits.iter().any(|(_, hit)| matches!(hit, Hit::Jump(8))));
        d.editors[0].text.push('!');
        term.draw(|f| d.draw(f, &doc.declarations(), false))?;
        assert!(screen(&term).contains("Stale"));
        assert!(!screen(&term).contains("Lean checked"));
        Ok(())
    }
    #[test]
    fn compact_reply_preserves_project_context() -> Result<()> {
        let mut d = Desk::default();
        d.log("Ergo\nProof complete.\nDetails\nMore details\nFinal step");
        let before = d.snapshot("").context();
        let mut term = Terminal::new(TestBackend::new(90, 32))?;
        for open in [false, true, false] {
            term.draw(|f| d.draw(f, &[], false))?;
            let text = screen(&term);
            assert!(text.contains("Proof complete."));
            assert_eq!(text.contains("▸ Proof complete."), !open);
            assert_eq!(text.contains("Final step"), open);
            assert_eq!(d.snapshot("").context(), before);
            d.toggle_log(d.last_group.unwrap());
        }
        Ok(())
    }
    #[test]
    fn wrapped_click_reveals_tool_and_preserves_context() -> Result<()> {
        let mut d = Desk::default();
        d.log("long message ".repeat(15));
        d.log("01  Properties · ergo-1.0");
        d.log("Tool · z3\n(assert false)");
        d.log("✓ z3\nunsat");
        d.log("02  Synthesis + contracts");
        d.log("Candidate\nexample : True := trivial");
        let before = d.snapshot("").context();
        let mut t = Terminal::new(TestBackend::new(70, 32))?;
        for open in [false, true, false] {
            t.draw(|f| d.draw(f, &[], false))?;
            assert_eq!(screen(&t).contains("unsat"), open);
            if open {
                let rows = t
                    .backend()
                    .buffer()
                    .content
                    .chunks(70)
                    .map(|r| r.iter().map(|cell| cell.symbol()).collect::<String>())
                    .collect::<Vec<_>>();
                assert!(rows.iter().any(|s| s.starts_with("    ◆ 01  Properties")));
                assert!(rows.iter().any(|s| s.starts_with("    unsat")));
            }
            let r = d
                .hits
                .iter()
                .find(|(_, h)| matches!(h, Hit::Rollup(1)))
                .unwrap()
                .0;
            assert_eq!(
                t.backend().buffer()[(r.x + 1, r.y)].symbol(),
                if open { "▾" } else { "▸" }
            );
            d.mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: r.x + 2,
                row: r.y,
                modifiers: KeyModifiers::NONE,
            });
            assert_eq!(d.snapshot("").context(), before);
        }
        Ok(())
    }
    #[test]
    fn diagnostics_link_to_their_lean_position() -> Result<()> {
        let lean = "def a := 1\n\ntheorem b : a = 1 := by\n  skip\n  decide\n\ndef c := 2";
        let log = "× Lean failed\nLean failed\n5:2: error: failed to synthesize\n  Decidable p\n99:7: error: stale";
        for (nested, tab) in [(false, 0), (true, 0), (false, 2)] {
            let mut d = Desk::default();
            d.editors[1].set(lean);
            if nested {
                d.log("03  Lean · whole file");
                d.expanded.insert(0);
            }
            d.log(log);
            d.log("× Binding unchanged · Change adds Lean errors\n1:0: error: discarded");
            d.show_tab(tab);
            let ds = d.doc("").declarations();
            // Narrow enough to wrap the first error onto a second row.
            let mut t = Terminal::new(TestBackend::new(30, 50))?;
            t.draw(|f| d.draw(f, &ds, false))?;
            let links: Vec<_> = d
                .hits
                .iter()
                .filter_map(|&(r, h)| match h {
                    Hit::Diagnostic(line, col) => Some((r, line, col)),
                    _ => None,
                })
                .collect();
            assert!(links
                .iter()
                .all(|l| [(4, 2), (98, 7)].contains(&(l.1, l.2))));
            let first: Vec<_> = links.iter().filter(|l| l.1 == 4).collect();
            assert_eq!(first.len(), 2);
            let row: String = (0..30)
                .map(|x| t.backend().buffer()[(x, first[0].0.y)].symbol())
                .collect();
            assert!(row.contains("5:2: error"), "{row}");
            let stale = links.iter().find(|l| l.1 == 98).unwrap().0;
            for (r, cursor) in [
                (first[1].0, lean.find("decide").unwrap()),
                (stale, lean.rfind("def c").unwrap() + 7),
            ] {
                d.mouse(MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: r.x + 4,
                    row: r.y,
                    modifiers: KeyModifiers::NONE,
                });
                assert_eq!((d.focus, d.bottom, d.editors[1].cur), (1, 1, cursor));
                assert!(d.open.contains(&2));
            }
        }
        Ok(())
    }
    #[tokio::test]
    async fn streaming_updates_leave_the_editor_live() -> Result<()> {
        let mut d = Desk::default();
        let (tx, rx) = mpsc::unbounded_channel();
        let mut job = Work {
            base: 1,
            kind: Job::Chat,
            state: d.snapshot(""),
            log: vec![],
            partial: String::new(),
            rx,
            task: tokio::spawn(std::future::pending()),
        };
        tx.send(EventMsg::Delta("first ".into())).unwrap();
        assert!(job.poll().is_none());
        d.edit(KeyCode::Char('λ'), None);
        tx.send(EventMsg::Delta("second".into())).unwrap();
        assert!(job.poll().is_none());
        assert_eq!(job.partial, "first second");
        assert_eq!(d.editors[0].string(), "λ");
        assert!(d.logs.is_empty());
        Ok(())
    }
}
