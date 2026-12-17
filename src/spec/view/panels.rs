// @arch module ui: Show intent links, suggestions and the next open property in Checks
use super::*;

/// Break a sentence at the last space that fits.
fn split_line(text: &str, width: usize) -> (&str, &str) {
    let mut used = 0;
    let mut space = None;
    for (i, c) in text.char_indices() {
        used += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if c == ' ' {
            space = Some(i);
        }
        if used > width {
            let at = space.unwrap_or(i);
            return (&text[..at], text[at..].trim_start());
        }
    }
    (text, "")
}

impl Desk {
    // @arch node: Work out what to suggest for the text on screen
    /// The list holds still while a suggestion is picked, so ^U can walk through it.
    pub(super) fn refresh_suggestions(&mut self, ds: &[Decl]) {
        let doc = self.doc("");
        self.issues = doc.issues();
        if self.picked.is_some_and(|i| i < self.suggestions.len()) {
            return;
        }
        self.picked = None;
        let failure = Snapshot::last_failure(&self.logs)
            .filter(|_| self.checked == Some(false))
            .and_then(|output| impact::failures(&doc, output).into_iter().next())
            .map(|f| {
                let place = match (f["declaration"].as_str(), f["line"].as_u64()) {
                    (Some(name), Some(line)) => format!("{name} fails at L{line}"),
                    (_, Some(line)) => format!("Lean fails at L{line}"),
                    _ => "Lean fails".into(),
                };
                let message = f["message"].as_str().unwrap_or_default();
                let first = message
                    .trim_start_matches("error: ")
                    .lines()
                    .next()
                    .unwrap_or_default();
                (place, first.to_owned())
            });
        let e = &self.editors[0];
        let cursor = (self.drafting && self.focus == 0 && e.abbr().is_none()).then_some(e.cur);
        self.suggestions =
            suggest::advise(&doc, ds, &self.issues, failure, &self.proposals, cursor);
        let mut hidden = false;
        self.suggestions.retain(|s| match s.tree {
            Tree::Parent(_) => {
                hidden = self.collapsed.contains(&s.term);
                true
            }
            Tree::Child => !hidden,
            Tree::Alone => true,
        });
    }
    pub(super) fn parent(&self, index: usize) -> bool {
        self.suggestions
            .get(index)
            .is_some_and(|s| matches!(s.tree, Tree::Parent(_)))
    }
    // @arch node: Fold or unfold the wordings under a phrase, and go to the phrase
    pub(super) fn toggle_branch(&mut self, index: usize) {
        let Some(s) = self.suggestions.get(index).cloned() else {
            return;
        };
        if !self.collapsed.remove(&s.term) {
            self.collapsed.insert(s.term);
        }
        self.picked = None;
        self.drafting = false;
        self.select(0, s.span.start);
    }
    // @arch node: Go from the status or a Lean note to the phrase and its wordings
    pub(super) fn show_issue(&mut self, index: usize) {
        let Some(issue) = self.issues.get(index).cloned() else {
            return;
        };
        let act = if issue.blocked {
            Act::Blocked
        } else {
            Act::Answer
        };
        let row = self
            .suggestions
            .iter()
            .position(|s| s.act == act && s.span == issue.span);
        if let Some(i) = row {
            self.pick(i);
            self.suggestion_start = i;
        } else {
            self.select(0, issue.span.start);
        }
    }
    /// Is this character part of something to bind, answer or reword?
    pub(super) fn marked(&self, at: usize) -> bool {
        self.suggestions.iter().any(|s| s.span.contains(&at))
    }
    pub(super) fn writes(&self, index: usize) -> bool {
        self.suggestions
            .get(index)
            .is_some_and(|s| matches!(s.act, Act::Write(..) | Act::Line(_)))
    }
    /// The picked suggestion, if Tab would write it.
    pub(super) fn offered(&self) -> Option<usize> {
        self.picked.filter(|&i| self.focus == 0 && self.writes(i))
    }
    /// The text of the line the Intent cursor is on, after its indent and bullet.
    fn intent_line(&self) -> std::ops::Range<usize> {
        let e = &self.editors[0];
        let start = e.text[..e.cur]
            .iter()
            .rposition(|&c| c == '\n')
            .map_or(0, |i| i + 1);
        let end = e.text[e.cur..]
            .iter()
            .position(|&c| c == '\n')
            .map_or(e.text.len(), |i| e.cur + i);
        let line: String = e.text[start..end].iter().collect();
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let mark = suggest::bullet(&line).map_or(0, |b| b.chars().count());
        start + indent + mark..end
    }
    // @arch node: Write a suggestion into the intent. The session records it as one revision
    pub(super) fn accept(&mut self, index: usize) {
        let Some(s) = self.suggestions.get(index).cloned() else {
            return;
        };
        self.editors[0].finish_abbr();
        let proposal = matches!(s.act, Act::Write(..));
        let (range, text) = match s.act {
            Act::Write(range, text) => (range, text),
            Act::Line(text) => (self.intent_line(), text.to_owned()),
            _ => return,
        };
        let e = &mut self.editors[0];
        if range.end > e.text.len() {
            return;
        }
        e.cur = range.start + text.chars().count();
        e.text.splice(range.clone(), text.chars());
        self.focus = 0;
        self.manual[0] = false;
        self.picked = None;
        self.notice = if proposal {
            "Accepted · ^R refines it · ^Z undoes it".into()
        } else {
            "Accepted · ^Z undoes it".into()
        };
        if proposal {
            let spec: String = self.doc("").spec;
            self.proposals
                .retain(|p| p.reason != s.question || p.new.trim() != text.trim());
            self.proposals.retain(|p| p.range(&spec).is_some());
            // The agent reads this with the next question.
            self.log(format!("✓ Accepted proposal · {}", s.term));
        }
    }
    /// Drop the picked proposal. False if none is picked.
    pub(super) fn dismiss(&mut self) -> bool {
        let Some(s) = self.picked.and_then(|i| self.suggestions.get(i)).cloned() else {
            return false;
        };
        let Act::Write(_, text) = &s.act else {
            return false;
        };
        self.proposals
            .retain(|p| p.reason != s.question || p.new.trim() != text.trim());
        if s.question.is_empty() && self.progress.drop_wordings(|w| w == text) {
            self.dirty = true;
        }
        self.picked = None;
        self.log(format!("× Dismissed proposal · {}", s.term));
        self.notice = "Dismissed".into();
        true
    }
    pub(super) fn pick(&mut self, index: usize) {
        let Some(s) = self.suggestions.get(index).cloned() else {
            return;
        };
        // Take back a command that the previous pick put in the input.
        if let Some(Act::Command(c)) = self.picked.map(|i| &self.suggestions[i].act) {
            if self.editors[2].string() == *c {
                self.editors[2].take();
            }
        }
        self.picked = Some(index);
        self.drafting = false;
        if let Act::Command(command) = s.act {
            self.show_tab(0);
            self.focus = 2;
            self.manual[2] = false;
            if self.editors[2].is_empty() {
                self.editors[2].set(command);
            }
            return;
        }
        if matches!(s.act, Act::Line(_)) {
            // The cursor says which line to replace, so it stays.
            self.focus = 0;
            self.manual[0] = false;
        } else {
            self.select(0, s.span.start);
        }
        self.notice = match s.act {
            Act::Bind => "Choose a Lean declaration · ^K bind",
            Act::Write(..) => "Tab accepts · ^U next",
            Act::Line(_) => "Tab replaces this line · ^U next",
            Act::Blocked | Act::Choose => "^U next wording · Tab folds",
            _ => "Answer in the intent · ^U next",
        }
        .into();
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
            if let Some(i) = self
                .suggestions
                .iter()
                .position(|s| s.act == Act::Bind && s.span.contains(&pos))
            {
                self.pick(i);
            }
        }
        if self.focus != 1 {
            self.notice = "Select a term · move to Lean · ^K bind".into();
            return;
        }
        let Some(s) = self
            .picked
            .and_then(|i| self.suggestions.get(i))
            .filter(|s| s.act == Act::Bind)
        else {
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
            // An empty intent always has ideas, so here something is written already.
            f.render_widget(
                Paragraph::new(" Nothing to add · /suggest asks the agent")
                    .style(t.dim())
                    .wrap(Wrap { trim: false }),
                inner,
            );
            return;
        }
        let stride = if inner.height >= 6 && inner.width < 50 {
            2
        } else {
            1
        };
        let mut rows = vec![];
        for (i, s) in self.suggestions.iter().enumerate() {
            let active = Some(i) == self.picked;
            let mark = match s.act {
                Act::Blocked => "⊘",
                Act::Choose => "✦",
                Act::Answer if s.tree != Tree::Alone => "?",
                _ if active => "▸",
                Act::Bind => "◇",
                Act::Write(..) | Act::Line(_) => "✦",
                Act::Answer => "?",
                Act::Command(_) => "×",
            };
            let color = match s.act {
                Act::Command(_) if s.tree == Tree::Child => t.neural,
                Act::Command(_) | Act::Blocked => t.bad,
                Act::Write(..) | Act::Choose => t.neural,
                _ => t.math,
            };
            let style = if active {
                t.base().bg(t.panel)
            } else {
                t.base()
            };
            let last = self
                .suggestions
                .get(i + 1)
                .is_none_or(|next| next.tree != Tree::Child);
            // What stands before the first line and the second.
            let (lead, under) = match s.tree {
                Tree::Alone => (format!(" {mark} "), "   "),
                Tree::Parent(_) if last => (format!(" ▸ {mark} "), "     "),
                Tree::Parent(_) => (format!(" ▾ {mark} "), " │   "),
                Tree::Child if last => (" ╰─ ".into(), "    "),
                Tree::Child => (" ├─ ".into(), " │  "),
            };
            let rail = if s.tree == Tree::Child {
                style.fg(t.muted)
            } else {
                style.fg(color)
            };
            let room = usize::from(inner.width).saturating_sub(under.width());
            let mut line = Line::from(vec![
                Span::styled(lead, rail),
                Span::styled(&s.term, style.fg(color).bold()),
            ]);
            if let Tree::Parent(n) = s.tree {
                line.push_span(Span::styled(format!(" ({n})"), style.fg(t.muted)));
            }
            let mut lines = Vec::new();
            if matches!(s.act, Act::Write(..)) {
                // A click writes all of it, so all of it can be read.
                let (head, mut rest) = split_line(&s.term, room);
                line.spans[1] = Span::styled(head, style.fg(color).bold());
                let used = line.width() + 2;
                if rest.is_empty() && used < usize::from(inner.width) {
                    line.push_span(Span::styled(format!("  {}", s.question), style.fg(t.muted)));
                }
                lines.push(line);
                while !rest.is_empty() && room > 1 {
                    let (next, after) = split_line(rest, room);
                    lines.push(Line::from(vec![
                        Span::styled(under, rail),
                        Span::styled(next, style.fg(color).bold()),
                    ]));
                    rest = after;
                }
            } else if stride == 1 {
                line.push_span(Span::styled(format!("  {}", s.question), style.fg(t.muted)));
                lines.push(line);
            } else if matches!(s.act, Act::Line(_)) {
                // The sentence is what will be written, so it gets both lines.
                let (head, tail) = split_line(&s.term, room);
                line.spans[1] = Span::styled(head, style.fg(color).bold());
                lines.push(line);
                if !tail.is_empty() {
                    lines.push(Line::from(vec![
                        Span::styled(under, rail),
                        Span::styled(tail, style.fg(color).bold()),
                    ]));
                }
            } else {
                lines.push(line);
                lines.push(Line::from(vec![
                    Span::styled(under, rail),
                    Span::styled(&s.question, style.fg(t.muted)),
                ]));
            }
            rows.push((i, style, lines));
        }
        // Scroll no further than it takes to show the last row.
        let mut room = usize::from(inner.height);
        let fits = rows.iter().rev().take_while(|(_, _, lines)| {
            let fit = lines.len() <= room;
            room = room.saturating_sub(lines.len());
            fit
        });
        let start = self.suggestion_start.min(rows.len() - fits.count().max(1));
        self.suggestion_start = start;
        let mut y = inner.y;
        for (i, style, lines) in rows.into_iter().skip(start) {
            let height = (lines.len() as u16).min(inner.bottom() - y);
            if height == 0 {
                break;
            }
            let r = Rect::new(inner.x, y, inner.width, height);
            y += height;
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

#[cfg(test)]
mod suggestions {
    use super::*;
    use ratatui::backend::TestBackend;

    fn draw(d: &mut Desk) -> Result<String> {
        let mut t = Terminal::new(TestBackend::new(120, 32))?;
        let ds = d.doc("").declarations();
        t.draw(|f| d.draw(f, &ds, false))?;
        let cells = &t.backend().buffer().content;
        Ok(cells.iter().map(|c| c.symbol()).collect())
    }

    #[test]
    fn typing_completes_nothing_and_a_click_replaces_the_line() -> Result<()> {
        let mut d = Desk::default();
        d.editors[0].set("- Reverse a l\nKeep this.");
        d.editors[0].cur = 13;
        d.drafting = true;
        // Only the box shows the sentence, and Tab still goes to Lean.
        assert_eq!(draw(&mut d)?.matches("Reverse a list.").count(), 1);
        assert!(d.offered().is_none());
        d.tab(&[]);
        assert_eq!(d.focus, 1);
        assert!(d.editors[0].string().contains("- Reverse a l\n"));
        d.focus = 0;
        draw(&mut d)?;
        let i = d
            .suggestions
            .iter()
            .position(|s| s.term == "Reverse a list.")
            .unwrap();
        let (r, _) = *d
            .hits
            .iter()
            .find(|(_, h)| matches!(h, Hit::Suggestion(j) if *j == i))
            .unwrap();
        d.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: r.x + 4,
            row: r.y,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(d.editors[0].string(), "- Reverse a list.\nKeep this.");
        assert_eq!((d.focus, d.picked), (0, None));
        // Ctrl+U and Tab do the same, on the line the cursor is on.
        d.editors[0].set("λ x");
        draw(&mut d)?;
        d.suggestions = vec![Advice {
            span: 0..0,
            term: "Sort it.".into(),
            question: String::new(),
            act: Act::Line("Sort it."),
            tree: Tree::Alone,
        }];
        d.pick(0);
        assert_eq!(d.editors[0].string(), "λ x");
        d.tab(&[]);
        assert_eq!(d.editors[0].string(), "Sort it.");
        Ok(())
    }

    #[test]
    fn a_proposal_is_shown_then_accepted_or_dismissed() -> Result<()> {
        let offer = |old: &str, new: &str, reason: &str| Proposal {
            old: old.into(),
            new: new.into(),
            reason: reason.into(),
        };
        let mut d = Desk::default();
        d.editors[0].set("Return 0 always");
        d.proposals = vec![
            offer("always", "for every input", "Scope is unclear"),
            offer("", "Errors return 2.", "Errors are missing"),
        ];
        assert!(draw(&mut d)?.contains("for every input"));
        d.pick(0);
        assert!(draw(&mut d)?.contains("Tab accepts · ^X dismisses · Scope is unclear"));
        assert_eq!(d.editors[0].string(), "Return 0 always");
        d.hit(Hit::Suggestion(0));
        assert_eq!(d.editors[0].string(), "Return 0 for every input");
        assert!(d.snapshot("").context().contains("Accepted proposal"));
        draw(&mut d)?;
        d.pick(0);
        assert!(d.dismiss() && d.proposals.is_empty() && !d.dismiss());
        Ok(())
    }

    fn blocked() -> Desk {
        let mut d = Desk::default();
        d.editors[0].set("An app that always passes audit.");
        d.editors[1].set("def ok := 1\ndef demo :=\n  let bad := 40\n  bad");
        let spec = d.editors[0].string();
        d.progress = progress::Progress::propose(
            &spec,
            r#"[{"phrase":"passes audit","property":"p","question":"Which checklist?"},
                {"phrase":"always passes audit","property":"q","theorem":"passes"}]"#,
        )
        .unwrap();
        let goal = d.progress.goals[1].clone();
        let lean = d.editors[1].string();
        d.progress.block(
            &goal,
            &lean,
            "No checklist is defined.\nREWORD balances\nREWORD adds up\nSEE let bad := 40\nSHOWS credits miss 10",
        );
        d.checked = Some(true);
        d
    }
    fn click(d: &mut Desk, what: impl Fn(&Hit) -> bool) {
        let (r, _) = *d.hits.iter().find(|(_, h)| what(h)).unwrap();
        d.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: r.x,
            row: r.y,
            modifiers: KeyModifiers::NONE,
        });
    }

    #[test]
    fn a_blocker_is_a_tree_that_a_click_folds_and_resolves() -> Result<()> {
        let mut d = blocked();
        let s = draw(&mut d)?;
        for part in [
            "Lean passed  ⊘ 1 blocked  ? 1 question",
            "▾ ⊘ always passes audit (2)",
            "├─ balances",
            "╰─ adds up",
        ] {
            assert!(s.contains(part), "{part}\n{s}");
        }
        // The status leads to the phrase, and the line below it says why.
        click(&mut d, |h| matches!(h, Hit::Issue(0)));
        assert_eq!((d.focus, d.editors[0].cur), (0, 12));
        assert!(draw(&mut d)?.contains("⊘ always passes audit · No checklist is defined."));
        d.picked = None;
        assert!(draw(&mut d)?.contains("⊘ always passes audit · No checklist is defined."));
        click(&mut d, |h| matches!(h, Hit::Suggestion(0)));
        let s = draw(&mut d)?;
        assert!(s.contains("▸ ⊘ always passes audit (2)") && !s.contains("adds up"));
        // The keyboard unfolds it too, and keeps its place.
        d.pick(0);
        d.tab(&[]);
        assert_eq!(
            (d.picked, d.suggestions[1].term.as_str()),
            (Some(0), "balances")
        );
        d.pick(1);
        assert!(d.dismiss() && d.dirty);
        let s = draw(&mut d)?;
        assert!(s.contains("(1)") && !s.contains("├─ balances"));
        click(&mut d, |h| matches!(h, Hit::Suggestion(1)));
        assert_eq!(d.editors[0].string(), "An app that adds up.");
        Ok(())
    }

    #[test]
    fn a_long_wording_is_shown_in_full_and_the_last_row_can_be_reached() -> Result<()> {
        let mut d = blocked();
        let long = "has equal debits and credits in every entry that it accepts from a user";
        let goal = d.progress.goals[1].clone();
        let reply = format!("No checklist.\nREWORD {long}\nREWORD {long} today\nREWORD adds up");
        d.progress.block(&goal, "", &reply);
        let s = draw(&mut d)?;
        for part in ["├─ has equal debits", "│  every entry that it accepts"] {
            assert!(s.contains(part), "{part}\n{s}");
        }
        d.suggestion_start = 99;
        assert!(draw(&mut d)?.contains("Over which inputs"));
        assert!(d.suggestion_start < d.suggestions.len());
        Ok(())
    }

    #[test]
    fn evidence_stands_beside_its_lean_line_and_is_not_in_the_file() -> Result<()> {
        let mut d = blocked();
        d.show_tab(1);
        d.editors[1].cur = 0;
        let lean = d.editors[1].string();
        // The declaration is folded, so its first line carries the note.
        let s = draw(&mut d)?;
        assert!(s.contains("def demo :=  ⊘ credits miss 10"), "{s}");
        d.open.insert(1);
        let s = draw(&mut d)?;
        assert!(s.contains("let bad := 40  ⊘ credits miss 10"), "{s}");
        assert_eq!(s.matches("credits miss 10").count(), 1);
        assert_eq!(d.editors[1].string(), lean);
        d.hits.retain(|(r, _)| r.y > 2);
        click(&mut d, |h| matches!(h, Hit::Issue(0)));
        assert_eq!((d.focus, d.editors[0].cur), (0, 12));
        Ok(())
    }

    #[test]
    fn a_failure_leads_to_the_agent() -> Result<()> {
        let mut d = Desk {
            checked: Some(false),
            ..Default::default()
        };
        d.editors[0].set("double");
        d.editors[1].set("theorem t : 1 = 2 := rfl");
        d.log("× Lean failed\nLean failed\n1:21: error: type mismatch");
        assert!(draw(&mut d)?.contains("t fails at L1"));
        d.pick(0);
        assert_eq!((d.focus, d.editors[2].string().as_str()), (2, "/fix"));
        Ok(())
    }
}
