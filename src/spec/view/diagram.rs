// @arch module ui: Show live stages, recovery actions and formatted obligations over the editor
use super::*;
use Stage::*;

#[derive(Default)]
pub(super) struct Diagram {
    offset: u16,
    run_error: Option<String>,
}

impl Diagram {
    fn executable(doc: &Document) -> Option<&native::Receipt> {
        let flow = doc.workflow.as_ref()?;
        let receipt = flow.output.as_ref()?;
        (receipt.binary && flow.error.is_none() && flow.snapshot == doc.fingerprint())
            .then_some(receipt)
    }

    // @arch node: Lend the terminal to the built app and an interactive shell until the user exits
    // @arch external build-shell: Build shell · Interactive shell in the selected native build directory
    // @arch io build-shell: Runs ./app with inherited terminal input and output, then opens the user's shell
    pub(super) fn run_binary(
        &mut self,
        terminal: &mut ratatui::DefaultTerminal,
        doc: &Document,
        path: &Path,
    ) -> Result<()> {
        use ratatui::crossterm::terminal::{enable_raw_mode, EnterAlternateScreen};
        let Some(receipt) = Self::executable(doc) else {
            return Ok(());
        };
        self.offset = 0;
        self.run_error = None;
        let dir = match receipt.verified_directory(path, &doc.fingerprint()) {
            Ok(dir) => dir,
            Err(e) => {
                self.run_error = Some(clean(&format!("× Cannot run · {e:#}. Rebuild with B.")));
                return Ok(());
            }
        };
        execute!(io::stdout(), DisableBracketedPaste, DisableMouseCapture)?;
        terminal.show_cursor()?;
        ratatui::try_restore()?;
        // Monitor mode gives the app and shell foreground job control. Keep paths out of shell syntax.
        let result = std::process::Command::new("/bin/sh")
            .current_dir(dir)
            .args([
                "-m",
                "-c",
                r#"printf '$ ./app\n'
./app
printf '\n./app exited with status %s. Type exit to return to Endo.\n' "$?"
"${SHELL:-/bin/sh}" -i
exit 0"#,
            ])
            .status();
        enable_raw_mode()?;
        execute!(
            io::stdout(),
            EnterAlternateScreen,
            EnableMouseCapture,
            EnableBracketedPaste
        )?;
        terminal.resize(terminal.size()?.into())?;
        if let Err(e) = result {
            self.run_error = Some(clean(&format!("× Cannot start shell · {e}")));
        }
        Ok(())
    }

