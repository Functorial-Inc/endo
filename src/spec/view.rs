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
    Move(usize, usize),
    Jump(usize),
    Fold(usize),
}

#[derive(Default)]
struct Desk {
    editors: [Editor; 2],
    focus: usize,
    open: HashSet<usize>,
    hits: Vec<(Rect, Hit)>,
    vertical: Vec<(usize, usize, usize)>,
    logs: Vec<String>,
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
    fn doc(&self, id: &str) -> Document {
        Document {
            id: id.into(),
            spec: self.editors[0].string(),
            lean: self.editors[1].string(),
        }
    }
    fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(clean(&msg.into()));
        self.scroll = 0;
    }
    fn select(&mut self, p: usize, i: usize) {
        self.focus = p;
        let e = &mut self.editors[p];
        let before = e.text.clone();
        e.finish_abbr();
        if before != e.text {
            self.dirty = true;
            self.checked = None;
        }
        e.cur = i.min(e.text.len());
    }
    fn hit(&mut self, h: Hit) {
        match h {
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
            KeyCode::F(12) => e.undo(),
            _ => {
                if let Some(s) = paste {
                    e.insert_str(
                        &clean(&s.replace("\r\n", "\n").replace('\r', "\n")).replace('\t', "  "),
                    )
                }
            }
        }
        if e.text != before {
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
        f.render_widget(Block::default().style(t.base()), f.area());
        let [top, body, help] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .areas(f.area());
        let [main, log] = if body.width >= 88 {
            Layout::horizontal([Constraint::Fill(2), Constraint::Fill(1)]).areas(body)
        } else {
            Layout::vertical([Constraint::Fill(3), Constraint::Fill(1)]).areas(body)
        };
        let [nl, bridge, lean] = Layout::vertical([
            Constraint::Percentage(32),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(main);
        let (status, c) = match (busy, self.checked) {
            (true, _) => ("◌ working", t.neural),
            (_, Some(true)) => ("✓ compiled", t.good),
            (_, Some(false)) => ("× check failed", t.bad),
            _ => ("○ unchecked", t.muted),
        };
        f.render_widget(
            Line::from(vec![
                Span::styled(" ∴ ENDO ", t.base().bg(t.neural).fg(t.on_pending).bold()),
                Span::styled("  SPEC   ╱   ", t.dim()),
                Span::styled(status, t.base().fg(c).bold()),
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
        for (i, d) in linked {
            let label = format!(" ╰─ {} ↘ {} ", d.phrase, d.name);
            let w = (label.width().min(usize::from(bridge.right() - x))) as u16;
            if w == 0 {
                break;
            }
            let area = Rect::new(x, bridge.y, w, bridge.height);
            self.hits.push((area, Hit::Jump(d.line)));
            f.render_widget(Span::styled(label, t.card().fg(tint(i)).bold()), area);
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
                " ◆ AGENT  /  ergo-1.0 ",
                t.base().fg(t.neural).bold(),
            ));
        let inner = b.inner(log);
        f.render_widget(b, log);
        if !inner.is_empty() {
            let count = self.logs.len();
            let lines = self
                .logs
                .iter()
                .enumerate()
                .flat_map(|(i, s)| {
                    s.lines().map(move |l| {
                        Line::styled(
                            format!("  {l}"),
                            if i + 1 == count { t.base() } else { t.dim() },
                        )
                    })
                })
                .collect::<Vec<_>>();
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
            "Unsaved changes · Ctrl-S save   Ctrl-Q again to discard"
        } else if busy {
            "Esc cancel   ·   PgUp/PgDn logs"
        } else {
            " F5 generate   F6 check   Tab link/fold   ⇧Tab pane   ^S save   ^Q quit\n ^Z undo   PgUp/PgDn logs   ^G local feedback   Click term or ▸"
        };
        f.render_widget(
            Paragraph::new(hint).style(t.card().fg(if self.rating || self.quit {
                t.lean
            } else {
                t.fg
            })),
            help,
        );
    }

    fn pane(&mut self, f: &mut Frame, area: Rect, p: usize, ds: &[Decl]) {
        let t = theme();
        let active = p == self.focus;
        let accent = if p == 0 { t.neural } else { t.lean };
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
        let start = cursor
            .map_or(0, |(_, r)| r.saturating_sub(a.height as usize / 2))
            .min(rows.len().saturating_sub(a.height.into()));
        for (offset, &(i, _, decl, folded)) in
            rows.iter().skip(start).take(a.height.into()).enumerate()
        {
            let y = a.y + offset as u16;
            let row = Rect::new(a.x, y, a.width, 1);
            if active && cursor.is_some_and(|(_, r)| r == start + offset) {
                f.render_widget(Block::default().style(t.card()), row)
            }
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
                } else {
                    styles.get(k).copied().unwrap_or_else(|| t.base())
                };
                let rect = Rect::new(x, y, (a.right() - x).min(2), 1);
                f.render_widget(Span::styled(ch.to_string(), style), rect);
                let hit = link.map_or(Hit::Move(p, k), |j| Hit::Jump(ds[j].line));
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
            self.hits.push((row, Hit::Move(p, last)));
        }
        if active {
            if let Some((x, r)) = cursor {
                f.set_cursor_position((a.x + 4 + x as u16, a.y + (r - start) as u16));
            }
        }
    }
}

enum EventMsg {
    Log(String),
    Done(Result<Outcome>),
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
    let mut terminal = ratatui::init();
    let result = async {
        execute!(io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
        session(&mut terminal, path, doc).await
    }
    .await;
    let _ = execute!(io::stdout(), DisableBracketedPaste, DisableMouseCapture);
    ratatui::restore();
    result
}

async fn session(
    terminal: &mut ratatui::DefaultTerminal,
    path: PathBuf,
    doc: Document,
) -> Result<()> {
    let mut d = Desk::default();
    for (e, s) in d.editors.iter_mut().zip([doc.spec, doc.lean]) {
        e.text = s.chars().collect();
    }
    let id = doc.id;
    d.log(format!("◇  {}", path.display()));
    d.log("Write a task, then F5 to send intent + Lean to Ergo. Review links and assumptions. F6 checks your edits.");
    let mut job: Option<tokio::task::JoinHandle<()>> = None;
    let mut rx = mpsc::unbounded_channel().1;
    let mut generating = false;

    let enabled = !std::env::var("ENDO_FEEDBACK").is_ok_and(|s| s.eq_ignore_ascii_case("off"));
    loop {
        while let Ok(msg) = rx.try_recv() {
            match msg {
                EventMsg::Log(s) => d.log(s),
                EventMsg::Done(result) => {
                    job = None;
                    match result {
                        Err(e) => d.log(format!("× {e:#}")),
                        Ok(out) => {
                            d.checked = Some(out.compiled);
                            d.log(out.diagnostics.clone());
                            if generating {
                                let input = d.doc(&id);
                                d.editors[1].set(&out.lean);
                                d.select(1, 0);
                                d.open.clear();
                                d.dirty = true;
                                d.edits = 0;
                                d.folds = 0;
                                if enabled {
                                    d.sample = Some((input, out))
                                }
                            }
                        }
                    }
                }
            }
        }
        let ds = d.doc(&id).declarations();
        terminal.draw(|f| d.draw(f, &ds, job.is_some()))?;
        if job.is_some() && !poll(Duration::from_millis(80))? {
            continue;
        }
        let event = read()?;
        if job.is_some() {
            if let Event::Key(k) = event {
                match k.code {
                    KeyCode::PageUp => d.scroll = d.scroll.saturating_add(4),
                    KeyCode::PageDown => d.scroll = d.scroll.saturating_sub(4),
                    _ => {}
                }
            }
            if matches!(
                event,
                Event::Key(KeyEvent {
                    code: KeyCode::Esc,
                    ..
                })
            ) {
                job.take().unwrap().abort();
                rx.close();
                rx = mpsc::unbounded_channel().1;
                d.log("Cancelled");
            }
            continue;
        }
        if d.rating {
            if let Event::Key(k) = event {
                if k.kind == KeyEventKind::Release {
                    continue;
                }
                match k.code {
                    KeyCode::Esc => {
                        d.rating = false;
                        d.model_score = None;
                    }
                    KeyCode::Char(c @ '0'..='3') => {
                        let n = c as u8 - b'0';
                        if let Some(m) = d.model_score.take() {
                            match feedback(&d, &id, m, n) {
                                Ok(p) => d.log(format!("Saved locally · {}", p.display())),
                                Err(e) => d.log(format!("{e:#}")),
                            }
                            d.rating = false;
                        } else {
                            d.model_score = Some(n);
                            d.log("Now rate the editor 0–3")
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }
        let discard = d.quit;
        if matches!(event, Event::Key(_) | Event::Paste(_)) {
            d.quit = false
        }
        match event {
            Event::Mouse(m) if m.kind == MouseEventKind::Down(MouseButton::Left) => {
                if let Some(&(_, hit)) = d
                    .hits
                    .iter()
                    .find(|(r, _)| r.contains((m.column, m.row).into()))
                {
                    d.hit(hit)
                }
            }
            Event::Paste(s) => d.edit(KeyCode::Null, Some(s)),
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                if k.modifiers.contains(KeyModifiers::CONTROL) {
                    match k.code {
                        KeyCode::Char('q' | 'c') => {
                            if !d.dirty || discard {
                                return Ok(());
                            } else {
                                d.quit = true
                            }
                        }
                        KeyCode::Char('s') => match d.doc(&id).save(&path) {
                            Ok(()) => {
                                d.dirty = false;
                                d.log(format!("Saved · {}", path.display()))
                            }
                            Err(e) => d.log(format!("{e:#}")),
                        },
                        KeyCode::Char('z') => d.edit(KeyCode::F(12), None),
                        KeyCode::Char('g') => {
                            if d.sample.is_some() {
                                d.rating = true
                            } else {
                                d.log("Feedback unavailable · requires generation and ENDO_FEEDBACK enabled")
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                match k.code {
                    KeyCode::BackTab => d.focus = 1 - d.focus,
                    KeyCode::Tab => d.tab(&ds),
                    KeyCode::PageUp => d.scroll = d.scroll.saturating_add(4),
                    KeyCode::PageDown => d.scroll = d.scroll.saturating_sub(4),
                    KeyCode::F(5 | 6) => {
                        generating = k.code == KeyCode::F(5);
                        let input = d.doc(&id);
                        let (tx, r) = mpsc::unbounded_channel();
                        rx = r;
                        job = Some(tokio::spawn(async move {
                            let result = evaluate(input, generating, |s| {
                                let _ = tx.send(EventMsg::Log(s));
                            })
                            .await;
                            let _ = tx.send(EventMsg::Done(result));
                        }));
                    }
                    code => d.edit(code, None),
                }
            }
            _ => {}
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
