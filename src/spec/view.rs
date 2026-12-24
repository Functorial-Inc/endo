// @arch module ui: Edit a spec and browse the selected project’s workflow and conversation
mod compose;
mod controls;
mod diagram;
mod interpret;
use super::rebind::Target;
mod history;
mod panels;
mod projects;
mod resize;
mod transcript;
use super::project::{PaneSizes, Project, Snapshot, ViewState};
use super::suggest::{Act, Advice, Proposal, Tree};
use super::workspace::{chat, Answer, Question};
use super::*;
use crate::tui::{editor::Editor, highlight, screen, setup::Modal, theme::theme};
use ratatui::{
    crossterm::{event::*, execute},
    prelude::*,
    widgets::{Block, Paragraph, Wrap},
};
use std::{collections::HashSet, time::Duration};
use tokio::sync::mpsc;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy)]
enum Hit {
    Key(KeyEvent),
    Rollup(usize),
    Send,
    Panel(usize),
    Suggestion(usize),
    /// A blocker or question, by its place in `Desk::issues`.
    Issue(usize),
    Command(usize),
    Revision(usize),
    Move(usize, usize),
    Jump(usize),
    // A Lean diagnostic: zero-based line and column.
    Diagnostic(usize, usize),
    Fold(usize),
}

// @arch node: Intent, Lean, Agent and the revision’s verification workflow
// @arch states check-status: Lean status of the open document
#[derive(Default)]
struct Desk {
    path: Option<PathBuf>,
    diagram: Option<diagram::Diagram>,
    conversation: Option<transcript::Conversation>,
    workflow: Option<Workflow>,
    project_name: String,
    model: String,
    /// The step of a Lean or Nix download, if one is running.
    setup: String,
    editors: [Editor; 3],
    focus: usize,
    chat_top: usize,
    open: HashSet<usize>,
    hits: Vec<(Rect, Hit)>,
    terms: Vec<(Rect, Target)>,
    dialog: Option<interpret::Dialog>,
    vertical: Vec<(usize, usize, usize)>,
    logs: Vec<String>,
    live: Vec<String>,
    notice: String,
    viewport: [usize; 3],
    manual: [bool; 3],
    areas: [Rect; 5],
    bottom: usize,
    split: bool,
    sizes: resize::Sizes,
    expanded: HashSet<usize>,
    last_group: Option<usize>,
    anchor: Option<usize>,
    modal: Rect,
    preview_area: Rect,
    preview: Option<history::Preview>,
    full_revision: bool,
    preview_scroll: u16,
    tick: usize,
    suggestions: Vec<Advice>,
    /// Blockers and questions of the revision on screen.
    issues: Vec<progress::Issue>,
    /// Suggestions whose wordings are folded away, by what they say.
    collapsed: HashSet<String>,
    picked: Option<usize>,
    /// Wordings the agent offered and nobody has accepted or dismissed.
    proposals: Vec<Proposal>,
    /// The last thing that happened was typing in Intent, so ideas for that line come first.
    drafting: bool,
    /// The selected row of the command menu.
    command: usize,
    /// Ctrl+Y has something to paste, and is not needed as redo.
    cut: bool,
    /// What /help or /changelog shows until the next key. Not part of the conversation.
    card: Option<String>,
    suggestion_start: usize,
    /// Only the user's own. `doc` derives the rest.
    bindings: Vec<Binding>,
    progress: progress::Progress,
    graph: Vec<(i64, String)>,
    selected: usize,
    head: i64,
    scroll: u16,
    previous_end: u16,
    checked: Option<bool>,
    dirty: bool,
    quit: bool,
    rating: bool,
    model_score: Option<u8>,
    sample: Option<(Document, Outcome)>,
    folds: usize,
    edits: usize,
}

fn tint(i: usize) -> Color {
    let t = theme();
    [t.good, t.lean, t.neural, t.math, t.string][i % 5]
}