    // @arch node: Keep the active operation visible while scrolling evidence in the workflow modal
    fn draw(
        &mut self,
        f: &mut Frame,
        area: Rect,
        doc: &Document,
        path: &Path,
        job: Option<&Work>,
        logs: &[String],
    ) {
        let live = job.and_then(|j| j.flow.as_ref());
        let stored = doc.workflow.as_ref();
        let stale = stored.is_some_and(|w| w.snapshot != doc.fingerprint());
        let flow = live.or(stored.filter(|_| !stale));
        let error = flow.and_then(|w| w.error.as_deref());
        let route = doc.route();
        let last = flow.and_then(|w| w.stages.last()).copied();
        let recovery = error.is_some() && last != Some(route);
        let active = if live.is_some() {
            last
        } else if error.is_some() || flow.is_none() || !doc.progress.matches(&doc.spec) {
            Some(route)
        } else {
            last
        };
        let t = theme();
        let node = |stage: Stage, title: &str| {
            let label = format!("[ {title} ]");
            if active == Some(stage) {
                label
                    .bg(if error.is_some() && !recovery {
                        t.bad
                    } else {
                        t.pending
                    })
                    .fg(t.on_pending)
                    .bold()
            } else if error.is_some() && last == Some(stage) {
                label.fg(t.bad).bold()
            } else if flow.is_some_and(|w| w.stages.contains(&stage)) {
                label.fg(t.neural).bold()
            } else {
                label.fg(t.muted)
            }
        };
        let status = if live.is_some() {
            "Running"
        } else if stale {
            "Stale · source, intent or environment changed"
        } else if error.is_some() {
            "Needs attention"
        } else if flow.is_some() {
            "Review"
        } else {
            "Ready"
        };

        let mut lines = vec![Line::from(vec![
            " Stage   ".bold(),
            status
                .fg(if error.is_some() { t.bad } else { t.neural })
                .bold(),
        ])];
        if let Some(failed) = last.filter(|_| recovery) {
            lines.push(
                Line::from(format!(
                    " {} ↩ {} · Enter to {}",
                    failed.title(),
                    route.title(),
                    doc.action().label()
                ))
                .fg(t.lean),
            );
        }
        if (area.width >= 108 && area.height >= 14) || (area.width >= 62 && area.height >= 21) {
            lines.push(Line::from(" Partial co-specification").bold());
            lines.push(Line::from(vec![
                "               ╭─→ ".into(),
                node(Properties, "Properties"),
                " ──╮".into(),
            ]));
            lines.push(Line::from(vec![
                " ".into(),
                node(Prepare, "Intent"),
                " ───┤                    ├─→ ".into(),
                node(Bindings, "Bindings"),
            ]));
            lines.push(Line::from(vec![
                "               ╰─→ ".into(),
                if doc.rust().is_some() {
                    node(Translate, "Rust → Lean")
                } else {
                    node(
                        if active == Some(Inspect) {
                            Inspect
                        } else {
                            Synthesis
                        },
                        "Lean source",
                    )
                },
                " ─╯".into(),
            ]));
            lines.push(Line::from(vec![
                "                                     ╰─→ ".into(),
                node(Preflight, "Check program"),
            ]));
            lines.push(Line::from(" Verification · one open property per refinement").bold());
            lines.push(Line::from(vec![
                " ".into(),
                node(Proof, "Proof"),
                " ─→ ".into(),
                node(Lean, "Check file"),
                " ─→ ".into(),
                node(Review, "Developer review"),
            ]));
            lines.push(Line::from(vec![
                "                     ╰─ on failure → ".into(),
                node(Isolate, "Isolate claims"),
            ]));
            let mut local = vec![" Local   ".into(), node(Audit, "Audit"), " ─→ ".into()];
            if doc.rust().is_none() {
                local.extend([node(Lower, "Lower to C"), " ─→ ".into()]);
            }
            local.push(node(Build, "Build binary"));
            lines.push(Line::from(local));
        } else if let Some(stage) = active {
            lines.push(Line::from(node(stage, stage.title())));
        }
        let [head, body] = if area.width >= 108 && area.height >= 14 {
            Layout::horizontal([Constraint::Length(64), Constraint::Fill(1)]).areas(area)
        } else {
            Layout::vertical([Constraint::Length(lines.len() as u16), Constraint::Fill(1)])
                .areas(area)
        };
        f.render_widget(Paragraph::new(lines).style(t.base()), head);
        let mut details: Vec<Line> = vec![];
        let width = body.width.saturating_sub(2) as usize;
        if let Some(j) = job {
            let msg = j
                .log
                .last()
                .and_then(|m| m.lines().next())
                .unwrap_or("Preparing…");
            details.push(clean(msg).fg(t.lean).into());
        } else if let Some(err) = error {
            let message = native::diagnostic(err).unwrap_or_else(|| clean(err));
            for line in message.lines() {
                details.push(format!("× {line}").fg(t.bad).into());
            }
            if doc.action() == Action::Repair {
                details.push(
                    "Enter opens Agent with the current diagnostics."
                        .fg(t.lean)
                        .into(),
                );
            }
        }
        if let Some(msg) = &self.run_error {
            details.push(msg.clone().fg(t.bad).into());
        }
        if let Some(msg) = logs.last().filter(|s| s.starts_with("× Artifacts")) {
            details.push(clean(msg).fg(t.bad).into());
        }
        if live.is_none() && flow.and_then(|w| w.pending).is_some() {
            details.push(
                format!("Next · {} · Enter", doc.action().label())
                    .fg(t.lean)
                    .bold()
                    .into(),
            );
        }
        if let Some(w) = flow {
            let steps = w
                .stages
                .iter()
                .map(|s| s.title())
                .collect::<Vec<_>>()
                .join(" → ");
            details.push(format!("This round · {steps}").fg(t.muted).into());
            if let Some(output) = &w.output {
                details.push(
                    format!(
                        "Local Lean audit · {} linked theorems · {} open",
                        output.linked_theorems.len(),
                        doc.progress
                            .goals
                            .len()
                            .saturating_sub(output.linked_theorems.len())
                    )
                    .fg(t.good)
                    .into(),
                );
                details.push(clean(&output.product(path).display().to_string()).into());
            }
        }
        if live.is_none()
            && flow.is_none_or(|w| w.output.is_none() && w.pending.is_none() && w.error.is_none())
        {
            details.push(clean(&doc.next_step()).fg(t.lean).into());
        }
        if let Some(review) = doc
            .progress
            .inspection(&doc.lean)
            .filter(|_| doc.progress.matches(&doc.spec))
        {
            details.push(Line::default());
            details.push("Source and bindings".bold().fg(t.neural).into());
            screen::answer(&mut details, &clean(review), t, width, false);
        }
        for row in doc.rows() {
            use progress::State;
            let local = flow
                .and_then(|w| w.output.as_ref())
                .is_some_and(|o| o.linked_theorems.contains(&row.goal.theorem));
            let color = match row.state {
                _ if local => t.good,
                State::Checked => t.good,
                State::Blocked | State::Review => t.bad,
                State::Stale => t.muted,
                _ => t.lean,
            };
            let (label, name) = if local {
                ("Local Lean".to_string(), row.goal.theorem.as_str())
            } else {
                (row.label(), row.detail())
            };
            details.push(Line::default());
            let mut heading =
                Line::from(vec![format!(" {label} ").bg(color).fg(t.on_pending).bold()]);
            if row.blocker.is_none() && !row.goal.theorem.is_empty() {
                heading.push_span(format!(" {}", clean(name)).fg(t.neural).bold());
                details.push(heading);
            } else {
                details.push(heading);
                screen::answer(&mut details, &clean(name), t, width, false);
            }
            details.push(
                format!("“{}”", clean(&row.goal.phrase))
                    .fg(t.math)
                    .italic()
                    .into(),
            );
            screen::answer(&mut details, &clean(&row.goal.property), t, width, false);
        }
        if let Some(w) = flow {
            for c in &w.claims {
                details.push(
                    clean(&format!(
                        "L{} · {} · {}",
                        c.line.saturating_add(1),
                        c.name,
                        c.status
                    ))
                    .fg(t.muted)
                    .into(),
                );
            }
            if !w.diagnostics.is_empty() {
                details.push("Lean diagnostics".fg(t.lean).bold().into());
                details.extend(
                    clean(&w.diagnostics)
                        .lines()
                        .map(|s| Line::raw(s.to_owned())),
                );
            }
        }
        details.push(Line::default());
        details.push("Artifact directory on save".fg(t.neural).bold().into());
        details.push(
            clean(
                &artifacts::root(path)
                    .join(doc.revision().unwrap_or_default())
                    .display()
                    .to_string(),
            )
            .into(),
        );
        let para = Paragraph::new(Text::from(details))
            .style(t.base())
            .block(
                Block::bordered()
                    .border_style(t.dim())
                    .title(format!(" Obligations · {} ", doc.progress.goals.len())),
            )
            .wrap(Wrap { trim: false });
        self.offset = self.offset.min(
            para.line_count(body.width)
                .saturating_sub(body.height as usize)
                .min(u16::MAX as usize) as u16,
        );
        f.render_widget(para.scroll((self.offset, 0)), body);
    }
}

