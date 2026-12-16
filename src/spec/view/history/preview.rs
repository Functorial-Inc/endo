// @arch module ui: A revision, or its difference from its parent
use super::*;
use similar::{ChangeTag, TextDiff};

pub(in crate::spec::view) struct Preview {
    pub id: i64,
    pub parent: Option<i64>,
    pub lines: Vec<Line<'static>>,
    pub palette: Color,
    added: usize,
    removed: usize,
}

fn bindings(snapshot: &Snapshot) -> String {
    snapshot
        .doc
        .bindings
        .iter()
        .map(|b| {
            let meaning = b
                .interpretation
                .as_deref()
                .map(|s| format!(" · {s}"))
                .unwrap_or_default();
            let flag = if b.review { " · review" } else { "" };
            format!("{} → {} {}{meaning}{flag}", b.exact, b.kind, b.declaration)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl Preview {
    // @arch node: Show the saved pane layout beside the verdict and compare revisions
    pub fn load(p: &Project, id: i64, full: bool) -> Result<Self> {
        let current = p.preview(id)?;
        let parent = p.neighbor(id, false)?;
        let old = parent
            .filter(|_| !full)
            .map(|n| p.preview(n))
            .transpose()?
            .unwrap_or_default();
        let t = theme();
        let mut view = Self {
            id,
            parent,
            lines: vec![],
            palette: t.panel,
            added: 0,
            removed: 0,
        };
        let full = full || parent.is_none();
        let (status, color) = match current.checked {
            Some(true) => ("● passed", t.good),
            Some(false) => ("● failed", t.bad),
            None => ("○ unchecked", t.muted),
        };
        view.lines.push(Line::from(vec![
            " Lean ".fg(t.muted),
            status.fg(color).bold(),
        ]));
        if let Some(layout) = current.view {
            let tab = match layout.bottom {
                2 => "Checks",
                3 => "Links",
                _ if layout.split => "Lean + Agent",
                1 => "Lean",
                _ => "Agent",
            };
            view.lines[0].push_span(format!("  ·  {tab}").fg(t.muted));
        }
        view.section("INTENT", &old.doc.spec, &current.doc.spec, full);
        view.section("LEAN", &old.doc.lean, &current.doc.lean, full);
        view.section("BINDINGS", &bindings(&old), &bindings(&current), full);
        // A newly appended message shouldn't mark the previous last line as edited.
        let transcript = |s: &Snapshot| {
            let mut text = String::new();
            for entry in &s.logs {
                text.push_str(entry);
                text.push('\n');
            }
            text
        };
        view.section("AGENT", &transcript(&old), &transcript(&current), full);
        if view.lines.len() == 1 {
            view.lines.push(Line::styled(
                if full {
                    " Empty project"
                } else {
                    " No text changes"
                },
                t.dim(),
            ));
        }
        Ok(view)
    }

    pub fn counts(&self) -> Line<'static> {
        let t = theme();
        Line::from(vec![
            format!(" +{}", self.added).fg(t.good).bold(),
            format!(" −{} ", self.removed).fg(t.bad).bold(),
        ])
    }

    fn section(&mut self, label: &str, old: &str, new: &str, full: bool) {
        if (full && new.is_empty()) || (!full && old == new) {
            return;
        }
        let t = theme();
        self.lines.push(Line::styled(
            format!(" {label} "),
            t.base().fg(t.neural).bold(),
        ));
        let lean = label == "LEAN";
        let mut state = highlight::LeanState::default();
        if full {
            for line in new.lines() {
                self.line(line, ChangeTag::Equal, lean, &mut state);
            }
            return;
        }
        let diff = TextDiff::configure()
            .timeout(Duration::from_millis(40))
            .diff_lines(old, new);
        // Tokenize both versions independently, including omitted context. A
        // removed block comment must not change the colors of the new code.
        let states = |text: &str| {
            let mut state = highlight::LeanState::default();
            text.lines()
                .map(|s| {
                    let start = state;
                    highlight::highlight(s, &mut state, t, t.base());
                    start
                })
                .collect::<Vec<_>>()
        };
        let before = lean.then(|| states(old));
        let after = lean.then(|| states(new));
        for (i, group) in diff.grouped_ops(2).iter().enumerate() {
            if i > 0 {
                self.lines.push(Line::styled("    ⋯", t.dim()));
            }
            for op in group {
                for change in diff.iter_changes(op) {
                    let mut state = match change.new_index() {
                        Some(n) => after.as_ref().and_then(|v| v.get(n)),
                        None => before.as_ref().and_then(|v| v.get(change.old_index()?)),
                    }
                    .copied()
                    .unwrap_or_default();
                    self.line(
                        change.value().trim_end_matches(['\r', '\n']),
                        change.tag(),
                        lean,
                        &mut state,
                    );
                }
            }
        }
    }

    fn line(&mut self, text: &str, tag: ChangeTag, lean: bool, state: &mut highlight::LeanState) {
        let t = theme();
        let (mark, color, style) = match tag {
            ChangeTag::Insert => {
                self.added += 1;
                (" + ", t.good, t.base().bg(t.tint(t.good)))
            }
            ChangeTag::Delete => {
                self.removed += 1;
                (" − ", t.bad, t.base().bg(t.tint(t.bad)))
            }
            ChangeTag::Equal => ("   ", t.muted, t.base()),
        };
        let mut row = Line::from(Span::styled(mark, style.fg(color).bold())).style(style);
        if lean {
            row.spans
                .extend(highlight::highlight(text, state, t, style));
        } else {
            row.push_span(Span::styled(
                text.to_owned(),
                if tag == ChangeTag::Equal {
                    style
                } else {
                    style.fg(color)
                },
            ));
        }
        self.lines.push(row);
    }
}