impl Desk {
    fn view_state(&self) -> ViewState {
        ViewState {
            split: self.split,
            bottom: self.bottom,
            sizes: self.sizes.panes,
        }
    }
    // @arch node: Capture the document and current pane layout as a revision
    fn snapshot(&self, id: &str) -> Snapshot {
        Snapshot {
            doc: self.doc(id),
            logs: self.logs.clone(),
            checked: self.checked,
            sample: self.sample.clone(),
            edits: self.edits,
            folds: self.folds,
            cursor: [self.editors[0].cur, self.editors[1].cur],
            focus: self.focus,
            proposals: self.proposals.clone(),
            view: Some(self.view_state()),
        }
    }
    // @arch node: Restore the selected revision and its panes, inferring the tab for older histories
    fn restore(&mut self, s: Snapshot, saved: &Document) {
        self.dirty = &s.doc != saved;
        self.bindings = s.doc.editable_bindings();
        self.picked = None;
        self.drafting = false;
        self.proposals = s.proposals;
        self.suggestion_start = 0;
        let view = s.view.unwrap_or_else(|| ViewState {
            bottom: usize::from(s.focus == 1),
            ..Default::default()
        });
        self.split = view.split;
        self.bottom = view.bottom.min(3);
        self.sizes.panes = view.sizes;
        self.progress = s.doc.progress.clone();
        self.workflow = s.doc.workflow.clone();
        self.checked = if self.progress.empty() {
            s.checked
        } else {
            self.progress.checked(&s.doc.lean)
        };
        self.sample = s.sample;
        self.edits = s.edits;
        self.folds = s.folds;
        self.logs = s.logs;
        self.scroll = 0;
        self.previous_end = 0;
        self.focus = s.focus.min(2);
        for (i, txt) in [s.doc.spec, s.doc.lean].into_iter().enumerate() {
            self.editors[i].reset_buffer();
            self.editors[i].text = txt.chars().collect();
            self.editors[i].cur = s.cursor[i].min(self.editors[i].text.len());
        }
        self.open.clear();
        self.manual = [false; 3];
        self.notice.clear();
        self.graph.clear();
    }
    fn doc(&self, id: &str) -> Document {
        let mut doc = Document {
            version: 0,
            id: id.into(),
            spec: self.editors[0].string(),
            lean: self.editors[1].string(),
            bindings: self.bindings.clone(),
            progress: self.progress.clone(),
            workflow: self.workflow.clone(),
        };
        doc.sync();
        doc
    }
    fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(clean(&msg.into()));
        self.scroll = 0;
    }
    fn select(&mut self, p: usize, i: usize) {
        if p == 1 {
            self.bottom = 1;
        } else if p == 2 {
            self.bottom = 0;
        }
        self.focus = p;
        self.manual[p] = false;
        let e = &mut self.editors[p];
        let before = e.text.clone();
        e.finish_abbr();
        if p != 2 && before != e.text {
            self.dirty = true;
            self.checked = None;
        }
        e.cur = i.min(e.text.len());
    }
    fn hit(&mut self, h: Hit) {
        match h {
            Hit::Key(_) | Hit::Send => (),
            Hit::Rollup(i) => self.toggle_log(i),
            Hit::Panel(i) => {
                self.show_tab(i);
                if i == 0 {
                    self.focus = 2;
                    self.manual[2] = false;
                }
            }
            // A question, a term to link or a command cannot stand in the intent.
            Hit::Suggestion(i) if self.writes(i) => self.accept(i),
            Hit::Suggestion(i) if self.parent(i) => self.toggle_branch(i),
            Hit::Suggestion(i) => self.pick(i),
            Hit::Issue(i) => self.show_issue(i),
            Hit::Command(i) => self.complete(i),
            Hit::Revision(_) => (),
            Hit::Move(p, i) => self.select(p, i),
            Hit::Diagnostic(line, col) => {
                // The file may have changed since the check, so clamp to what is there.
                let text = &self.editors[1].text;
                let newline = |from: usize| text[from..].iter().position(|&c| c == '\n');
                let mut start = 0;
                for _ in 0..line {
                    let Some(n) = newline(start) else { break };
                    start += n + 1;
                }
                let len = newline(start).unwrap_or(text.len() - start);
                let i = start + col.min(len);
                let ds = self.doc("").declarations();
                if let Some(d) = ds.iter().find(|d| (d.line..d.end).contains(&line)) {
                    self.open.insert(d.line);
                }
                self.select(1, i);
            }
            Hit::Jump(line) | Hit::Fold(line) => {
                let i = self.editors[1]
                    .text
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| **c == '\n')
                    .nth(line.wrapping_sub(1))
                    .map_or(0, |(i, _)| i + 1);
                self.select(1, i);
                if !self.open.insert(line) && matches!(h, Hit::Fold(_)) {
                    self.open.remove(&line);
                }
                self.folds += 1;
            }
        }
    }
    fn tab(&mut self, ds: &[Decl]) {
        if let Some(i) = self.offered() {
            self.accept(i);
            return;
        }
        if let Some(i) = self.picked.filter(|&i| self.focus == 0 && self.parent(i)) {
            self.toggle_branch(i);
            self.refresh_suggestions(ds);
            self.picked = Some(i);
            return;
        }
        if self.focus == 2 {
            self.focus = 0;
            return;
        }
        let e = &self.editors[self.focus];
        if self.focus == 0 {
            if let Some(d) = ds
                .iter()
                .find(|d| d.links.iter().any(|r| r.contains(&e.cur)))
            {
                self.hit(Hit::Jump(d.line));
            } else {
                self.show_tab(1)
            }
        } else {
            let line = e.text[..e.cur].iter().filter(|c| **c == '\n').count();
            if let Some(d) = ds.iter().find(|d| (d.line..d.end).contains(&line)) {
                self.hit(Hit::Fold(d.line));
            } else {
                self.focus = 0
            }
        }
    }
    fn editor_key(&mut self, k: KeyEvent) -> KeyEvent {
        let focus = self.focus;
        let ed = &mut self.editors[focus];
        let Some(key) = ed.map_key(k) else {
            self.manual[focus] = false;
            if focus == 1 {
                let line = ed.text[..ed.cur].iter().filter(|&&c| c == '\n').count();
                self.open.insert(line);
            }
            return KeyEvent::new(KeyCode::Null, KeyModifiers::NONE);
        };
        if key.code == KeyCode::Char('_')
            && key.modifiers.contains(KeyModifiers::CONTROL)
            && focus != 2
        {
            return KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL);
        }
        key
    }
    fn edit(&mut self, key: KeyCode, paste: Option<String>) {
        self.manual[self.focus] = false;
        if self.focus == 1 && !matches!(key, KeyCode::Up | KeyCode::Down) {
            let e = &self.editors[1];
            let line = e.text[..e.cur].iter().filter(|c| **c == '\n').count();
            self.open.insert(line);
        }
        let e = &mut self.editors[self.focus];
        let before = e.text.clone();
        match key {
            KeyCode::Char(c) => e.insert(c),
            KeyCode::Enter => e.insert('\n'),
            KeyCode::Backspace => e.backspace(),
            KeyCode::Delete => e.delete(),
            KeyCode::Left => e.left(),
            KeyCode::Right => e.right(),
            KeyCode::Home => e.home(),
            KeyCode::End => e.end(),
            KeyCode::Up | KeyCode::Down if self.focus == 2 => {
                let width = usize::from(self.areas[2].width.saturating_sub(6)).max(1);
                if key == KeyCode::Up {
                    e.up(width)
                } else {
                    e.down(width)
                }
            }
            KeyCode::Up | KeyCode::Down => {
                if let Some(&(_, x, y)) = self.vertical.iter().find(|p| p.0 == e.cur) {
                    let dest = if key == KeyCode::Up {
                        y.wrapping_sub(1)
                    } else {
                        y + 1
                    };
                    if let Some(&(i, _, _)) = self
                        .vertical
                        .iter()
                        .filter(|p| p.2 == dest)
                        .min_by_key(|p| p.1.abs_diff(x))
                    {
                        e.finish_abbr();
                        e.cur = i.min(e.text.len());
                    }
                }
            }

            _ => {
                if let Some(s) = paste {
                    e.insert_str(
                        &clean(&s.replace("\r\n", "\n").replace('\r', "\n")).replace('\t', "  "),
                    )
                }
            }
        }
        if self.focus != 2 && e.text != before {
            self.checked = None;
            self.dirty = true;
            self.edits += 1;
            if self.focus == 1 {
                let line = e.text[..e.cur].iter().filter(|c| **c == '\n').count();
                self.open.insert(line);
            }
        }
    }

    // @arch node: Dim the editor and reserve the same inset frame and button row for history and workflow
    fn modal_frame(&mut self, f: &mut Frame, title: &'static str) -> [Rect; 2] {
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
            .title(title)
            .border_style(t.base().fg(t.neural))
            .style(t.base());
        let a = block.inner(area);
        f.render_widget(block, area);
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(a)
    }

    // @arch node: Lay out and paint one frame
    fn draw(&mut self, f: &mut Frame, ds: &[Decl], busy: bool) {
        self.hits.clear();
        self.terms.clear();
        self.vertical.clear();
        let t = theme();

        f.render_widget(Block::default().style(t.base()), f.area());
        let [top, body, help] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .areas(f.area());
        let [nl, advice, bridge, tabs, lean, log, chat] = self.layout(body);
        self.areas = [nl, lean, chat, log, advice];
        self.refresh_suggestions(ds);
        self.tabs(f, tabs);
        self.suggestions_panel(f, advice);
        if !chat.is_empty() {
            let (chat, footer) = if chat.height >= 4 {
                (
                    Rect::new(chat.x, chat.y, chat.width, chat.height - 1),
                    Rect::new(chat.x, chat.bottom() - 1, chat.width, 1),
                )
            } else {
                (chat, Rect::default())
            };
            if !footer.is_empty() {
                f.render_widget(screen::activity_status(busy, self.tick), footer);
                if footer.width >= 66 {
                    let label = " F10 Chat history ";
                    let r = Rect::new(
                        footer.right() - 21 - label.width() as u16,
                        footer.y,
                        label.width() as u16,
                        1,
                    );
                    self.buttons(
                        f,
                        r,
                        &[(label, KeyEvent::new(KeyCode::F(10), KeyModifiers::NONE))],
                    );
                }
                if footer.width > 45 {
                    self.hits.push((
                        Rect::new(footer.right() - 21, footer.y, 21, 1),
                        Hit::Panel(0),
                    ));
                    f.render_widget(
                        Line::styled(
                            if self.editors[2].is_shell() {
                                " Local · Enter run "
                            } else {
                                " ^J Chat · Enter send "
                            },
                            t.dim(),
                        )
                        .right_aligned(),
                        footer,
                    );
                }
            }
            let prompt = screen::Composer {
                editor: &self.editors[2],
                focused: self.focus == 2
                    && self.graph.is_empty()
                    && self.diagram.is_none()
                    && self.conversation.is_none(),
                spec: true,
                quit_armed: false,
                scroll: self.scroll.into(),
            }
            .draw(f, chat, busy);
            self.chat_top = prompt.top;
            if !prompt.action.is_empty() {
                self.hits.push((
                    prompt.action,
                    if busy {
                        Hit::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE))
                    } else {
                        Hit::Send
                    },
                ));
            }
            self.hits.push((chat, Hit::Panel(0)));
        }
        let (status, c) = match self.checked {
            Some(true) => ("● Lean passed", t.good),
            Some(false) => ("● Lean failed", t.bad),
            _ => ("○ unchecked", t.muted),
        };
        let mut header = screen::title(&self.model);
        header.push_span("  ·  ".fg(t.muted));
        header.push_span(if self.project_name.is_empty() {
            "spec editor".bold()
        } else {
            self.project_name
                .chars()
                .take(32)
                .collect::<String>()
                .bold()
        });
        header.push_span("   ".fg(t.muted));
        let status_x = top.x + header.width() as u16;
        header.push_span(Span::styled(status, t.base().fg(c).bold()));
        // Lean can pass while the intent promises more than it proves.
        for (blocked, mark, name, color) in [
            (true, "⊘", "blocked", t.bad),
            (false, "?", "question", t.lean),
        ] {
            let n = self.issues.iter().filter(|i| i.blocked == blocked).count();
            let Some(first) = self.issues.iter().position(|i| i.blocked == blocked) else {
                continue;
            };
            let s = if n > 1 && !blocked { "s" } else { "" };
            let label = format!("  {mark} {n} {name}{s}");
            self.hits.push((
                Rect::new(
                    top.x + header.width() as u16 + 1,
                    top.y,
                    label.width() as u16 - 1,
                    1,
                ),
                Hit::Issue(first),
            ));
            header.push_span(Span::styled(label, t.base().fg(color).bold()));
        }
        let offset = top.x + header.width() as u16;
        header.spans.extend([
            Span::styled(format!("   ⑂ {} ", self.head), t.dim()),
            Span::styled(
                if busy {
                    format!(
                        " {} working · Esc stop ",
                        ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"][(self.tick / 2) % 10]
                    )
                } else {
                    String::new()
                },
                t.base().fg(t.neural),
            ),
            Span::styled(
                self.notice.as_str(),
                t.base().fg(if self.notice.starts_with('×') {
                    t.bad
                } else if self.notice.starts_with('⚠') {
                    t.lean
                } else {
                    t.good
                }),
            ),
            Span::styled(
                if self.setup.is_empty() {
                    String::new()
                } else {
                    format!("   ↓ {}", self.setup)
                },
                t.base().fg(t.lean),
            ),
            Span::styled(if self.dirty { "   • unsaved" } else { "" }, t.dim()),
        ]);
        screen::top_bar(f, top, header);
        if busy {
            self.tick = self.tick.wrapping_add(1);
        }
        let ctrl = |c| Hit::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));

        let history_width = format!("   ⑂ {} ", self.head).width() as u16;
        self.hits.push((
            Rect::new(status_x, top.y, status.width() as u16, 1),
            ctrl('d'),
        ));
        self.hits
            .push((Rect::new(offset, top.y, history_width, 1), ctrl('h')));
        if busy {
            self.hits.push((
                Rect::new(offset + history_width, top.y, 22, 1),
                Hit::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
            ));
        }
        self.pane(f, nl, 0, ds);
        if !lean.is_empty() {
            self.pane(f, lean, 1, ds);
        }
        let mut x = bridge.x;
        let e = &self.editors[self.focus];
        let line = e.text[..e.cur].iter().filter(|c| **c == '\n').count();
        let mut linked: Vec<_> = ds
            .iter()
            .enumerate()
            .filter(|(_, d)| !d.links.is_empty())
            .collect();
        linked.sort_by_key(|(_, d)| {
            if self.focus == 1 {
                !(d.line..d.end).contains(&line)
            } else {
                !d.links.iter().any(|r| r.contains(&e.cur))
            }
        });
        if let Some(s) = self.picked.and_then(|i| self.suggestions.get(i)) {
            let title = match s.act {
                Act::Bind => format!(" ◇ {} · {}  ↳ ^K bind ", s.term, s.question),
                Act::Write(..) => {
                    let why = if s.question.is_empty() {
                        &s.term
                    } else {
                        &s.question
                    };
                    format!(" ✦ Tab accepts · ^X dismisses · {why} ")
                }
                Act::Blocked => format!(" ⊘ {} · {} ", s.term, s.question),
                Act::Choose => format!(" ✦ {} · {} ", s.term, s.question),
                Act::Line(_) => format!(" ✦ Tab replaces this line · {} ", s.term),
                Act::Answer => format!(" ? {} · answer in Intent ", s.term),
                Act::Command(c) => format!(" × {} · Enter runs {c} ", s.term),
            };
            let w = title.width().min(usize::from(bridge.width)) as u16;
            f.render_widget(
                Span::styled(title, t.base().fg(t.math).bg(t.panel).bold()),
                Rect::new(x, bridge.y, w, bridge.height),
            );
            x += w;
        } else if let Some(issue) = self
            .issues
            .iter()
            .find(|i| self.focus == 0 && i.span.contains(&e.cur))
        {
            let (title, color) = if issue.blocked {
                (format!(" ⊘ {} · {} ", issue.phrase, issue.reason), t.bad)
            } else {
                (format!(" ? {} ", issue.reason), t.lean)
            };
            let title = title.replace('\n', " ");
            let w = title.width().min(usize::from(bridge.width)) as u16;
            let area = Rect::new(x, bridge.y, w, bridge.height);
            // The workflow has room for all of it.
            self.hits.push((area, ctrl('v')));
            f.render_widget(
                Span::styled(title, t.base().fg(color).bg(t.panel).bold()),
                area,
            );
            x += w;
        }
        for (i, d) in linked {
            let span = d
                .links
                .iter()
                .find(|r| self.focus == 0 && r.contains(&e.cur))
                .unwrap_or(&d.links[0]);
            let phrase: String = self.editors[0].text[span.clone()].iter().collect();
            let label = format!(" ╰─ {} ↘ {} ", phrase, d.name);
            let w = (label.width().min(usize::from(bridge.right() - x))) as u16;
            if w == 0 {
                break;
            }
            let area = Rect::new(x, bridge.y, w, bridge.height);
            self.terms.push((
                area,
                Target {
                    start: span.start,
                    end: span.end,
                    line: d.line,
                },
            ));
            self.hits.push((area, Hit::Jump(d.line)));
            f.render_widget(
                Span::styled(label, t.base().bg(t.panel).fg(tint(i)).bold()),
                area,
            );
            x += w;
        }
        if x == bridge.x {
            self.hits.push((
                Rect::new(bridge.x, bridge.y, bridge.width.min(20), bridge.height),
                ctrl('r'),
            ));
            f.render_widget(
                Span::styled(
                    "  ╰─ ^R to interpret   ·   or add -- @spec phrase in Lean",
                    t.dim(),
                ),
                bridge,
            )
        }
        self.transcript(f, log, ds);
        self.draw_commands(f, log);
        self.toolbar(f, help);
        if !self.graph.is_empty() {
            self.history(f);
        }
        self.grips(f);
        self.draw_dialog(f);
    }

    fn pane(&mut self, f: &mut Frame, area: Rect, p: usize, ds: &[Decl]) {
        let t = theme();
        let active = p == self.focus;
        let accent = if p == 1 { t.lean } else { t.neural };
        let block = Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(t.base().fg(if active { accent } else { t.rule }))
            .title(Span::styled(
                if p == 0 {
                    " 01  INTENT "
                } else {
                    " 02  LEAN 4 "
                },
                t.base().fg(accent).bold(),
            ));
        let block = if let Some(mode) = self.editors[p].mode().filter(|_| active) {
            block.title(Span::styled(
                format!(" {mode} "),
                t.base().fg(t.math).bold(),
            ))
        } else {
            block
        };
        let a = block.inner(area);
        f.render_widget(block, area);
        if a.width < 6 || a.height == 0 {
            return;
        }
        let e = &self.editors[p];
        let width = usize::from(a.width) - 5;
        let indent = if p == 1 && width > 6 { 3 } else { 0 };
        let mut cells = e.cells(width - indent);
        let mut rows: Vec<(usize, usize, Option<usize>, bool)> = vec![];
        let mut line = 0;
        let mut st = highlight::LeanState::default();
        let mut styles = Vec::new();
        if p == 1 {
            for s in e.string().split('\n') {
                for span in highlight::highlight(s, &mut st, t, t.base()) {
                    styles.extend(std::iter::repeat_n(
                        span.style,
                        span.content.chars().count(),
                    ));
                }
                styles.push(t.base());
            }
        }
        let mut cursor = None;
        let mut line_start = 0;
        let cursor_line = e.text[..e.cur].iter().filter(|c| **c == '\n').count();
        for i in 0..cells.len() {
            let (_, y) = cells[i];
            let decl = if p == 1 {
                ds.iter().position(|d| (d.line..d.end).contains(&line))
            } else {
                None
            };
            let first = i == 0 || e.text[i - 1] == '\n';
            if first {
                line_start = i;
            }
            let folded = decl.is_some_and(|j| {
                let d = &ds[j];
                !self.open.contains(&d.line) && !(d.line < cursor_line && cursor_line < d.end)
            });
            let child = decl.is_some_and(|j| ds[j].line != line || cells[line_start].1 != y);
            if child {
                cells[i].0 += indent;
            }
            let x = cells[i].0;
            if !folded || decl.is_some_and(|j| ds[j].line == line && cells[line_start].1 == y) {
                if first || cells[i - 1].1 != y {
                    rows.push((i, line, decl.filter(|_| !child), folded))
                }
                let row = rows.len() - 1;
                if active {
                    self.vertical.push((i, x, row))
                }
                if i == e.cur {
                    cursor = Some((x, row))
                }
            }
            if e.text.get(i) == Some(&'\n') {
                line += 1
            }
        }
        let height = a.height as usize;
        let mut start = self.viewport[p];
        if !self.manual[p] {
            if let Some((_, r)) = cursor {
                if r < start {
                    start = r
                } else if r >= start + height {
                    start = r + 1 - height
                }
            }
        }
        start = start.min(rows.len().saturating_sub(height));
        self.viewport[p] = start;
        for (offset, &(i, _, decl, folded)) in
            rows.iter().skip(start).take(a.height.into()).enumerate()
        {
            let y = a.y + offset as u16;
            let row = Rect::new(a.x, y, a.width, 1);
            let current = active && cursor.is_some_and(|(_, r)| r == start + offset);
            // Evidence goes after the last row of its line, or on a fold that hides it.
            let line = rows[start + offset].1;
            let ends = rows.get(start + offset + 1).is_none_or(|r| r.1 != line);
            let note = self.issues.iter().enumerate().find_map(|(n, issue)| {
                let (at, shows) = issue.note.as_ref().filter(|_| p == 1)?;
                let here = match decl.filter(|_| folded) {
                    Some(j) => (ds[j].line..ds[j].end).contains(at),
                    None => ends && *at == line,
                };
                here.then(|| (n, shows.clone()))
            });
            if let Some(j) = decl {
                let mark = if folded { "▸" } else { "▾" };
                f.render_widget(
                    Span::styled(format!(" {mark}  "), t.base().fg(tint(j)).bold()),
                    Rect::new(a.x, y, 4, 1),
                );
                self.hits
                    .push((Rect::new(a.x, y, 4, 1), Hit::Fold(ds[j].line)));
            }
            let mut last = i;
            let cutoff = if folded {
                let header: String = e.text[i..].iter().take_while(|c| **c != '\n').collect();
                let header = header.split("-- @spec ").next().unwrap();
                let signature = header.split(" := ").next().unwrap();
                i + signature.chars().count()
            } else {
                usize::MAX
            };
            for k in i..cells.len() {
                if k >= cutoff || cells[k].1 != cells[i].1 {
                    break;
                }
                last = k;
                let x = a.x + 4 + cells[k].0 as u16;
                let Some(&ch) = e.text.get(k) else { break };
                if ch == '\n' {
                    break;
                }
                let link = if p == 0 {
                    ds.iter()
                        .position(|d| d.links.iter().any(|r| r.contains(&k)))
                } else {
                    None
                };
                let picked = self
                    .picked
                    .and_then(|i| self.suggestions.get(i))
                    .is_some_and(|s| p == 0 && s.span.contains(&k));
                let blocked =
                    p == 0 && self.issues.iter().any(|i| i.blocked && i.span.contains(&k));
                let style = if blocked {
                    let style = t.base().fg(t.bad).bold().underlined();
                    if picked {
                        style.reversed()
                    } else {
                        style
                    }
                } else if let Some(j) = link {
                    t.base().fg(tint(j)).underlined().bold()
                } else if picked {
                    t.base().fg(t.math).bold().underlined().reversed()
                } else if p == 0 && self.marked(k) {
                    t.base().fg(t.math).underlined()
                } else {
                    styles.get(k).copied().unwrap_or_else(|| t.base())
                };
                let rect = Rect::new(x, y, (a.right() - x).min(2), 1);
                f.render_widget(Span::styled(ch.to_string(), style), rect);
                if let Some(j) = link {
                    let span = ds[j].links.iter().find(|r| r.contains(&k)).unwrap();
                    self.terms.push((
                        Rect::new(
                            x,
                            y,
                            unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1) as u16,
                            1,
                        ),
                        Target {
                            start: span.start,
                            end: span.end,
                            line: ds[j].line,
                        },
                    ));
                }
                let hit = Hit::Move(p, k);
                self.hits.push((
                    Rect::new(
                        x,
                        y,
                        unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1) as u16,
                        1,
                    ),
                    hit,
                ));
            }
            if let Some((n, shows)) = note {
                let after = e.text.get(last).is_some_and(|&c| c != '\n');
                let x = a.x + 4 + cells[last].0 as u16 + u16::from(after);
                let room = (a.right() - u16::from(folded)).saturating_sub(x);
                let label = format!("  ⊘ {shows}");
                let area = Rect::new(x, y, room.min(label.width() as u16), 1);
                f.render_widget(Span::styled(label, t.base().fg(t.bad).italic()), area);
                self.hits.push((area, Hit::Issue(n)));
            }
            if folded {
                f.render_widget(
                    Span::styled("…", t.base().fg(t.lean)),
                    Rect::new(a.right() - 1, y, 1, 1),
                );
            }
            if current {
                // Terminals have no alpha channel. Blend a neutral gray over the palette.
                let gray = match t.bg.unwrap_or(Color::Rgb(11, 16, 32)) {
                    Color::Rgb(r, g, b) => {
                        let mix = |v: u8| ((u16::from(v) * 4 + 130) / 5) as u8;
                        Color::Rgb(mix(r), mix(g), mix(b))
                    }
                    _ => Color::DarkGray,
                };
                f.buffer_mut().set_style(row, Style::default().bg(gray));
            }
            self.hits.push((row, Hit::Move(p, last)));
        }
        self.hits.push((area, Hit::Move(p, e.text.len())));
        if active && self.graph.is_empty() && self.diagram.is_none() {
            if let Some((x, r)) = cursor.filter(|(_, r)| (start..start + height).contains(r)) {
                f.set_cursor_position((a.x + 4 + x as u16, a.y + (r - start) as u16));
            }
        }
    }
}