impl Desk {
    pub(super) fn workflow_modal(
        &mut self,
        f: &mut Frame,
        doc: &Document,
        path: &Path,
        job: Option<&Work>,
    ) {
        let [mut area, buttons] = self.modal_frame(f, " ◇  SPECIFICATION WORKFLOW ");
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        let next = format!(" Enter {} ", doc.action().label());
        let mut actions = vec![
            (next.as_str(), key(KeyCode::Enter)),
            (" Esc Close ", key(KeyCode::Esc)),
            (" ↑ ", key(KeyCode::Up)),
            (" ↓ ", key(KeyCode::Down)),
            (" R Refine ", key(KeyCode::Char('r'))),
            (" D Check ", key(KeyCode::Char('d'))),
            (" J Agent ", key(KeyCode::Char('j'))),
            (" L Lower to C ", key(KeyCode::Char('l'))),
            (" B Build ", key(KeyCode::Char('b'))),
            (" I Intent ", key(KeyCode::Char('i'))),
            (" S Source ", key(KeyCode::Char('s'))),
            (" K Links ", key(KeyCode::Char('k'))),
            (" P Reinspect ", key(KeyCode::Char('p'))),
        ];
        if doc.rust().is_some() {
            actions.retain(|(label, _)| !label.contains("Lower"));
        }
        if job.is_none() && Diagram::executable(doc).is_some() {
            actions.insert(0, (" X Run in shell ", key(KeyCode::Char('x'))));
        }
        let visible = if job.is_some() {
            &actions[1..4]
        } else {
            &actions[..]
        };
        let total: usize = visible.iter().map(|(s, _)| s.width()).sum();
        if job.is_none() && total > buttons.width as usize && area.height >= 9 {
            area.height -= 1;
            self.buttons(
                f,
                Rect {
                    y: area.bottom(),
                    ..buttons
                },
                &actions[..7],
            );
            self.buttons(f, buttons, &actions[7..]);
        } else {
            self.buttons(f, buttons, visible);
        }
        self.diagram
            .as_mut()
            .unwrap()
            .draw(f, area, doc, path, job, &self.logs);
    }
    // @arch node: Follow the suggested transition or select another operation without leaving the workflow
    pub(super) fn workflow_key(
        &mut self,
        key: KeyEvent,
        doc: &Document,
        path: &Path,
    ) -> Option<Job> {
        if key.kind != KeyEventKind::Press {
            return None;
        }
        let action = match key.code {
            KeyCode::Enter => doc.action(),
            KeyCode::Char('r') => Action::Refine,
            KeyCode::Char('d') => Action::Check,
            KeyCode::Char('j') => Action::Repair,
            KeyCode::Char('k') => Action::Bindings,
            KeyCode::Char('i') => Action::Intent,
            KeyCode::Char('s') if key.modifiers.is_empty() => {
                self.diagram = None;
                self.show_tab(1);
                return None;
            }
            KeyCode::Char('p') if key.modifiers.is_empty() => return Some(Job::Reinspect),
            KeyCode::Char('l') if key.modifiers.is_empty() => Action::Lower,
            KeyCode::Char('b') if key.modifiers.is_empty() => Action::Build,
            _ => {
                self.diagram_event(Event::Key(key));
                return None;
            }
        };
        let tab = match action {
            Action::Refine => return Some(Job::Generate),
            Action::Check => return Some(Job::Check),
            Action::Lower => return Some(Job::Build(path.to_owned(), native::Target::C)),
            Action::Build => return Some(Job::Build(path.to_owned(), native::Target::Binary)),
            Action::Repair => 0,
            Action::Bindings => 3,
            Action::Review => 2,
            Action::Intent => {
                self.diagram = None;
                self.focus = 0;
                self.manual[0] = false;
                return None;
            }
        };
        self.diagram = None;
        self.show_tab(tab);
        if tab == 0 {
            self.focus = 2;
            self.manual[2] = false;
            if self.editors[2].is_empty() {
                self.editors[2].set("/fix");
            }
        }
        None
    }

