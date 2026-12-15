mod panels;
use super::project::{Project, Snapshot};
use super::*;
use crate::tui::{editor::Editor, highlight, theme::theme};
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
    Panel(usize),
    Suggestion(usize),
    Revision(usize),
    Move(usize, usize),
    Jump(usize),
    Fold(usize),
}

#[derive(Default)]
struct Desk {
    editors: [Editor; 3],
    focus: usize,
    open: HashSet<usize>,
    hits: Vec<(Rect, Hit)>,
    vertical: Vec<(usize, usize, usize)>,
    logs: Vec<String>,
    live: Vec<String>,
    notice: String,
    viewport: [usize; 3],
    manual: [bool; 3],
    areas: [Rect; 5],
    bottom: usize,
    suggestions: Vec<decision::Suggestion>,
    picked: Option<usize>,
    suggestion_start: usize,
    bindings: Vec<Binding>,
    graph: Vec<(i64, String)>,
    selected: usize,
    head: i64,
    scroll: u16,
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
        }
    }
    fn restore(&mut self, s: Snapshot, saved: &Document) {
        self.dirty = &s.doc != saved;
        self.bindings = s.doc.bindings;
        self.picked = None;
        self.suggestion_start = 0;
        if s.focus == 2 {
            self.bottom = 0;
        }
        self.checked = s.checked;
        self.sample = s.sample;
        self.edits = s.edits;
        self.folds = s.folds;
        self.logs = s.logs;
        self.scroll = 0;
        self.focus = s.focus.min(2);
        for (i, txt) in [s.doc.spec, s.doc.lean].into_iter().enumerate() {
            self.editors[i] = Editor::default();
            self.editors[i].text = txt.chars().collect();
            self.editors[i].cur = s.cursor[i].min(self.editors[i].text.len());
        }
        self.open.clear();
        self.manual = [false; 3];
        self.notice.clear();
        self.graph.clear();
    }
    fn doc(&self, id: &str) -> Document {
        Document {
            id: id.into(),
            spec: self.editors[0].string(),
            lean: self.editors[1].string(),
            bindings: self.bindings.clone(),
        }
    }
    fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(clean(&msg.into()));
        self.scroll = 0;
    }
    fn select(&mut self, p: usize, i: usize) {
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
            Hit::Panel(i) => self.show_tab(i),
            Hit::Suggestion(i) => self.pick(i),
            Hit::Revision(_) => (),
            Hit::Move(p, i) => self.select(p, i),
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
                self.focus = 1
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

    fn draw(&mut self, f: &mut Frame, ds: &[Decl], busy: bool) {
        self.hits.clear();
        self.vertical.clear();
        let t = theme();
        if !self.graph.is_empty() {
            self.history(f);
            return;
        }
        f.render_widget(Block::default().style(t.base()), f.area());
        let [top, body, help] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .areas(f.area());
        let [upper, bridge, lean, bottom] = Layout::vertical([
            Constraint::Percentage(27),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Percentage(36),
        ])
        .areas(body);
        let [nl, advice] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length((body.width / 3).max(24).min(body.width / 2)),
        ])
        .areas(upper);
        let [tabs, panel] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(bottom);
        let chat_height = if self.bottom != 0 {
            0
        } else if panel.height >= 13 {
            4
        } else {
            3
        };
        let [log, chat] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(chat_height)]).areas(panel);
        self.areas = [nl, lean, chat, log, advice];
        let next = decision::suggest(&self.editors[0].string(), ds);
        self.picked = self
            .picked
            .and_then(|i| self.suggestions.get(i))
            .and_then(|old| next.iter().position(|s| s == old));
        self.suggestions = next;
        self.tabs(f, tabs);
        self.suggestions_panel(f, advice);
        if self.bottom == 0 {
            self.pane(f, chat, 2, ds);
        }
        let (status, c) = match self.checked {
            Some(true) => ("● Lean passed", t.good),
            Some(false) => ("● Lean failed", t.bad),
            _ => ("○ unchecked", t.muted),
        };
        f.render_widget(
            Line::from(vec![
                Span::styled(" ∴ ENDO ", t.base().bg(t.neural).fg(t.on_pending).bold()),
                Span::styled("  SPEC   ╱   ", t.dim()),
                Span::styled(status, t.base().fg(c).bold()),
                Span::styled(format!("   ⑂ {} ", self.head), t.dim()),
                Span::styled(
                    if busy { " ◌ running  Esc stop " } else { "" },
                    t.base().fg(t.neural),
                ),
                Span::styled(self.notice.as_str(), t.base().fg(t.good)),
                Span::styled(if self.dirty { "   • unsaved" } else { "" }, t.dim()),
            ]),
            top,
        );
        self.pane(f, nl, 0, ds);
        self.pane(f, lean, 1, ds);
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
            let title = format!(" ◇ {} · {}  ↳ F4 bind ", s.term, s.question);
            let w = title.width().min(usize::from(bridge.width)) as u16;
            f.render_widget(
                Span::styled(title, t.base().fg(t.math).bg(t.panel).bold()),
                Rect::new(x, bridge.y, w, bridge.height),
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
            self.hits.push((area, Hit::Jump(d.line)));
            f.render_widget(
                Span::styled(label, t.base().bg(t.panel).fg(tint(i)).bold()),
                area,
            );
            x += w;
        }
        if x == bridge.x {
            f.render_widget(
                Span::styled(
                    "  ╰─ F5 to interpret   ·   or add -- @spec phrase in Lean",
                    t.dim(),
                ),
                bridge,
            )
        }
        let b = Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(t.dim())
            .title(Span::styled(
                [
                    " ◆ AGENT  /  ergo-1.0 ",
                    " ● LEAN DIAGNOSTICS ",
                    " ↗ INTENT LINKS · F9 clear stale ",
                ][self.bottom],
                t.base().fg(t.neural).bold(),
            ));
        let b = if log.height < 5 { Block::default() } else { b };
        let inner = b.inner(log);
        f.render_widget(b, log);
        if !inner.is_empty() {
            let mut lines = Vec::new();
            let messages = self.panel_messages(ds);
            for msg in &messages {
                let color = if msg.starts_with('›') {
                    t.math
                } else if msg.starts_with('×')
                    || msg.starts_with("Lean failed")
                    || msg.ends_with("unknown")
                {
                    t.bad
                } else if msg.starts_with('✓') || msg.contains("compiled") {
                    t.good
                } else if msg.starts_with('0') || msg.starts_with('L') {
                    t.lean
                } else {
                    t.neural
                };
                lines.push(Line::from(vec![
                    " ◆ ".fg(color),
                    Span::styled(
                        msg.lines().next().unwrap_or_default(),
                        t.base().fg(color).bold(),
                    ),
                ]));
                if let Some((_, tail)) = msg.split_once('\n') {
                    crate::tui::screen::answer(&mut lines, tail, t, inner.width as usize);
                }
                if inner.height > 4 {
                    lines.push(Line::raw(""));
                }
            }
            if inner.height > 4 {
                lines.pop();
            }
            let p = Paragraph::new(lines).wrap(Wrap { trim: false });
            let end = p
                .line_count(inner.width)
                .saturating_sub(inner.height.into())
                .min(65535) as u16;
            self.scroll = self.scroll.min(end);
            f.render_widget(p.scroll((end - self.scroll, 0)), inner);
        }
        let hint = if self.model_score.is_some() {
            "0–3 rate editor & SAVE training JSON locally  ·  Esc cancel"
        } else if self.rating {
            "Save ~/.endo/reviews training JSON with spec, candidate, edits & diagnostics?\n0–3 rate Ergo, then 0–3 rate editor  ·  Esc cancel"
        } else if self.quit {
            "History saved locally · ^S export JSON   ^Q again to quit"
        } else {
            " F2 tabs  F3 term  F4 bind  F5 generate  F6 check  F7 history  F8 chat\n Tab link/fold  ⇧Tab pane  ^Z undo  ^Y redo  ^S save  ^Q quit  ^G feedback"
        };
        f.render_widget(
            Paragraph::new(hint).style(t.base().bg(t.panel).fg(if self.rating || self.quit {
                t.lean
            } else {
                t.fg
            })),
            help,
        );
    }

    fn history(&mut self, f: &mut Frame) {
        let t = theme();
        let area = f.area();
        f.render_widget(ratatui::widgets::Clear, area);
        let block = Block::bordered()
            .title(" ⑂ PROJECT HISTORY    ↑↓ select · Enter restore · Esc close ")
            .style(t.base());
        let a = block.inner(area);
        f.render_widget(block, area);
        let start = self
            .selected
            .saturating_sub(a.height as usize / 2)
            .min(self.graph.len().saturating_sub(a.height as usize));
        for (off, (i, (id, label))) in self
            .graph
            .iter()
            .enumerate()
            .skip(start)
            .take(a.height.into())
            .enumerate()
        {
            let r = Rect::new(a.x, a.y + off as u16, a.width, 1);
            let style = if i == self.selected {
                t.base().fg(t.neural).bg(t.panel).bold()
            } else {
                t.base()
            };
            let prefix = if *id == self.head { "●" } else { " " };
            f.render_widget(Span::styled(format!(" {prefix} {label}"), style), r);
            self.hits.push((r, Hit::Revision(i)));
        }
    }

    fn pane(&mut self, f: &mut Frame, area: Rect, p: usize, ds: &[Decl]) {
        let t = theme();
        let active = p == self.focus;
        let accent = if p == 1 { t.lean } else { t.neural };
        let block = Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(t.base().fg(if active { accent } else { t.rule }))
            .title(Span::styled(
                if p == 2 {
                    " F8 CHAT · Enter send "
                } else if p == 0 {
                    " 01  INTENT "
                } else {
                    " 02  LEAN 4 "
                },
                t.base().fg(accent).bold(),
            ));
        let a = block.inner(area);
        f.render_widget(block, area);
        if a.width < 6 || a.height == 0 {
            return;
        }
        let e = &self.editors[p];
        let width = usize::from(a.width) - 5;
        let cells = e.cells(width);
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
        for (i, &(x, y)) in cells.iter().enumerate() {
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
            if !folded || decl.is_some_and(|j| ds[j].line == line && cells[line_start].1 == y) {
                if first || cells[i - 1].1 != y {
                    rows.push((i, line, decl, folded))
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
                let style = if let Some(j) = link {
                    t.base().fg(tint(j)).underlined().bold()
                } else if p == 0 && self.suggestions.iter().any(|s| s.span.contains(&k)) {
                    if self
                        .picked
                        .is_some_and(|i| self.suggestions[i].span.contains(&k))
                    {
                        t.base().fg(t.math).bold().underlined().reversed()
                    } else {
                        t.base().fg(t.math).underlined()
                    }
                } else {
                    styles.get(k).copied().unwrap_or_else(|| t.base())
                };
                let rect = Rect::new(x, y, (a.right() - x).min(2), 1);
                f.render_widget(Span::styled(ch.to_string(), style), rect);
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
        if active {
            if let Some((x, r)) = cursor.filter(|(_, r)| (start..start + height).contains(r)) {
                f.set_cursor_position((a.x + 4 + x as u16, a.y + (r - start) as u16));
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Job {
    Generate,
    Check,
    Chat,
}
enum Response {
    Verification(Outcome),
    Chat(String),
}
enum EventMsg {
    Log(String),
    Done(Result<Response>),
}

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
        "model":MODEL,"input":input,"candidate":outcome,"revision":d.doc(id),
        "revision_compiled":d.checked,"model_rating":model,"editor_rating":editor,
        "edits":d.edits,"fold_actions":d.folds}),
    )?;
    f.flush()?;
    Ok(f.keep()?.1)
}

pub(super) async fn run(path: PathBuf, doc: Document) -> Result<()> {
    crate::tui::theme::follow_system();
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

// Each task owns its input revision and transient log. A late result becomes
// another child of that revision instead of overwriting the active document.
struct Work {
    base: i64,
    kind: Job,
    state: Snapshot,
    log: Vec<String>,
    rx: mpsc::UnboundedReceiver<EventMsg>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Work {
    fn drop(&mut self) {
        self.task.abort()
    }
}

impl Work {
    fn start(base: i64, kind: Job, state: Snapshot) -> Self {
        let input = state.doc.clone();
        let (context, question) = if kind == Job::Chat {
            let (question, prior) = state.logs.split_last().expect("submitted chat question");
            (
                Snapshot::recent(prior),
                question.trim_start_matches("› ").to_owned(),
            )
        } else {
            (state.context(), String::new())
        };
        let (tx, rx) = mpsc::unbounded_channel();
        let task = tokio::spawn(async move {
            let log = |s| {
                let _ = tx.send(EventMsg::Log(s));
            };
            let result = match kind {
                Job::Chat => chat(input, context, question, log)
                    .await
                    .map(Response::Chat),
                _ => evaluate(input, kind == Job::Generate, context, log)
                    .await
                    .map(Response::Verification),
            };
            let _ = tx.send(EventMsg::Done(result));
        });
        Self {
            base,
            kind,
            state,
            log: vec![],
            rx,
            task,
        }
    }
    fn poll(&mut self) -> Option<Result<Response>> {
        loop {
            match self.rx.try_recv() {
                Ok(EventMsg::Log(msg)) => self.log.push(clean(&msg)),
                Ok(EventMsg::Done(r)) => return Some(r),
                Err(mpsc::error::TryRecvError::Empty) => return None,
                Err(_) => return Some(Err(anyhow::anyhow!("task stopped"))),
            }
        }
    }
    fn commit(
        &mut self,
        result: Result<Response>,
        enabled: bool,
        project: &mut Project,
        d: &mut Desk,
        saved: &Document,
    ) -> Result<()> {
        let label = self.finish(result, enabled);
        let follow = project.head == self.base && d.graph.is_empty() && !d.rating;

        if follow {
            let cursor = [d.editors[0].cur, d.editors[1].cur];
            self.state.cursor[0] = cursor[0];
            self.state.focus = d.focus;
            if self.kind != Job::Generate {
                self.state.cursor[1] = cursor[1]
            }
            project.record(self.base, &label, &self.state, true)?;
            let open = std::mem::take(&mut d.open);
            let manual = d.manual;
            d.restore(std::mem::take(&mut self.state), saved);
            if self.kind != Job::Generate {
                d.open = open;
                d.manual = manual
            }
        } else {
            let n = project.record(self.base, &label, &self.state, false)?;
            d.notice = format!("F7 · {label} on branch {n}");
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

    fn finish(&mut self, result: Result<Response>, enabled: bool) -> String {
        let s = &mut self.state;
        s.logs.append(&mut self.log);
        let label = match self.kind {
            Job::Generate => "Ergo",
            Job::Check => "Lean",
            Job::Chat => "Chat",
        };
        match result {
            Err(e) => {
                if self.kind == Job::Check {
                    s.checked = None;
                }
                s.logs.push(clean(&format!("× {label} · {e:#}")));
                format!("{label} · error")
            }
            Ok(Response::Chat(answer)) => {
                s.logs.push(format!("Ergo\n{}", clean(&answer)));
                "Ergo · reply".into()
            }
            Ok(Response::Verification(out)) => {
                s.checked = Some(out.compiled);
                let status = if out.compiled { "passed" } else { "failed" };
                s.logs.push(format!(
                    "{} Lean {status}\n{}",
                    if out.compiled { "✓" } else { "×" },
                    out.diagnostics
                ));
                if self.kind == Job::Generate {
                    let old = s.doc.clone();
                    s.doc.lean = out.lean.clone();
                    s.cursor[1] = 0;
                    s.edits = 0;
                    s.folds = 0;
                    s.sample = enabled.then_some((old, out));
                }
                format!("{label} · {status}")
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
    fn graph_event(&mut self, event: Event) -> Option<i64> {
        let mut choose = false;
        let step = match event {
            Event::Key(k) => match k.code {
                KeyCode::Esc | KeyCode::F(7) => {
                    self.graph.clear();
                    return None;
                }
                KeyCode::Enter => {
                    choose = true;
                    0
                }
                KeyCode::Up => -1,
                KeyCode::Down => 1,
                KeyCode::PageUp => -10,
                KeyCode::PageDown => 10,
                _ => 0,
            },
            Event::Mouse(m) => match m.kind {
                MouseEventKind::ScrollUp => -3,
                MouseEventKind::ScrollDown => 3,
                MouseEventKind::Down(MouseButton::Left) => {
                    if let Some((_, Hit::Revision(i))) = self
                        .hits
                        .iter()
                        .find(|(r, _)| r.contains((m.column, m.row).into()))
                    {
                        self.selected = *i;
                        choose = true;
                    }
                    0
                }
                _ => 0,
            },
            _ => 0,
        };
        self.selected = self
            .selected
            .saturating_add_signed(step)
            .min(self.graph.len() - 1);
        choose.then(|| self.graph[self.selected].0)
    }
}

async fn session(
    terminal: &mut ratatui::DefaultTerminal,
    path: PathBuf,
    mut saved: Document,
) -> Result<()> {
    let mut d = Desk::default();
    let id = saved.id.clone();
    d.bindings = saved.bindings.clone();
    for (e, s) in d.editors.iter_mut().zip([&saved.spec, &saved.lean]) {
        e.text = s.chars().collect()
    }
    d.log("Write a task, then F5 to synthesize. F6 checks only Lean.");
    let mut project = Project::open(&path, &d.snapshot(&id))?;
    d.restore(project.checkout(project.head)?, &saved);
    d.notice = clean(&path.file_name().unwrap_or_default().to_string_lossy());
    let mut jobs: Vec<Work> = vec![];
    let mut typing = None;
    let enabled = !std::env::var("ENDO_FEEDBACK").is_ok_and(|s| s.eq_ignore_ascii_case("off"));
    loop {
        d.live.clear();
        let mut i = 0;
        while i < jobs.len() {
            if let Some(result) = jobs[i].poll() {
                let mut work = jobs.remove(i);
                work.commit(result, enabled, &mut project, &mut d, &saved)?;
                typing = None;
            } else {
                if jobs[i].base == project.head {
                    d.live.extend(jobs[i].log.iter().cloned());
                }
                i += 1;
            }
        }
        d.head = project.head;
        let before = d.doc(&id);
        let ds = before.declarations();
        terminal.draw(|f| d.draw(f, &ds, !jobs.is_empty()))?;
        if !poll(Duration::from_millis(if jobs.is_empty() {
            500
        } else {
            80
        }))? {
            continue;
        }
        let event = read()?;
        if matches!(event,Event::Key(k) if k.kind==KeyEventKind::Release) {
            continue;
        }
        if !d.graph.is_empty() {
            if let Some(n) = d.graph_event(event) {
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
        let discard = d.quit;
        let text = matches!(
            event,
            Event::Key(KeyEvent {
                code: KeyCode::Char(_) | KeyCode::Backspace,
                ..
            })
        );
        if !text {
            typing = None
        }
        if matches!(event, Event::Key(_) | Event::Paste(_)) {
            d.quit = false
        }
        match event {
            Event::Mouse(m) => d.mouse(m),
            Event::Paste(s) => d.edit(KeyCode::Null, Some(s)),
            Event::Key(k) if k.modifiers.contains(KeyModifiers::CONTROL) => {
                typing = None;
                match k.code {
                    KeyCode::Char('q' | 'c') => {
                        if !d.dirty || discard {
                            for mut work in jobs.drain(..) {
                                let result = work
                                    .poll()
                                    .unwrap_or_else(|| Err(anyhow::anyhow!("Stopped on quit")));
                                work.commit(result, enabled, &mut project, &mut d, &saved)?;
                            }
                            return Ok(());
                        } else {
                            d.quit = true
                        }
                    }
                    KeyCode::Char('s') => match before.save(&path) {
                        Ok(()) => {
                            project.saved(&before)?;
                            saved = before;
                            d.dirty = false;
                            d.notice = "Saved".into()
                        }
                        Err(e) => d.notice = clean(&e.to_string()),
                    },
                    KeyCode::Char('z' | 'y') => {
                        if let Some(n) = project.adjacent(k.code == KeyCode::Char('y'))? {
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
                    }
                }
                KeyCode::BackTab => {
                    d.focus = usize::from(d.focus == 0);
                    d.manual[d.focus] = false
                }
                KeyCode::Tab => d.tab(&ds),
                KeyCode::PageUp => d.scroll = d.scroll.saturating_add(4),
                KeyCode::PageDown => d.scroll = d.scroll.saturating_sub(4),
                KeyCode::F(2) => d.show_tab((d.bottom + 1) % 3),
                KeyCode::F(3) if !d.suggestions.is_empty() => {
                    let i = d.picked.map_or(0, |i| (i + 1) % d.suggestions.len());
                    d.pick(i);
                    d.suggestion_start = i;
                }
                KeyCode::F(4) => d.bind(&before, &ds),
                KeyCode::F(9) if d.bottom == 2 => {
                    let n = d.bindings.len();
                    d.bindings.retain(|b| b.target(&before, &ds).is_some());
                    d.notice = format!("Removed {} stale links", n - d.bindings.len());
                }
                KeyCode::F(7) => {
                    d.graph = project.graph()?;
                    d.selected = d
                        .graph
                        .iter()
                        .position(|(id, _)| *id == project.head)
                        .unwrap_or_default();
                }
                KeyCode::F(8) => {
                    d.show_tab(0);
                    d.focus = 2;
                    d.manual[2] = false;
                }
                KeyCode::Enter if d.focus == 2 && k.modifiers.is_empty() => {
                    let question = d.editors[2].string();
                    if jobs.iter().any(|j| j.kind != Job::Check) {
                        d.notice = "Ergo busy · draft kept".into();
                    } else if !question.trim().is_empty() {
                        d.log(format!("› {}", question.trim()));
                        d.editors[2] = Editor::default();
                        d.notice.clear();
                        let state = d.snapshot(&id);
                        project.record(project.head, "You · chat", &state, true)?;
                        jobs.push(Work::start(project.head, Job::Chat, state));
                    }
                }
                KeyCode::F(5 | 6) => {
                    let generate = k.code == KeyCode::F(5);
                    if generate {
                        d.show_tab(0);
                    }
                    if jobs.iter().any(|j| (j.kind != Job::Check) == generate) {
                        d.notice = "Already running · Esc stops most recent".into();
                    } else {
                        d.notice.clear();
                        d.scroll = 0;
                        jobs.push(Work::start(
                            project.head,
                            if generate { Job::Generate } else { Job::Check },
                            d.snapshot(&id),
                        ));
                    }
                }
                code => d.edit(code, None),
            },
            _ => {}
        }
        let edited = d.editors[0].string();
        if edited != before.spec {
            binding::rebase(&mut d.bindings, &before.spec, &edited);
            d.picked = None;
            d.suggestion_start = 0;
        }
        if d.doc(&id) != before {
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
            rx: mpsc::unbounded_channel().1,
            task: tokio::spawn(std::future::pending()),
        };
        d.edit(KeyCode::Char('y'), None);
        let edited = p.record(base, "changed", &d.snapshot(""), true).unwrap();
        let response = Outcome {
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
            kind: Job::Chat,
            state,
            log: vec![],
            rx: mpsc::unbounded_channel().1,
            task: tokio::spawn(std::future::pending()),
        };
        d.edit(KeyCode::Char('x'), None);
        work.commit(
            Ok(Response::Chat("Reason".into())),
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
}