#[derive(Clone, PartialEq)]
enum Job {
    Build(PathBuf, native::Target),
    Generate,
    Reinspect,
    Check,
    Chat(PathBuf),
    Shell(PathBuf),
    Rebind(Target),
    /// Whether to update from staging.
    Update(bool),
}
enum Response {
    Built(native::Receipt),
    Verification(Outcome),
    Chat(Answer),
    Shell(String),
    // The flag is whether the whole file passed Lean.
    Bound(Document, bool),
    // Whether the executable was replaced.
    Updated(bool),
}
enum EventMsg {
    Stage(Stage),
    Delta(String),
    Log(String),
    Done(Box<Result<Response>>),
}

// @arch node: Save a local training record
// @arch external dot-endo: ~/.endo · Input history, the keymap and local reviews
// @arch io dot-endo: Writes reviews/endo-review-*.json
fn feedback(d: &Desk, id: &str, model: u8, editor: u8) -> Result<PathBuf> {
    let (input, outcome) = d.sample.as_ref().context("generate a candidate first")?;
    let dir =
        PathBuf::from(std::env::var_os("HOME").context("HOME unavailable")?).join(".endo/reviews");
    std::fs::create_dir_all(&dir)?;
    let mut f = tempfile::Builder::new()
        .prefix("endo-review-")
        .suffix(".json")
        .tempfile_in(dir)?;
    serde_json::to_writer_pretty(
        &mut f,
        &json!({"schema":1,"version":env!("CARGO_PKG_VERSION"),
        "model":d.model,"input":input,"candidate":outcome,"revision":d.doc(id),
        "revision_compiled":d.checked,"model_rating":model,"editor_rating":editor,
        "edits":d.edits,"fold_actions":d.folds}),
    )?;
    f.flush()?;
    Ok(f.keep()?.1)
}