    pub(super) fn diagram_event(&mut self, event: Event) {
        let ui = self.diagram.as_mut().unwrap();
        let delta = match event {
            Event::Mouse(m) => match m.kind {
                MouseEventKind::Down(MouseButton::Left)
                    if !self.modal.contains((m.column, m.row).into()) =>
                {
                    self.diagram = None;
                    return;
                }
                MouseEventKind::ScrollUp => -3,
                MouseEventKind::ScrollDown => 3,
                _ => 0,
            },
            Event::Key(k) if k.kind != KeyEventKind::Release => match k.code {
                KeyCode::Esc | KeyCode::Char('v')
                    if k.code == KeyCode::Esc || k.modifiers.contains(KeyModifiers::CONTROL) =>
                {
                    self.diagram = None;
                    return;
                }
                KeyCode::Up => -1,
                KeyCode::Down => 1,
                KeyCode::PageUp => -12,
                KeyCode::PageDown => 12,
                KeyCode::Home => {
                    ui.offset = 0;
                    return;
                }
                KeyCode::End => {
                    ui.offset = u16::MAX;
                    return;
                }
                _ => 0,
            },
            _ => 0,
        };
        ui.offset = ui.offset.saturating_add_signed(delta);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    #[test]
    fn run_requires_a_current_successful_binary_and_intact_files() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("demo.spec.json");
        let mut doc = Document::default();
        doc.sync();
        let snapshot = doc.fingerprint();
        let manifest = serde_json::to_vec(&json!({
            "snapshot": snapshot, "binary_sha256": artifacts::hash("original")
        }))?;
        let receipt = native::Receipt {
            directory: "native-test".into(),
            linked_theorems: vec![],
            binary: true,
            manifest_sha256: artifacts::hash(&manifest),
        };
        let app = receipt.product(&path);
        let dir = app.parent().unwrap();
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join("manifest.json"), manifest)?;
        std::fs::write(&app, "original")?;
        let mut flow = Workflow::begin();
        flow.enter(Build);
        flow.output = Some(receipt);
        flow.attach(&mut doc);
        let receipt = Diagram::executable(&doc).unwrap();
        assert_eq!(receipt.verified_directory(&path, &snapshot)?, dir);
        assert!(receipt.verified_directory(&path, "other").is_err());
        std::fs::write(&app, "changed")?;
        assert!(receipt.verified_directory(&path, &snapshot).is_err());
        std::fs::write(dir.join("manifest.json"), "{}")?;
        assert!(receipt.verified_directory(&path, &snapshot).is_err());
        doc.lean.push_str("-- edit");
        assert!(Diagram::executable(&doc).is_none());
        doc.lean.clear();
        doc.workflow.as_mut().unwrap().error = Some("failed".into());
        assert!(Diagram::executable(&doc).is_none());
        let flow = doc.workflow.as_mut().unwrap();
        flow.error = None;
        flow.output.as_mut().unwrap().binary = false;
        assert!(Diagram::executable(&doc).is_none());
        Ok(())
    }

    #[test]
    fn audit_returns_to_proof_and_then_offers_the_requested_output() -> Result<()> {
        let mut d = Desk::default();
        d.editors[0].set("Return zero");
        let mut doc = d.doc("");
        doc.lean = "def code := 0".into();
        doc.progress = progress::Progress::propose(
            &doc.spec,
            r#"[{"phrase":"zero","property":"returns **zero**","theorem":"zero_status"}]"#,
        )?;
        doc.progress.record(&doc.lean, Some(true), vec![]);
        let mut flow = Workflow::begin();
        flow.pending = Some(native::Target::C);
        flow.enter(Audit);
        flow.error = Some(export::audit(&doc, false).unwrap_err().to_string());
        flow.attach(&mut doc);
        let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        let path = Path::new("test.spec.json");
        assert_eq!(doc.route(), Proof);
        assert!(matches!(
            d.workflow_key(enter, &doc, path),
            Some(Job::Generate)
        ));
        doc.lean
            .push_str("\ntheorem zero_status : code = 0 := by -- @spec zero\n  rfl");
        let mut checked = Workflow::resume(&doc);
        checked.enter(Lean);
        doc.progress.record(&doc.lean, Some(true), vec![]);
        checked.attach(&mut doc);
        assert!(matches!(
            d.workflow_key(enter, &doc, path),
            Some(Job::Build(_, native::Target::C))
        ));
        Ok(())
    }

    #[test]
    fn review_renders_markdown_and_saved_lean_errors() -> Result<()> {
        let mut d = Desk {
            diagram: Some(Diagram::default()),
            ..Default::default()
        };
        d.editors[0].set("Return zero");
        let mut doc = d.doc("");
        doc.lean = "def code := 0".into();
        doc.progress = progress::Progress::propose(
            &doc.spec,
            r#"[{"phrase":"zero","property":"returns **zero**","theorem":"zero_status"}]"#,
        )?;
        doc.progress
            .inspect(&doc.lean, "- **`coinFace`** gives a `String`".into());
        let mut flow = Workflow::begin();
        flow.enter(Audit);
        flow.error = Some(
            r#"lean failed
{"severity":"error","pos":{"line":29,"column":3},"data":"unknown tactic"}
{"severity":"information","data":"irrelevant axiom report"}"#
                .into(),
        );
        flow.attach(&mut doc);
        let mut term = Terminal::new(TestBackend::new(160, 40))?;
        term.draw(|f| d.workflow_modal(f, &doc, Path::new("test.spec.json"), None))?;
        let cells = &term.backend().buffer().content;
        let screen: String = cells.iter().map(|c| c.symbol()).collect();
        assert!(screen.contains("L29:3 · unknown tactic") && !screen.contains("axiom report"));
        assert!(screen.contains("• coinFace gives a String") && !screen.contains("**"));
        assert!(cells.iter().any(|c| c.symbol() == "F"
            && c.fg == theme().neural
            && c.modifier.contains(Modifier::BOLD)));
        Ok(())
    }

    #[test]
    fn workflow_uses_history_frame_and_keeps_mouse_events_in_the_modal() -> Result<()> {
        let mut desk = Desk::default();
        desk.editors[0].set("An unchanged draft");
        let doc = desk.doc("");
        let mut term = Terminal::new(TestBackend::new(140, 40))?;
        term.draw(|f| desk.history(f))?;
        let history = desk.modal;
        desk.diagram = Some(Diagram::default());
        term.draw(|f| {
            desk.draw(f, &[], false);
            desk.workflow_modal(f, &doc, Path::new("demo.spec.json"), None);
        })?;
        let buf = term.backend().buffer();
        assert_eq!(desk.modal, history);
        assert!(desk
            .hits
            .iter()
            .any(|(_, h)| matches!(h,Hit::Key(k) if k.code==KeyCode::Char('p'))));
        assert!(buf[(0, 0)].modifier.contains(Modifier::DIM));
        assert_eq!(buf[(history.x, history.y)].symbol(), "╭");
        assert!(!buf[(history.x, history.y)].modifier.contains(Modifier::DIM));
        let click = |column, row| {
            Event::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column,
                row,
                modifiers: KeyModifiers::NONE,
            })
        };
        let cursor = desk.editors[0].cur;
        let (button, _) = desk
            .hits
            .iter()
            .find(|(_, h)| matches!(h,Hit::Key(k) if k.code==KeyCode::Down))
            .unwrap();
        let scroll = desk.input(click(button.x, button.y));
        desk.diagram_event(scroll);
        assert_eq!(desk.diagram.as_ref().unwrap().offset, 1);
        let outside = desk.input(click(0, 0));
        desk.diagram_event(outside);
        assert!(desk.diagram.is_none());
        assert_eq!(cursor, desk.editors[0].cur);
        assert!(doc == desk.doc(""));
        Ok(())
    }

    #[tokio::test]
    async fn current_stage_is_highlighted_and_late_evidence_is_hidden() -> Result<()> {
        let path = Path::new("demo.spec.json");
        let mut desk = Desk {
            diagram: Some(Diagram::default()),
            ..Default::default()
        };
        let mut doc = desk.doc("");
        let mut flow = Workflow::begin();
        flow.enter(Properties);
        flow.enter(Synthesis);
        let job = Work {
            agent: "Endo",
            base: 1,
            kind: Job::Generate,
            state: desk.snapshot(""),
            flow: Some(flow.clone()),
            log: vec![],
            partial: String::new(),
            rx: mpsc::unbounded_channel().1,
            task: tokio::spawn(std::future::pending()),
        };
        for (w, h) in [(140, 40), (90, 24), (42, 10), (8, 3)] {
            let mut term = Terminal::new(TestBackend::new(w, h))?;
            term.draw(|f| desk.workflow_modal(f, &doc, path, Some(&job)))?;
            if w >= 42 {
                let buf = term.backend().buffer();
                let selected: String = buf
                    .content
                    .iter()
                    .filter(|c| c.bg == theme().pending)
                    .map(|c| c.symbol())
                    .collect();
                assert!(selected.contains("Lean source"));
            }
        }
        flow.diagnostics = "OBSOLETE".into();
        flow.attach(&mut doc);
        doc.spec.push('x');
        let mut term = Terminal::new(TestBackend::new(90, 24))?;
        term.draw(|f| desk.workflow_modal(f, &doc, path, None))?;
        let screen: String = term
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(screen.contains("Stale") && !screen.contains("OBSOLETE"));
        desk.diagram_event(Event::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)));
        assert!(desk.diagram.is_none());
        Ok(())
    }
}
