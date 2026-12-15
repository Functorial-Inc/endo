use super::*;

fn stage(msg: &str) -> Option<&'static str> {
    if msg.starts_with("01  Properties") {
        Some("Identify properties")
    } else if msg.starts_with("02  Synthesis") {
        Some("Write Lean declarations")
    } else if msg.starts_with("03  Lean") {
        Some("Check Lean file")
    } else if msg.starts_with("Tool ·") {
        Some("Run verifier")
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
            let tools = messages[first..i]
                .iter()
                .filter_map(|line| line.strip_prefix("Tool · ")?.lines().next())
                .take(3)
                .collect::<Vec<_>>();
            if !tools.is_empty() {
                title.push_str(&format!(" ({})", tools.join(", ")));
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

impl Desk {
    pub(super) fn toggle_log(&mut self, i: usize) {
        if !self.expanded.insert(i) {
            self.expanded.remove(&i);
        }
        self.anchor = Some(i);
    }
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
                    2 => " ● LEAN DIAGNOSTICS ",
                    3 => " ↗ INTENT LINKS ",
                    _ => " ◆ AGENT  /  ergo-1.0 ",
                },
                t.base().fg(t.neural).bold(),
            ));
        let block = if area.height < 5 {
            Block::default()
        } else {
            block
        };
        let inner = block.inner(area);
        f.render_widget(block, area);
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
            if let Some(title) = title.filter(|_| self.bottom < 2) {
                let open = self.expanded.contains(&index);
                self.last_group = Some(index);
                let arrow = if open { "▾" } else { "▸" };
                let color = if title.ends_with("failed") {
                    t.bad
                } else if title.ends_with("passed") {
                    t.good
                } else {
                    t.neural
                };
                let mut text = format!(" {arrow} {title}");
                while text.width() > usize::from(inner.width) {
                    text.pop();
                }
                let header = Line::styled(text, t.base().fg(color).bold());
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
                } else if msg.starts_with('0') || msg.starts_with('L') {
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
                let mut entry = vec![Line::from(vec![
                    " ◆ ".fg(color),
                    Span::styled(
                        msg.lines().next().unwrap_or_default(),
                        t.base().fg(color).bold(),
                    ),
                ])];
                if let Some((_, tail)) = msg.split_once('\n') {
                    crate::tui::screen::answer(&mut entry, tail, t, inner.width as usize);
                }
                rows += Paragraph::new(entry.clone())
                    .wrap(wrap)
                    .line_count(inner.width);
                lines.extend(entry);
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