// @arch node: Take over the terminal, and give it back on any exit
/// Without a path, start a new draft in the current directory.
pub(super) async fn run(path: Option<PathBuf>) -> Result<()> {
    let doc = path
        .as_deref()
        .map_or_else(|| Ok(Document::blank()), Document::read)?;
    crate::tui::theme::follow_system();
    crate::toolchain::attach_screen();
    let mut terminal = ratatui::try_init()?;
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = execute!(io::stdout(), DisableBracketedPaste, DisableMouseCapture);
            ratatui::restore();
        }
    }
    let _restore = Restore;
    execute!(io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
    session(&mut terminal, path, doc).await
}

/// Keep the same declarations unfolded when an edit moves them, and show edited ones.
fn unfolded(open: HashSet<usize>, before: &Document, after: &Document) -> HashSet<usize> {
    if before.lean == after.lean {
        return open;
    }
    let body = |doc: &Document, d: &Decl| {
        let lines: Vec<_> = doc.lean.split('\n').collect();
        lines[d.line..d.end].join("\n").trim_end().to_owned()
    };
    let old: Vec<_> = before
        .declarations()
        .into_iter()
        .map(|d| (body(before, &d), open.contains(&d.line)))
        .collect();
    after
        .declarations()
        .iter()
        .filter(|d| {
            let text = body(after, d);
            old.iter()
                .find(|(s, _)| *s == text)
                .is_none_or(|(_, open)| *open)
        })
        .map(|d| d.line)
        .collect()
}

// @arch node: One background job and the revision it started from
// Each task owns its input revision and transient log. A late result becomes
// another child of that revision instead of overwriting the active document.
struct Work {
    flow: Option<Workflow>,
    /// Who answers. A switch while it runs does not change the signature.
    agent: &'static str,
    base: i64,
    kind: Job,
    state: Snapshot,
    log: Vec<String>,
    partial: String,
    rx: mpsc::UnboundedReceiver<EventMsg>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Work {
    fn drop(&mut self) {
        self.task.abort()
    }
}

impl Work {
    fn start(path: &Path, base: i64, kind: Job, state: Snapshot) -> Self {
        Self::launch(path, base, kind, state, String::new())
    }
    // @arch sequence spec-shell: Running a local command from Spec chat
    // @arch node: Run an explicit chat command in the selected spec directory without calling the model
    fn shell(base: i64, state: Snapshot, path: &Path, command: &str) -> Self {
        let root = path.parent().unwrap_or(Path::new(".")).to_owned();
        let mut work = Self::launch(path, base, Job::Shell(root), state, command.to_owned());
        work.log.push(clean(&format!("› !{command}")));
        work
    }
    // @arch node: Dispatch local shell jobs and remote work on the submitting revision
    // @arch calls: spec::rebind::Target::run · `target` is bound by a match pattern
    fn launch(path: &Path, base: i64, kind: Job, state: Snapshot, instruction: String) -> Self {
        let mut input = state.doc.clone();
        if kind == Job::Reinspect {
            input.progress.reinspect();
        }
        let checked = state.checked;
        let agent = crate::backend::current().inference.agent();
        let (context, text) = if matches!(kind, Job::Chat(_)) {
            let (question, prior) = state.logs.split_last().expect("submitted chat question");
            (
                Snapshot::recent(prior),
                question.trim_start_matches("› ").to_owned(),
            )
        } else {
            (state.context(), String::new())
        };
        let failure = Snapshot::last_failure(&state.logs).map(str::to_owned);
        let proposals = state.proposals.clone();
        let (tx, rx) = mpsc::unbounded_channel();
        let task_kind = kind.clone();
        let root = path.parent().unwrap_or(Path::new(".")).to_owned();
        let task = tokio::spawn(async move {
            let log = |s| {
                let _ = tx.send(EventMsg::Log(s));
            };
            let delta = |s: &str| {
                let _ = tx.send(EventMsg::Delta(clean(s)));
            };
            let stage = |s| {
                let _ = tx.send(EventMsg::Stage(s));
            };
            let result = match task_kind {
                Job::Build(path, target) => native::build(&path, &input, target, stage)
                    .await
                    .map(Response::Built),
                // @arch step spec-shell 20: spec::view -> shell: run the explicit command beside the active spec
                Job::Shell(root) => crate::shell::run(&root, &instruction)
                    .await
                    .map(Response::Shell),
                Job::Update(staging) => crate::update::run(staging, log)
                    .await
                    .map(Response::Updated),
                // @arch step rebind 20: spec::view -> spec::rebind: run in a task, on a snapshot
                Job::Rebind(target) => target
                    .run(input, instruction, context, log, delta)
                    .await
                    .map(|(doc, compiled)| Response::Bound(doc, compiled)),
                // @arch step spec-chat 20: spec::view -> spec::workspace: chat in a task, on a snapshot
                Job::Chat(path) => {
                    let question = Question {
                        text,
                        history: context,
                        checked,
                        failure,
                        proposals,
                        agent,
                    };
                    chat(&path, stage, input, question, log, delta)
                        .await
                        .map(Response::Chat)
                }
                // @arch step generate 20: spec::view -> spec: evaluate in a task, on a snapshot
                Job::Check | Job::Generate | Job::Reinspect => evaluate(
                    &root,
                    input,
                    task_kind != Job::Check,
                    context,
                    log,
                    delta,
                    stage,
                )
                .await
                .map(Response::Verification),
            };
            // @arch step generate 130: spec --> spec::view: Done(Outcome)
            // @arch step rebind 110: spec::rebind --> spec::view: Done(Bound)
            // @arch step spec-shell 30: shell --> spec::view: clipped output or an error
            let _ = tx.send(EventMsg::Done(Box::new(result)));
        });
        Self {
            base,
            agent,
            flow: match kind {
                Job::Build(_, target) => Some(Workflow {
                    pending: Some(target),
                    ..Workflow::begin()
                }),
                Job::Check | Job::Generate | Job::Reinspect => Some(Workflow::resume(&state.doc)),
                _ => None,
            },
            kind,
            state,
            log: vec![],
            partial: String::new(),
            rx,
            task,
        }
    }
    // @arch node: Drain a job's channel without waiting
    fn poll(&mut self) -> Option<Result<Response>> {
        loop {
            match self.rx.try_recv() {
                Ok(EventMsg::Stage(next)) => {
                    self.flow.get_or_insert_with(Workflow::begin).enter(next);
                }
                Ok(EventMsg::Log(msg)) => {
                    self.partial.clear();
                    self.log.push(clean(&msg));
                }
                Ok(EventMsg::Delta(text)) => self.partial.push_str(&text),
                Ok(EventMsg::Done(r)) => return Some(*r),
                Err(mpsc::error::TryRecvError::Empty) => return None,
                Err(_) => return Some(Err(anyhow::anyhow!("task stopped"))),
            }
        }
    }
    // @arch node: Record a result, on a side branch if the person moved on
    fn commit(
        &mut self,
        result: Result<Response>,
        enabled: bool,
        project: &mut Project,
        d: &mut Desk,
        saved: &Document,
    ) -> Result<()> {
        if matches!(self.kind, Job::Rebind(_)) {
            if let Err(e) = &result {
                let error = clean(&format!("{e:#}"));
                // No revision to record, but keep the attempt visible in Agent.
                d.logs.append(&mut self.log);
                d.log(format!("× Binding unchanged · {error}"));
                let summary: Vec<_> = error.lines().take(2).collect();
                d.notice = format!("× Binding unchanged · {}", summary.join(" · "));
                return Ok(());
            }
        }
        if matches!(self.kind, Job::Update(_)) {
            // It changes Endo and not the project, so there is no revision to record.
            d.logs.append(&mut self.log);
            match result {
                Ok(Response::Updated(true)) => {
                    d.notice = "✓ Updated · quit and start Endo again to use it".into();
                }
                Ok(_) => {}
                Err(e) => d.log(format!("× Update · {e:#}")),
            }
            return Ok(());
        }
        if matches!(self.kind, Job::Chat(_)) {
            self.flow = None;
        }
        if let Some(flow) = &mut self.flow {
            match &result {
                Err(e) => flow.error = Some(clean(&format!("{e:#}"))),
                Ok(Response::Verification(out)) => flow.result(out),
                Ok(Response::Built(receipt)) => flow.output = Some(receipt.clone()),
                _ => {}
            }
        }
        let label = self.finish(result, enabled);
        if let Some(flow) = self.flow.take() {
            flow.attach(&mut self.state.doc);
        }
        if let Some(path) = &d.path {
            if !matches!(self.kind, Job::Shell(_)) {
                if let Err(e) = self.state.doc.publish(path) {
                    self.state.logs.push(clean(&format!("× Artifacts · {e:#}")));
                }
            }
        }
        // @arch step generate 140: spec::view -> spec::project: record
        // @arch step generate 145: note spec::view: If the head moved, the result becomes a side branch
        // @arch step spec-chat 90: spec::view -> spec::project: record every edit as one revision
        let follow =
            project.head == self.base && d.graph.is_empty() && !d.rating && d.dialog.is_none();

        if follow {
            let cursor = [d.editors[0].cur, d.editors[1].cur];
            self.state.cursor[0] = cursor[0];
            self.state.focus = d.focus;
            self.state.view = Some(d.view_state());
            if self.kind != Job::Generate {
                self.state.cursor[1] = cursor[1]
            }
            // @arch step spec-shell 40: spec::view -> spec::project: record command and output in the transcript
            project.record(self.base, &label, &self.state, true)?;
            let open = std::mem::take(&mut d.open);
            let manual = d.manual;
            let reading = (d.scroll, d.previous_end);
            let before = d.doc("");
            let review = self.state.logs.last().is_some_and(|s| s.starts_with('⚠'));
            let news = self
                .state
                .proposals
                .iter()
                .filter(|p| !d.proposals.contains(p))
                .count();
            d.restore(std::mem::take(&mut self.state), saved);
            (d.scroll, d.previous_end) = reading;
            if self.kind != Job::Generate {
                d.open = unfolded(open, &before, &d.doc(""));
                d.manual = manual
            }
            if review && self.kind != Job::Check {
                d.notice = "⚠ Review intent · see Agent".into();
            } else if news > 0 {
                let s = if news == 1 { "" } else { "s" };
                d.notice = format!("✦ {} proposes {news} intent change{s} · ^U", self.agent);
            }
        } else {
            let n = project.record(self.base, &label, &self.state, false)?;
            d.notice = format!("^H · {label} on branch {n}");
            if !d.graph.is_empty() {
                let selected = d.graph[d.selected].0;
                d.graph = project.graph()?;
                d.selected = d
                    .graph
                    .iter()
                    .position(|(id, _)| *id == selected)
                    .unwrap_or_default();
            }
        }

        Ok(())
    }

    // @arch node: Preserve shell output as transcript data and apply other results to their snapshots
    fn finish(&mut self, result: Result<Response>, enabled: bool) -> String {
        let s = &mut self.state;
        if result.is_err() && !self.partial.is_empty() {
            self.log
                .push(format!("Interrupted response\n{}", self.partial));
        }
        s.logs.append(&mut self.log);
        let label = match self.kind {
            Job::Build(..) => "Native build",
            Job::Generate => "Refine",
            Job::Reinspect => "Reinspect",
            Job::Check => "Lean",
            Job::Chat(_) => "Chat",
            Job::Shell(_) => "Shell",
            Job::Rebind(_) => "Rebind",
            Job::Update(_) => "Update",
        };
        match result {
            Err(e) => {
                if self.kind == Job::Check {
                    // @arch state check-status: Unchecked -> Unchecked: the check could not finish
                    s.checked = None;
                }
                let edited = s.logs.iter().rev().take_while(|m| !m.starts_with("› "));
                let lost = if matches!(self.kind, Job::Chat(_))
                    && edited
                        .into_iter()
                        .any(|m| m == "Lean edit" || m.starts_with("Intent "))
                {
                    " · edits discarded"
                } else {
                    ""
                };
                s.logs.push(clean(&format!("× {label} · {e:#}{lost}")));
                format!("{label} · error")
            }
            Ok(Response::Built(receipt)) => {
                s.logs.push(format!(
                    "Local build · {} · {} linked theorems audited",
                    receipt.directory,
                    receipt.linked_theorems.len()
                ));
                label.into()
            }
            Ok(Response::Shell(output)) => {
                s.logs.push(format!("Shell output\n{output}"));
                label.into()
            }
            Ok(Response::Updated(_)) => label.into(),
            Ok(Response::Bound(doc, compiled)) => {
                let label = doc
                    .user_bindings()
                    .find(|b| {
                        matches!(self.kind, Job::Rebind(t) if (t.start, t.end) == (b.start, b.end))
                    })
                    .map_or("Rebind".into(), |b| {
                        format!("Rebind · {} → {}", b.exact, b.declaration)
                    });
                s.doc = doc;
                s.checked = Some(compiled);
                if !s.doc.progress.empty() {
                    s.doc.progress.record(&s.doc.lean, s.checked, vec![]);
                }
                s.sample = None;
                label
            }
            Ok(Response::Chat(a)) => {
                let did = match (a.doc.spec != s.doc.spec, a.doc.lean != s.doc.lean) {
                    (true, true) => "edit intent and Lean",
                    (true, false) => "edit intent",
                    (false, true) => "edit Lean",
                    _ if a.doc != s.doc => "edit links",
                    _ if a.proposals.iter().any(|p| !s.proposals.contains(p)) => "propose intent",
                    _ => "reply",
                };
                if a.doc != s.doc {
                    s.sample = None;
                }
                s.doc = a.doc;
                s.checked = a.checked;
                s.proposals = a.proposals;
                s.logs.push(signed(self.agent, &clean(&a.text)));
                // Last, so the newest thing on screen is what needs attention.
                s.logs.extend(a.review.map(|r| clean(&r)));
                format!("◆ {} · {did}", self.agent)
            }
            Ok(Response::Verification(out)) => {
                // @arch state check-status: [*] -> Unchecked: open
                // @arch state check-status: Unchecked -> Passed: Lean accepts the file
                // @arch state check-status: Unchecked -> Failed: Lean rejects it
                let old = s.doc.clone();
                s.doc.apply_outcome(&out);
                s.checked = if out.progress.empty() {
                    // Without a verdict, such as after a memory stop, nothing was checked.
                    (out.compiled || out.diagnostics.starts_with("Lean failed"))
                        .then_some(out.compiled)
                } else {
                    out.progress.checked(&out.lean)
                };
                if out.lean.trim().is_empty() && !s.doc.progress.empty() {
                    s.logs.push(clean(&format!("Next · {}", s.doc.next_step())));
                    return "Clarify intent".into();
                }
                let status = match s.checked {
                    Some(true) => "passed",
                    Some(false) => "failed",
                    None => "gave no verdict",
                };
                s.logs.push(format!(
                    "{} Lean {status}\n{}",
                    if out.compiled { "✓" } else { "×" },
                    out.diagnostics
                ));
                if self.kind == Job::Generate {
                    s.cursor[1] = 0;
                    s.edits = 0;
                    s.folds = 0;
                    s.sample = enabled.then_some((old, out));
                }
                let next = if s.checked == Some(false) && s.doc.progress.empty() {
                    "Lean failed · /fix repairs the first error".into()
                } else {
                    s.doc.next_step()
                };
                if !next.is_empty() {
                    s.logs.push(clean(&format!("Next · {next}")));
                }
                if matches!(self.kind, Job::Generate | Job::Reinspect) {
                    format!("{label} · {} · {status}", self.agent)
                } else {
                    format!("{label} · {status}")
                }
            }
        }
    }
}

impl Desk {
    fn mouse(&mut self, m: MouseEvent) {
        let pos = (m.column, m.row).into();
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(&(_, h)) = self.hits.iter().find(|(r, _)| r.contains(pos)) {
                    if matches!(h, Hit::Panel(0)) && self.areas[2].contains(pos) {
                        let r = self.areas[2];
                        self.editors[2].place(
                            usize::from(r.width.saturating_sub(6)),
                            usize::from(m.column.saturating_sub(r.x + 4)),
                            self.chat_top + usize::from(m.row.saturating_sub(r.y + 1)),
                        );
                    }
                    self.hit(h)
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let up = m.kind == MouseEventKind::ScrollUp;
                if let Some(i) = self.areas.iter().position(|r| r.contains(pos)) {
                    if i == 4 {
                        self.suggestion_start = self
                            .suggestion_start
                            .saturating_add_signed(if up { -1 } else { 1 });
                    } else if i == 2 {
                        self.editors[2].scroll_lines(
                            usize::from(self.areas[2].width.saturating_sub(6)),
                            if up { -3 } else { 3 },
                        );
                    } else if i == 3 {
                        self.scroll = self.scroll.saturating_add_signed(if up { 3 } else { -3 });
                    } else {
                        self.manual[i] = true;
                        self.viewport[i] =
                            self.viewport[i].saturating_add_signed(if up { -3 } else { 3 });
                    }
                }
            }
            _ => {}
        }
    }
}

// @arch node: Start each project with its own editors, history, evidence and agent context
fn open_project(path: &Path, saved: &Document) -> Result<(Desk, Project)> {
    let mut d = Desk {
        editors: std::array::from_fn(|_| Editor::configured()),
        ..Desk::default()
    };
    let id = saved.id.clone();
    d.path = Some(path.to_owned());
    d.workflow = saved.workflow.clone();
    d.progress = saved.progress.clone();
    d.checked = d.progress.checked(&saved.lean);
    d.bindings = saved.editable_bindings();
    for (e, s) in d.editors.iter_mut().zip([&saved.spec, &saved.lean]) {
        e.text = s.chars().collect()
    }
    d.log("Write your intent · ^R refine · ^D check Lean · ^J ask the agent · / commands");
    // @arch step history 10: spec::view -> spec::project: open(path, document)
    let mut project = Project::open(path, &d.snapshot(&id))?;
    d.restore(project.checkout(project.head)?, saved);
    d.load_prompts(&project)?;
    let mut current = saved.clone();
    current.sync();
    d.notice = if current == *saved {
        String::new()
    } else {
        "Links updated · ^S writes them to the file".into()
    };

    d.project_name = clean(&path.file_name().unwrap_or_default().to_string_lossy());
    Ok((d, project))
}

// @arch node: Put a question in the history, then start the agent on that revision
fn ask_agent(
    d: &mut Desk,
    project: &mut Project,
    path: &Path,
    id: &str,
    question: String,
) -> Result<Work> {
    d.log(format!("› {}", question.trim()));
    d.notice.clear();
    let state = d.snapshot(id);
    // @arch step spec-chat 15: spec::view -> spec::project: record the question
    project.record(project.head, "You · chat", &state, true)?;
    Ok(Work::start(
        path,
        project.head,
        Job::Chat(path.to_owned()),
        state,
    ))
}

// @arch node: The event loop: draw, poll jobs, apply one event, record the edit
// @arch io user: Keys, pastes and mouse events
async fn session(
    terminal: &mut ratatui::DefaultTerminal,
    path: Option<PathBuf>,
    mut saved: Document,
) -> Result<()> {
    // Nothing else can have opened a name claimed here, so an unused draft is safe to delete.
    let mut fresh = path.is_none();
    let mut path = match path {
        Some(path) => std::path::absolute(path)?,
        None => Project::draft(Path::new("."))?,
    };
    let (mut d, mut project) = open_project(&path, &saved)?;
    let mut id = saved.id.clone();
    let mut picker: Option<projects::Picker> = None;
    let mut last_view = None;
    let mut jobs: Vec<Work> = vec![];
    let mut typing = None;
    let mut setup = Modal::first_run();
    suggest::warm();
    let mut offered = false;
    let enabled = !std::env::var("ENDO_FEEDBACK").is_ok_and(|s| s.eq_ignore_ascii_case("off"));
    loop {
        // A new head already contains its starting view. Coalesce a drag until mouse-up.
        if !d.sizes.dragging() {
            let current = (project.head, d.focus, d.view_state());
            if last_view.is_some_and(|previous: (i64, usize, ViewState)| {
                previous.0 == project.head && previous != current
            }) {
                project.remember_view(d.focus, current.2)?;
            }
            last_view = None;
        }
        d.live.clear();
        d.live.extend(d.card.clone());
        let mut i = 0;
        while i < jobs.len() {
            if let Some(result) = jobs[i].poll() {
                let mut work = jobs.remove(i);
                let chat = matches!(work.kind, Job::Chat(_));
                work.commit(result, enabled, &mut project, &mut d, &saved)?;
                if chat {
                    if let Some(c) = d.conversation.as_mut() {
                        c.refresh(&project)?;
                    }
                }
                typing = None;
            } else {
                if jobs[i].base == project.head {
                    d.live.extend(jobs[i].log.iter().cloned());
                    if !jobs[i].partial.is_empty() {
                        let partial = &jobs[i].partial;
                        d.live.push(if matches!(jobs[i].kind, Job::Chat(_)) {
                            signed(&format!("{} · typing", jobs[i].agent), partial)
                        } else {
                            format!("Streaming\n{partial}")
                        });
                    }
                }
                i += 1;
            }
        }
        d.model = inference::label();
        if let Some(notice) = Modal::tick(&mut setup, &mut offered) {
            d.notice = notice;
        }
        d.setup = crate::toolchain::progress().unwrap_or_default();
        d.head = project.head;
        let before = d.doc(&id);
        let ds = before.declarations();
        d.update_preview(&project)?;
        terminal.draw(|f| {
            d.draw(f, &ds, !jobs.is_empty());
            if d.diagram.is_some() {
                d.workflow_modal(
                    f,
                    &before,
                    &path,
                    jobs.iter()
                        .rev()
                        .find(|j| j.base == project.head && j.flow.is_some()),
                );
            }
            if d.conversation.is_some() {
                d.chat_history(f);
            }
            if let Some(p) = &mut picker {
                p.draw(f);
            }
            if let Some(m) = &mut setup {
                m.draw(f);
            }
        })?;
        if !poll(Duration::from_millis(if jobs.is_empty() {
            500
        } else {
            40
        }))? {
            continue;
        }
        last_view.get_or_insert_with(|| (project.head, d.focus, d.view_state()));
        let raw = read()?;
        if setup.as_ref().is_some_and(Modal::visible) {
            if let Some(notice) = Modal::input(&mut setup, &raw) {
                d.notice = notice;
            }
            continue;
        }
        if d.conversation.is_some() {
            let event = d.input(raw);
            d.chat_history_event(event, &project)?;
            continue;
        }
        if d.diagram.is_some() {
            typing = None;
            let raw = d.input(raw);
            if let Event::Key(k) = raw {
                if jobs.is_empty() {
                    if k.kind == KeyEventKind::Press
                        && k.code == KeyCode::Char('x')
                        && k.modifiers.is_empty()
                    {
                        d.diagram
                            .as_mut()
                            .unwrap()
                            .run_binary(terminal, &before, &path)?;
                    } else if let Some(job) = d.workflow_key(k, &before, &path) {
                        d.diagram = Some(diagram::Diagram::default());
                        jobs.push(Work::start(&path, project.head, job, d.snapshot(&id)));
                    }
                } else {
                    d.diagram_event(raw);
                }
            } else {
                d.diagram_event(raw);
            }
            continue;
        }
        if let Some(p) = &mut picker {
            match p.input(raw) {
                projects::Action::Stay => {}
                projects::Action::Cancel => picker = None,
                projects::Action::Open => match p.choose().and_then(|next| {
                    let doc = Document::read(&next)?;
                    let (desk, db) = open_project(&next, &doc)?;
                    Ok((next, doc, desk, db))
                }) {
                    Ok((next, doc, desk, db)) => {
                        let left = std::mem::replace(&mut project, db);
                        if std::mem::take(&mut fresh) {
                            left.discard_blank(&path)?;
                        }
                        (path, saved, d) = (next, doc, desk);
                        id = saved.id.clone();
                        last_view = None;
                        typing = None;
                        picker = None;
                    }
                    Err(e) => p.error = clean(&e.to_string()),
                },
            }
            continue;
        }
        if d.dialog.is_some() {
            if let Some((target, instruction)) = d.dialog_event(raw) {
                d.notice.clear();
                d.scroll = 0;
                d.show_tab(0);
                jobs.push(Work::launch(
                    &path,
                    project.head,
                    Job::Rebind(target),
                    d.snapshot(&id),
                    instruction,
                ));
            }
            continue;
        }
        if !d.rating && !d.quit && d.resize_event(&raw) {
            continue;
        }
        if let Event::Mouse(m) = &raw {
            if m.kind == MouseEventKind::Down(MouseButton::Right)
                && d.graph.is_empty()
                && !d.rating
                && !d.quit
            {
                typing = None;
                d.right_click(*m, &ds);
                continue;
            }
        }
        let keyboard = matches!(raw, Event::Key(_));
        let event = d.input(raw);
        if matches!(event,Event::Key(k) if k.kind==KeyEventKind::Release) {
            continue;
        }
        if !d.graph.is_empty() {
            if let Some(n) = d.graph_event(event, &project)? {
                d.expanded.clear();
                d.restore(project.checkout(n)?, &saved)
            }
            continue;
        }
        if d.rating {
            if let Event::Key(k) = event {
                match k.code {
                    KeyCode::Esc => {
                        d.rating = false;
                        d.model_score = None
                    }
                    KeyCode::Char(c @ '0'..='3') => {
                        let n = c as u8 - b'0';
                        if let Some(m) = d.model_score.take() {
                            d.notice = match feedback(&d, &id, m, n) {
                                Ok(_) => "Saved local feedback".into(),
                                Err(e) => clean(&e.to_string()),
                            };
                            d.rating = false;
                        } else {
                            d.model_score = Some(n)
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }
        let mut event = event;
        let mut keyboard = keyboard;
        // Paging reads a long card. Any other key puts it away.
        if matches!(event, Event::Paste(_))
            || matches!(event, Event::Key(k) if !matches!(k.code, KeyCode::PageUp | KeyCode::PageDown))
        {
            d.card = None;
        }
        if let Event::Key(k) = event {
            let typed = if d.quit {
                compose::Typed::Pass
            } else {
                d.compose(k, keyboard)
            };
            match typed {
                compose::Typed::Pass => {}
                compose::Typed::Done => {
                    typing = None;
                    continue;
                }
                compose::Typed::Press(k) => (event, keyboard) = (Event::Key(k), false),
                compose::Typed::Record(label) => {
                    typing = None;
                    project.record(project.head, label, &d.snapshot(&id), true)?;
                    continue;
                }
                compose::Typed::Update(staging) => {
                    typing = None;
                    if jobs.iter().any(|j| j.kind != Job::Check) {
                        d.notice = "Busy · draft kept".into();
                        continue;
                    }
                    d.editors[2].take();
                    d.notice.clear();
                    d.scroll = 0;
                    jobs.push(Work::start(
                        &path,
                        project.head,
                        Job::Update(staging),
                        d.snapshot(&id),
                    ));
                    continue;
                }
            }
        }
        if !d.quit
            && matches!(event,Event::Key(k) if k.code==KeyCode::Char('o') && k.modifiers.contains(KeyModifiers::CONTROL))
        {
            if !jobs.is_empty() {
                d.notice = "Wait for the job or press Esc to stop it".into();
            } else if !d.editors[2].text.is_empty() {
                d.notice = "Send or clear the chat draft before switching".into();
            } else {
                match projects::Picker::new(&path) {
                    Ok(p) => picker = Some(p),
                    Err(e) => d.notice = clean(&e.to_string()),
                }
            }
            continue;
        }
        let event = match event {
            Event::Key(k) if keyboard && !(d.quit && k.code == KeyCode::Esc) => {
                Event::Key(d.editor_key(k))
            }
            other => other,
        };
        let discard = d.quit;
        let text = matches!(
            event,
            Event::Key(KeyEvent {
                code: KeyCode::Char(_) | KeyCode::Backspace,
                ..
            })
        );
        let text =
            text && !matches!(event,Event::Key(k) if k.modifiers.contains(KeyModifiers::CONTROL));
        if !text {
            typing = None
        }
        if matches!(event, Event::Key(_) | Event::Paste(_)) {
            d.quit = false
        }
        let mapped_edit = matches!(
            event,
            Event::Key(KeyEvent {
                code: KeyCode::Null,
                ..
            })
        );
        // Moving away puts what is unclear first again. Moving to the end of a line asks for ideas.
        let moved = match &event {
            Event::Key(k) => k.code != KeyCode::Null,
            Event::Mouse(m) => matches!(m.kind, MouseEventKind::Down(_)),
            _ => false,
        };
        let to_end = matches!(&event, Event::Key(k) if k.code == KeyCode::End);
        match event {
            Event::Mouse(m) => d.mouse(m),
            Event::Paste(s) => d.edit(KeyCode::Null, Some(s)),
            Event::Key(k)
                if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('k') =>
            {
                d.bind(&before, &ds)
            }
            Event::Key(k)
                if k.modifiers.contains(KeyModifiers::CONTROL)
                    && k.code == KeyCode::Char('x')
                    && d.bottom == 3 =>
            {
                let n = d.bindings.len();
                d.bindings.retain(|b| b.target(&before, &ds).is_some());
                d.notice = format!("Removed {} stale links", n - d.bindings.len());
            }
            Event::Key(k)
                if k.modifiers.contains(KeyModifiers::CONTROL)
                    && k.code == KeyCode::Char('x')
                    && d.dismiss() =>
            {
                project.record(project.head, "Dismiss a proposal", &d.snapshot(&id), true)?;
                continue;
            }
            Event::Key(k) if k.modifiers.contains(KeyModifiers::CONTROL) => {
                typing = None;
                match k.code {
                    KeyCode::Char('_') if d.focus == 2 => d.editors[2].undo(),
                    KeyCode::Char('v') => d.diagram = Some(diagram::Diagram::default()),
                    KeyCode::Char('t') => d.show_tab((d.bottom + 1) % 4),
                    KeyCode::Char('l') => d.toggle_split(),
                    KeyCode::Char('u') if !d.suggestions.is_empty() => {
                        let i = d.picked.map_or(0, |i| (i + 1) % d.suggestions.len());
                        d.pick(i);
                        d.suggestion_start = i;
                    }
                    KeyCode::Char('h') => {
                        d.graph = project.graph()?;
                        d.selected = d
                            .graph
                            .iter()
                            .position(|(id, _)| *id == project.head)
                            .unwrap_or_default();
                    }
                    KeyCode::Char('w') => {
                        if let Some(i) = d.last_group {
                            d.toggle_log(i);
                        }
                    }
                    KeyCode::Char('j') => {
                        d.show_tab(0);
                        d.focus = 2;
                        d.manual[2] = false;
                    }
                    KeyCode::Char('r' | 'd') => {
                        // @arch step generate 10: user -> spec::view: Ctrl+R
                        let generate = k.code == KeyCode::Char('r');
                        if generate {
                            d.show_tab(0);
                        }
                        if jobs.iter().any(|j| (j.kind != Job::Check) == generate) {
                            d.notice = "Already running · Esc stops most recent".into();
                        } else if generate && d.checked == Some(false) {
                            // Refining a file that fails starts with the failure.
                            let question = "/fix".into();
                            jobs.push(ask_agent(&mut d, &mut project, &path, &id, question)?);
                        } else {
                            d.notice.clear();
                            if generate {
                                d.diagram = Some(diagram::Diagram::default());
                            }
                            d.scroll = 0;
                            jobs.push(Work::start(
                                &path,
                                project.head,
                                if generate { Job::Generate } else { Job::Check },
                                d.snapshot(&id),
                            ));
                        }
                    }
                    KeyCode::Char('q' | 'c') => {
                        if !d.dirty || discard {
                            for mut work in jobs.drain(..) {
                                let result = work
                                    .poll()
                                    .unwrap_or_else(|| Err(anyhow::anyhow!("Stopped on quit")));
                                work.commit(result, enabled, &mut project, &mut d, &saved)?;
                            }
                            if fresh {
                                project.discard_blank(&path)?;
                            }
                            return Ok(());
                        } else {
                            d.quit = true
                        }
                    }
                    KeyCode::Char('s') => match project.export(&before, &path) {
                        Ok(()) => {
                            // @arch step history 100: opt Ctrl+S
                            // @arch step history 105: spec::view -> spec::project: export(document, path)
                            // @arch step history 130: end
                            saved = before;
                            d.dirty = false;
                            d.notice = "Saved".into()
                        }
                        Err(e) => d.notice = clean(&e.to_string()),
                    },
                    KeyCode::Char('z' | 'y') => {
                        // @arch step history 60: opt Ctrl+Z, Ctrl+Y or a pick in Ctrl+H
                        // @arch step history 70: spec::view -> spec::project: checkout(revision)
                        // @arch step history 90: end
                        d.cut = false;
                        if let Some(n) = project.adjacent(k.code == KeyCode::Char('y'))? {
                            d.expanded.clear();
                            d.restore(project.checkout(n)?, &saved);
                        }
                    }
                    KeyCode::Char('g') => {
                        if d.sample.is_some() {
                            d.rating = true
                        } else {
                            d.notice = "No feedback candidate".into()
                        }
                    }
                    _ => {}
                }
                continue;
            }
            Event::Key(k) => match k.code {
                KeyCode::F(10) if !discard => {
                    d.conversation = Some(transcript::Conversation::open(&project)?);
                }
                KeyCode::Esc if discard => {}
                KeyCode::Esc => {
                    if let Some(mut work) = jobs.pop() {
                        work.commit(
                            Err(anyhow::anyhow!("Cancelled")),
                            enabled,
                            &mut project,
                            &mut d,
                            &saved,
                        )?;
                        d.notice = "Cancelled".into()
                    } else {
                        d.picked = None;
                        d.drafting = false;
                    }
                }
                KeyCode::BackTab => {
                    if d.focus == 0 {
                        d.show_tab(1);
                    } else {
                        d.focus = 0;
                    }
                    d.manual[d.focus] = false
                }
                KeyCode::Tab => d.tab(&ds),
                KeyCode::PageUp => d.scroll = d.scroll.saturating_add(4),
                KeyCode::PageDown => d.scroll = d.scroll.saturating_sub(4),
                KeyCode::Enter if d.focus == 2 && k.modifiers.is_empty() => {
                    d.focus = 2;
                    // @arch step spec-chat 10: user -> spec::view: Ctrl+J, a message, Enter
                    let question = d.editors[2].string();
                    if jobs.iter().any(|j| j.kind != Job::Check) {
                        d.notice = "Busy · draft kept".into();
                    } else if let Some(command) = question.strip_prefix('!') {
                        let command = command.trim();
                        if command.is_empty() {
                            d.notice = "Type a command after !".into();
                            continue;
                        }
                        d.editors[2].take();
                        d.notice.clear();
                        d.scroll = 0;
                        // @arch step spec-shell 10: user -> spec::view: enter !command in Agent
                        jobs.push(Work::shell(project.head, d.snapshot(&id), &path, command));
                    } else if !question.trim().is_empty() {
                        d.editors[2].take();
                        let prompt = clean(question.trim());
                        if d.editors[2].hist.last() != Some(&prompt) {
                            d.editors[2].hist.push(prompt);
                        }
                        jobs.push(ask_agent(&mut d, &mut project, &path, &id, question)?);
                    }
                }
                KeyCode::Null => {}
                code => d.edit(code, None),
            },
            _ => {}
        }
        let edited = d.editors[0].string();
        if edited != before.spec {
            let mut revised = before.clone();
            revised.revise_intent(edited);
            d.bindings = revised.editable_bindings();
            d.picked = None;
            d.drafting = d.focus == 0;
            d.suggestion_start = 0;
            d.workflow = revised.workflow;
            d.progress = revised.progress;
            d.checked = None;
        } else if moved {
            d.drafting = to_end && d.focus == 0;
        }
        if d.doc(&id) != before {
            // @arch state check-status: Passed -> Unchecked: edit
            // @arch state check-status: Failed -> Unchecked: edit
            if mapped_edit {
                d.checked = None;
                d.edits += 1;
            }
            let state = d.snapshot(&id);
            d.dirty = state.doc != saved;
            let (name, source) = if d.focus == 0 {
                ("Intent", &state.doc.spec)
            } else {
                ("Lean", &state.doc.lean)
            };
            let label = if before.spec == state.doc.spec && before.lean == state.doc.lean {
                "Edit intent links".into()
            } else {
                format!(
                    "{name} · {}",
                    clean(source)
                        .lines()
                        .next()
                        .unwrap_or("")
                        .chars()
                        .take(42)
                        .collect::<String>()
                )
            };
            let now = std::time::Instant::now();
            // @arch step history 30: loop each edit
            // @arch step history 40: spec::view -> spec::project: record, or amend_typing within 750 ms
            // @arch step history 50: end
            if text
                && typing.is_some_and(|(p, last)| {
                    p == d.focus && now.duration_since(last) < Duration::from_millis(750)
                })
            {
                project.amend_typing(&label, &state)?;
            } else {
                project.record(project.head, &label, &state, true)?;
            }
            typing = text.then_some((d.focus, now));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_follows_the_revision_without_extra_undo_steps() -> Result<()> {
        let mut d = Desk::default();
        let saved = d.doc("");
        let mut project = Project::new(Path::new("layout"), &d.snapshot(""))?;
        let first = project.head;
        d.toggle_split();
        d.show_tab(1);
        d.sizes.panes.lean = Some(0.65);
        project.remember_view(d.focus, d.view_state())?;
        assert_eq!(project.graph()?.len(), 1);
        d.editors[1].set("def n := 0");
        let second = project.record(first, "edit", &d.snapshot(""), true)?;
        d.toggle_split();
        d.show_tab(2);
        project.remember_view(d.focus, d.view_state())?;
        d.restore(project.checkout(first)?, &saved);
        assert!(d.split && !d.dirty);
        assert_eq!((d.bottom, d.focus, d.sizes.panes.lean), (1, 1, Some(0.65)));
        assert!(d.doc("") == saved);
        d.restore(project.checkout(second)?, &saved);
        assert!(!d.split && d.dirty);
        assert_eq!((d.bottom, d.focus), (2, 0));
        assert_eq!(project.graph()?.len(), 2);
        let mut legacy = json!(d.snapshot(""));
        legacy.as_object_mut().unwrap().remove("view");
        legacy["focus"] = json!(1);
        d.restore(serde_json::from_value(legacy)?, &saved);
        assert!(!d.split && d.bottom == 1);
        Ok(())
    }
    #[test]
    fn cursor_and_mouse_follow_folded_unicode_links() {
        let mut d = Desk::default();
        d.editors[0].set("∀ x, double x");
        d.editors[1]
            .set("def twice (x : Nat) := -- @spec double\n  x + x\nexample : twice 0 = 0 := rfl");
        d.select(1, 0);
        let ds = d.doc("").declarations();
        for (w, h) in [(12, 5), (51, 20), (128, 32)] {
            let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            t.draw(|f| d.draw(f, &ds, false)).unwrap();
        }
        assert!(!d.vertical.iter().any(|&(i, _, _)| i == 40));
        let h = d
            .hits
            .iter()
            .find(|(_, h)| matches!(h, Hit::Jump(0)))
            .unwrap()
            .1;
        d.hit(h);
        assert!(d.open.contains(&0));
        d.tab(&ds);
        assert!(d.open.is_empty());
        d.select(0, 6);
        d.tab(&ds);
        assert!(d.open.contains(&0));
        d.checked = Some(true);
        d.edit(KeyCode::Char('x'), None);
        assert!(d.checked.is_none() && d.dirty);
    }
}

#[cfg(test)]
#[test]
fn demo_renders_linked_signatures() {
    let doc: Document =
        serde_json::from_str(include_str!("../../examples/double.spec.json")).unwrap();
    let mut d = Desk::default();
    d.editors[0].set(&doc.spec);
    d.editors[1].set(&doc.lean);
    d.select(1, 0);
    d.log("Review assumptions and linked contracts.");
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(110, 21)).unwrap();
    t.draw(|f| d.draw(f, &doc.declarations(), false)).unwrap();
    let screen = t
        .backend()
        .buffer()
        .content
        .chunks(110)
        .map(|r| r.iter().map(|c| c.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");

    assert!(screen.contains("Double ↘ twice") && screen.contains("theorem twice_even"));
    assert!(!screen.contains("exact ⟨n"));
}

#[cfg(test)]
mod interaction {
    use super::*;
    use ratatui::backend::TestBackend;

    fn mouse(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
        MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }
    }

    #[test]
    fn click_focus_scroll_and_selection_follow_the_viewport() {
        let mut d = Desk::default();
        d.editors[0].set(&"linked word\n".repeat(40));
        d.editors[1].set("def x := 1 -- @spec linked");
        d.select(0, 0);
        let ds = d.doc("").declarations();
        let mut t = Terminal::new(TestBackend::new(120, 24)).unwrap();
        t.draw(|f| d.draw(f, &ds, true)).unwrap();
        let b = t.backend().buffer();
        assert_ne!(b[(5, 2)].bg, theme().pending);
        assert_ne!(b[(5, 2)].bg, b[(5, 3)].bg);
        d.select(1, 0);
        d.mouse(mouse(MouseEventKind::Down(MouseButton::Left), 6, 2));
        assert_eq!((d.focus, d.editors[0].cur), (0, 1));
        d.mouse(mouse(MouseEventKind::ScrollDown, 6, 2));
        t.draw(|f| d.draw(f, &ds, true)).unwrap();
        assert_eq!(d.viewport[0], 3);
        d.mouse(mouse(MouseEventKind::Down(MouseButton::Left), 5, 2));
        assert_eq!(d.editors[0].cur, 36);
        d.show_tab(0);
        t.draw(|f| d.draw(f, &ds, false)).unwrap();
        d.mouse(mouse(MouseEventKind::ScrollUp, 118, d.areas[3].y));
        assert_eq!(d.scroll, 3);
        d.select(1, 0);
        d.mouse(mouse(MouseEventKind::Down(MouseButton::Left), 2, 2));
        assert_eq!(d.focus, 0);
    }

    #[tokio::test]
    async fn late_generation_is_a_sibling_and_never_leaks_into_new_inference() {
        let mut d = Desk::default();
        let saved = d.doc("");
        let mut p = Project::new(Path::new("demo"), &d.snapshot("")).unwrap();
        d.edit(KeyCode::Char('x'), None);
        let base = p.record(p.head, "intent", &d.snapshot(""), true).unwrap();
        let mut task = Work {
            base,
            kind: Job::Generate,
            state: d.snapshot(""),
            log: vec!["only old branch".into()],
            partial: String::new(),
            flow: None,
            agent: "Endo",
            rx: mpsc::unbounded_channel().1,
            task: tokio::spawn(std::future::pending()),
        };
        d.edit(KeyCode::Char('y'), None);
        let edited = p.record(base, "changed", &d.snapshot(""), true).unwrap();
        let response = Outcome {
            refreshed_bindings: None,
            progress: Default::default(),
            claims: vec![],
            lean: "def x := 1".into(),
            compiled: true,
            diagnostics: "accepted".into(),
            request_id: None,
            properties: String::new(),
            env: "test".into(),
        };
        task.commit(
            Ok(Response::Verification(response)),
            true,
            &mut p,
            &mut d,
            &saved,
        )
        .unwrap();
        assert_eq!(p.head, edited);
        assert_eq!(d.doc("").spec, "xy");
        assert!(d.doc("").lean.is_empty() && d.checked.is_none() && d.logs.is_empty());
        d.restore(p.checkout(edited + 1).unwrap(), &saved);
        assert_eq!(d.doc("").spec, "x");
        assert_eq!(d.doc("").lean, "def x := 1");
        assert!(d.sample.is_some() && d.snapshot("").context().contains("only old branch"));
        d.restore(
            p.checkout(p.adjacent(false).unwrap().unwrap()).unwrap(),
            &saved,
        );
        assert!(d.sample.is_none() && d.snapshot("").context().is_empty());
        assert!(d.doc("").lean.is_empty() && d.checked.is_none());
        d.restore(
            p.checkout(p.adjacent(true).unwrap().unwrap()).unwrap(),
            &saved,
        );
        assert!(d.snapshot("").context().contains("accepted"));
        assert_eq!(d.checked, Some(true));
    }

    #[tokio::test]
    async fn shell_output_stays_in_history_without_replaying_or_changing_lean() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.spec.json");
        let mut d = Desk {
            checked: Some(true),
            ..Desk::default()
        };
        let saved = d.doc("");
        let mut project = Project::new(&path, &d.snapshot(""))?;
        let first = project.head;
        let mut work = Work::shell(
            first,
            d.snapshot(""),
            &path,
            "printf x >> marker; cat marker",
        );
        (&mut work.task).await?;
        let result = work.poll().expect("command finished");
        work.commit(result, false, &mut project, &mut d, &saved)?;
        let second = project.head;
        assert!(d.snapshot("").context().contains("Shell output\nx"));
        assert!(d.doc("") == saved && !d.dirty && d.checked == Some(true));
        d.restore(project.checkout(first)?, &saved);
        assert!(d.logs.is_empty());
        d.restore(project.checkout(second)?, &saved);
        assert!(d.snapshot("").context().contains("Shell output\nx"));
        assert_eq!(std::fs::read_to_string(dir.path().join("marker"))?, "x");
        Ok(())
    }

    #[tokio::test]
    async fn an_update_reports_in_agent_without_a_revision() -> Result<()> {
        let mut d = Desk::default();
        let saved = d.doc("");
        let mut project = Project::new(Path::new("update"), &d.snapshot(""))?;
        let head = project.head;
        for (result, log, notice) in [
            (Ok(Response::Updated(true)), "⟳ step", "start Endo again"),
            (Ok(Response::Updated(false)), "⟳ step", ""),
            (Err(anyhow::anyhow!("offline")), "× Update · offline", ""),
        ] {
            d.notice.clear();
            let mut work = Work {
                base: head,
                kind: Job::Update(true),
                state: d.snapshot(""),
                log: vec!["⟳ step".into()],
                partial: String::new(),
                flow: None,
                agent: "Endo",
                rx: mpsc::unbounded_channel().1,
                task: tokio::spawn(std::future::pending()),
            };
            work.commit(result, false, &mut project, &mut d, &saved)?;
            assert_eq!(d.logs.last().unwrap(), log);
            assert!(d.notice.contains(notice) && d.notice.is_empty() == notice.is_empty());
        }
        assert!(project.head == head && d.doc("") == saved);
        Ok(())
    }

    #[tokio::test]
    async fn chat_click_reply_undo_and_draft_preserve_verification() -> Result<()> {
        let mut d = Desk {
            checked: Some(true),
            ..Desk::default()
        };
        let saved = d.doc("");
        let mut p = Project::new(Path::new("chat"), &d.snapshot(""))?;
        let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(120, 32))?;
        terminal.draw(|f| d.draw(f, &[], false))?;
        let chat = d.areas[2];
        d.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: chat.x + 5,
            row: chat.y + 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(d.focus, 2);
        d.log("› Why?");
        let state = d.snapshot("");
        let base = p.record(1, "question", &state, true)?;
        let mut work = Work {
            base,
            kind: Job::Chat(PathBuf::new()),
            state,
            log: vec![],
            partial: String::new(),
            flow: None,
            agent: "Endo",
            rx: mpsc::unbounded_channel().1,
            task: tokio::spawn(std::future::pending()),
        };
        d.edit(KeyCode::Char('x'), None);
        work.commit(
            Ok(Response::Chat(Answer {
                text: "Reason".into(),
                doc: saved.clone(),
                checked: Some(true),
                review: None,
                proposals: vec![],
            })),
            true,
            &mut p,
            &mut d,
            &saved,
        )?;
        assert_eq!(d.editors[2].string(), "x");
        assert!(d.checked == Some(true) && !d.dirty && d.doc("") == saved);
        assert!(d.snapshot("").context().contains("Reason"));
        d.restore(p.checkout(base)?, &saved);
        assert_eq!(d.snapshot("").context(), "› Why?");
        d.restore(p.checkout(1)?, &saved);
        assert!(d.logs.is_empty());
        Ok(())
    }
    #[tokio::test]
    async fn agent_edits_are_one_revision_with_a_visible_warning() -> Result<()> {
        let mut d = Desk::default();
        d.editors[0].set("exit with 0 status");
        d.editors[1].set("def a := 0 -- @spec 0 status\n\ntheorem t : 1 = 1 := by\n  rfl");
        d.open.insert(2);
        let saved = d.doc("");
        let mut p = Project::new(Path::new("edit"), &d.snapshot(""))?;
        d.log("› return 1");
        let state = d.snapshot("");
        let base = p.record(p.head, "question", &state, true)?;
        let work = |log: &[&str]| Work {
            base,
            kind: Job::Chat(PathBuf::new()),
            state: d.snapshot(""),
            log: log.iter().map(|s| s.to_string()).collect(),
            partial: String::new(),
            flow: None,
            agent: "Endo",
            rx: mpsc::unbounded_channel().1,
            task: tokio::spawn(std::future::pending()),
        };
        let mut cancelled = work(&["Lean edit", "Change\n-a\n+b"]);
        let label = cancelled.finish(Err(anyhow::anyhow!("Cancelled")), false);
        assert_eq!(label, "Chat · error");
        assert!(cancelled
            .state
            .logs
            .last()
            .unwrap()
            .ends_with("edits discarded"));
        assert!(cancelled.state.doc == saved);

        let mut done = work(&["Lean edit", "Change\n-a\n+b", "✓ Lean passed\n"]);
        let mut doc = saved.clone();
        doc.lean = format!("-- header\n{}", doc.lean.replace(":= 0", ":= 1"));
        doc.sync();
        let review = impact::review(&saved, &doc, None);
        assert!(review.is_some());
        let answer = Answer {
            text: "Done".into(),
            doc: doc.clone(),
            checked: Some(true),
            review,
            proposals: vec![],
        };
        done.commit(Ok(Response::Chat(answer)), false, &mut p, &mut d, &saved)?;
        assert!(d.doc("") == doc && d.checked == Some(true) && d.dirty);
        assert_eq!(d.open, HashSet::from([1, 3]));
        assert!(p.graph()?.last().unwrap().1.contains("◆ Endo · edit Lean"));
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(140, 40))?;
        let ds = doc.declarations();
        t.draw(|f| d.draw(f, &ds, false))?;
        let screen: String = t
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        for s in [
            "⚠ Review intent · see Agent",
            "Edit Lean · passed",
            "0 status still reads the same",
        ] {
            assert!(screen.contains(s), "{s}");
        }
        d.restore(p.checkout(p.adjacent(false)?.unwrap())?, &saved);
        assert!(d.doc("") == saved);
        Ok(())
    }
}
