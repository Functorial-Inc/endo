// @arch module ui: Render Markdown in chat and specification reviews and distinguish local shell commands from agent prompts
use super::{
    highlight,
    input::MenuType,
    latex,
    theme::{theme, Theme},
    Chat, Item,
};
use ratatui::{
    layout::{Constraint, Layout, Position, Rect},
    style::Stylize,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
    Frame,
};

fn human(n: u64) -> String {
    match n {
        ..1000 => n.to_string(),
        _ if n.is_multiple_of(1000) => format!("{}k", n / 1000),
        _ => format!("{:.1}k", n as f64 / 1000.),
    }
}

/// How to color the lines of a fenced block.
pub(super) enum Fence {
    Plain,
    Lean(highlight::LeanState),
    Diff(Diff),
}

/// Colors a unified diff. The old and new text are tokenized separately, so a removed
/// block comment does not change the colors of the code that replaced it.
#[derive(Default)]
pub(super) struct Diff {
    lean: bool,
    old: highlight::LeanState,
    new: highlight::LeanState,
}

impl Diff {
    fn row(&mut self, text: &str, th: &Theme) -> Line<'static> {
        let plain = th.base().bg(th.panel);
        if text.starts_with("@@") {
            // Lines between hunks are missing, so no comment can be carried over.
            self.old = Default::default();
            self.new = Default::default();
            return Line::styled(format!(" {text}"), plain.fg(th.muted));
        }
        let (mark, ink) = match text.chars().next() {
            Some('+') => ("+", Some(th.good)),
            Some('-') => ("-", Some(th.bad)),
            Some(' ') => (" ", None),
            _ => ("", None),
        };
        let code = &text[mark.len()..];
        let style = ink.map_or(plain, |ink| th.base().bg(th.tint(ink)));
        let marked = ink.map_or(style, |ink| style.fg(ink));
        let mut row = Line::from(Span::styled(format!(" {mark}"), marked.bold())).style(style);
        if self.lean {
            let state = if mark == "-" {
                &mut self.old
            } else {
                &mut self.new
            };
            row.spans
                .extend(highlight::highlight(code, state, th, style));
            if ink.is_none() {
                highlight::highlight(code, &mut self.old, th, style);
            }
        } else {
            row.push_span(Span::styled(code.to_owned(), marked));
        }
        row
    }
}

/// Draw a reply or log entry. `lean_diff` says that its diff blocks change Lean source.
pub(crate) fn answer(
    lines: &mut Vec<Line<'_>>,
    text: &str,
    th: &Theme,
    width: usize,
    lean_diff: bool,
) {
    rows(lines, text, th, width, lean_diff, &mut None);
}

/// Draw whole lines of an answer. `block` is the fence they start in, and then the one they end in.
pub(super) fn rows(
    lines: &mut Vec<Line<'_>>,
    text: &str,
    th: &Theme,
    width: usize,
    lean_diff: bool,
    block: &mut Option<Fence>,
) {
    let mut line = Line::raw(" ");
    let segments = if block.is_some() {
        // Code holds no math, and the fence that says so is not in `text`.
        vec![(text.to_owned(), false)]
    } else {
        latex::segments(text)
    };
    for (s, math) in segments {
        let mut parts = s.split('\n').peekable();
        while let Some(part) = parts.next() {
            if math {
                line.push_span(Span::styled(part.to_owned(), th.math()));
            } else if let Some(lang) = part.trim_start().strip_prefix("```") {
                *block = if block.is_some() {
                    None
                } else {
                    Some(if lang.trim().eq_ignore_ascii_case("diff") {
                        Fence::Diff(Diff {
                            lean: lean_diff,
                            ..Default::default()
                        })
                    } else if highlight::is_lean(lang, parts.peek().copied()) {
                        Fence::Lean(Default::default())
                    } else {
                        Fence::Plain
                    })
                };
                let name = if block.is_some() && !lang.is_empty() {
                    format!("─ {lang} ")
                } else {
                    "─".to_owned()
                };
                let rule = "─".repeat(width.saturating_sub(2 + name.chars().count()));
                line.push_span(Span::styled(format!("{name}{rule}"), th.dim()));
            } else if let Some(fence) = block.as_mut() {
                let st = th.base().bg(th.panel);
                line.style = st;
                match fence {
                    Fence::Diff(diff) => line = diff.row(part, th),
                    Fence::Lean(source) => line
                        .spans
                        .extend(highlight::highlight(part, source, th, st)),
                    Fence::Plain => line.push_span(Span::styled(part.to_owned(), st)),
                }
            } else {
                let mut rest = part;
                if line.width() == 1 {
                    if let Some(body) = part.strip_prefix("- ").or_else(|| part.strip_prefix("* "))
                    {
                        line.push_span("• ".fg(th.lean).bold());
                        rest = body;
                    } else if let Some(body) = ["# ", "## ", "### ", "#### "]
                        .iter()
                        .find_map(|p| part.strip_prefix(p))
                    {
                        line.style = th.base().fg(th.neural).bold();
                        rest = body;
                    }
                }
                // Keep unmatched markers visible while the reply is streaming.
                let mut bold = false;
                while !rest.is_empty() {
                    if let Some((code, tail)) =
                        rest.strip_prefix('`').and_then(|s| s.split_once('`'))
                    {
                        let span =
                            Span::styled(code.to_owned(), th.base().fg(th.neural).bg(th.panel));
                        line.push_span(if bold { span.bold() } else { span });
                        rest = tail;
                    } else if rest.starts_with("**") && (bold || rest[2..].contains("**")) {
                        bold = !bold;
                        rest = &rest[2..];
                    } else {
                        let end = rest
                            .char_indices()
                            .skip(1)
                            .find(|(i, c)| *c == '`' || (*c == '*' && rest[*i..].starts_with("**")))
                            .map_or(rest.len(), |(i, _)| i);
                        let span = Span::raw(rest[..end].to_owned());
                        line.push_span(if bold { span.bold() } else { span });
                        rest = &rest[end..];
                    }
                }
            }
            if parts.peek().is_some() {
                lines.push(line);
                line = Line::raw(" ");
            }
        }
    }
    lines.push(line);
}

pub(crate) fn title(model: &str) -> Line<'_> {
    let th = theme();
    Line::from(vec![
        " ⟳ ".fg(th.neural).bold(),
        "Endo".bold(),
        concat!(" v", env!("CARGO_PKG_VERSION")).fg(th.muted),
        "  ·  ".fg(th.muted),
        model.fg(th.muted),
    ])
    .style(th.base().bg(th.panel))
}

// @arch node: Draw the top bar, with the maker's name at its right end when there is room
pub(crate) fn top_bar(f: &mut Frame, area: Rect, header: Line) {
    let brand = Line::from(vec!["⥤ ".fg(theme().neural).bold(), "Functorial ".bold()]);
    let [_, right] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(brand.width() as u16),
    ])
    .areas(area);
    let room = header.width() + 2 + brand.width() <= usize::from(area.width);
    f.render_widget(header, area);
    if room {
        f.render_widget(brand, right);
    }
}

pub(crate) struct Composer<'a> {
    pub editor: &'a super::editor::Editor,
    pub focused: bool,
    pub spec: bool,
    pub quit_armed: bool,
    pub scroll: usize,
}

impl Composer<'_> {
    pub fn height(editor: &super::editor::Editor, width: u16, available: u16) -> u16 {
        let cells = editor.cells(usize::from(width.saturating_sub(6)));
        let lines = cells.last().map_or(1, |cell| cell.1 + 1);
        2 + lines
            .min(8)
            .min(usize::from(available.saturating_sub(2)))
            .max(1) as u16
    }

    pub fn draw(&self, frame: &mut Frame, prompt: Rect, busy: bool) -> super::pointer::Pointer {
        if prompt.height < 3 || prompt.width < 7 {
            return Default::default();
        }
        let th = theme();
        let height = prompt.height - 2;
        let (input, (x, y)) = self.editor.layout(usize::from(prompt.width - 6));
        let top = y.saturating_sub(usize::from(height - 1));
        let mut pointer = super::pointer::Pointer {
            top,
            ..Default::default()
        };
        pointer.prompt = prompt.inner(ratatui::layout::Margin {
            horizontal: 1,
            vertical: 1,
        });
        let rows: Vec<_> = input
            .iter()
            .enumerate()
            .skip(top)
            .take(height.into())
            .map(|(i, runs)| {
                let mark = if i > 0 {
                    "   "
                } else if self.editor.is_shell() {
                    " $ "
                } else {
                    " › "
                };
                let mut row = Line::from(mark.fg(th.neural).bold());
                for (run, pending) in runs {
                    let st = if *pending {
                        th.base().fg(th.neural).underlined()
                    } else {
                        th.base()
                    };
                    row.push_span(Span::styled(run, st));
                }
                if self.editor.is_empty() {
                    let hint = if self.spec {
                        if busy {
                            "working · Esc interrupts"
                        } else {
                            "ask about your spec · / for commands · ! for the shell"
                        }
                    } else if busy {
                        "working · Esc interrupts · ! for the shell"
                    } else {
                        "ask, / for commands, @ for files, ! for the shell"
                    };
                    row.push_span(Span::styled(hint, th.dim().italic()));
                }
                row
            })
            .collect();
        let mut border = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(if self.focused { th.neural } else { th.rule });
        if let Some(mode) = self.editor.mode().filter(|_| self.focused) {
            border = border.title(format!(" {mode} "));
        }
        if prompt.width >= 16 && (busy || !self.editor.is_empty()) {
            let label = if busy {
                " Stop "
            } else if self.editor.is_shell() {
                " Run  "
            } else {
                " Send "
            };
            border = border.title(Line::styled(label, th.base().fg(th.neural)).right_aligned());
            pointer.action = Rect::new(prompt.right() - 7, prompt.y, 6, 1);
        }
        let note = if self.quit_armed {
            " Ctrl+C again to quit ".to_string()
        } else if let Some((name, symbol)) = self.editor.abbr_hint() {
            format!(" {name} → {symbol} · Tab ")
        } else if self.scroll > 0 {
            format!(" ↑ {} lines below · PgDn ", self.scroll)
        } else {
            String::new()
        };
        if !note.is_empty() {
            border = border.title_bottom(Line::styled(note, th.dim()));
        }
        frame.render_widget(Paragraph::new(rows).block(border), prompt);
        if self.focused {
            frame.set_cursor_position(Position::new(
                (prompt.x + 4 + x as u16).min(prompt.right() - 2),
                prompt.y + 1 + (y - top) as u16,
            ));
        }
        pointer
    }
}

pub(crate) fn user_message(text: &str) -> Vec<Line<'_>> {
    text.lines()
        .map(|s| Line::from(vec![" › ".fg(theme().neural).bold(), s.bold()]))
        .collect()
}

pub(crate) fn summary(label: &str, open: bool, width: usize) -> Line<'static> {
    let t = theme();
    let color = if label.ends_with("failed") {
        t.bad
    } else if label.ends_with("passed") || label.ends_with("done") {
        t.good
    } else {
        t.neural
    };
    let mut text = String::from(if open { " ▾ " } else { " ▸ " });
    let mut len = 3;
    for c in label.chars() {
        len += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if len > width {
            break;
        }
        text.push(c);
    }
    Line::styled(text, t.base().fg(color).bold())
}

// Wrap between words inside the child margin, so continuations stay under their parent.
// A word longer than a row is split.
pub(crate) fn indent<'a>(lines: Vec<Line<'a>>, width: usize) -> Vec<Line<'a>> {
    if width < 7 {
        return lines;
    }
    let room = width - 3;
    let mut out = vec![];
    for line in lines {
        let cells: Vec<_> = line
            .spans
            .iter()
            .flat_map(|span| span.content.chars().map(|c| (c, span.style)))
            .collect();
        let mut start = 0;
        loop {
            let mut used = 0;
            let mut end = start;
            while let Some((c, _)) = cells.get(end) {
                used += unicode_width::UnicodeWidthChar::width(*c).unwrap_or(0);
                if used > room {
                    break;
                }
                end += 1;
            }
            let mut next = end;
            if end < cells.len() {
                if cells[end].0 != ' ' {
                    let row = &cells[start..end];
                    // Leading spaces are indentation, not a place to break.
                    let text = row.iter().position(|c| c.0 != ' ').unwrap_or(0);
                    if let Some(space) = row[text..].iter().rposition(|c| c.0 == ' ') {
                        end = start + text + space;
                        next = end;
                    }
                }
                while cells.get(next).is_some_and(|c| c.0 == ' ') {
                    next += 1;
                }
            }
            let mut row = Line::raw("   ").style(line.style);
            for run in cells[start..end].chunk_by(|a, b| a.1 == b.1) {
                let text: String = run.iter().map(|c| c.0).collect();
                row.push_span(Span::styled(text, run[0].1));
            }
            out.push(row);
            start = next;
            if start >= cells.len() {
                break;
            }
        }
    }
    out
}

pub(crate) fn reply(text: &str, width: usize, open: bool) -> (Vec<Line<'static>>, bool) {
    let mut lines = Vec::new();
    let folded = text.lines().count() > 3
        || unicode_width::UnicodeWidthStr::width(text) > width.saturating_mul(2);
    if folded {
        let first = text
            .lines()
            .map(str::trim)
            .find(|s| !s.is_empty() && !s.starts_with('`'))
            .unwrap_or("Reply");
        lines.push(summary(
            if open { "Full reply" } else { first },
            open,
            width,
        ));
    }
    if !folded {
        answer(&mut lines, text, theme(), width, false);
    } else if open {
        let mut body = vec![];
        answer(&mut body, text, theme(), width.saturating_sub(3), false);
        lines.extend(indent(body, width));
    }
    (lines, folded)
}

pub(crate) fn activity_status(busy: bool, tick: usize) -> Line<'static> {
    let th = theme();
    if busy {
        let rings = ["●∘∘", "∘●∘", "∘∘●", "∘∘∘"][(tick / 3) % 4];
        Line::styled(format!(" Working {rings} "), th.card().bold())
    } else {
        Line::from(vec![
            " ∘ ".fg(th.neural).bold(),
            "ready".fg(th.muted).italic(),
        ])
    }
}

// @arch node: Draw a completion menu that ends at the bottom of an area
/// Returns where its rows are, and the first one shown.
pub(crate) fn menu(
    frame: &mut Frame,
    area: Rect,
    title: &'static str,
    choices: &[(String, String)],
    selected: usize,
) -> Option<(Rect, usize)> {
    if choices.is_empty() || area.height < 3 {
        return None;
    }
    let th = theme();
    let height = area.height.min(choices.len() as u16 + 2);
    let rect = Rect::new(
        area.x + 1,
        area.bottom() - height,
        area.width.saturating_sub(2).min(74),
        height,
    );
    let selected = selected.min(choices.len() - 1);
    let first = (selected + 1).saturating_sub(usize::from(height - 2));
    let rows: Vec<_> = choices
        .iter()
        .enumerate()
        .skip(first)
        .map(|(i, (name, detail))| {
            let picked = i == selected;
            let style = if picked {
                th.card()
            } else {
                th.base().bg(th.panel)
            };
            let label = if detail.is_empty() {
                format!(" {name}")
            } else {
                format!(" {name:<11}")
            };
            let info = if picked { style } else { th.dim() };
            Line::from(vec![
                Span::styled(label, style.bold()),
                Span::styled(detail.as_str(), info),
            ])
            .style(style)
        })
        .collect();
    let panel = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(th.rule)
        .title(Line::styled(title, th.dim()))
        .style(th.base().bg(th.panel));
    frame.render_widget(Clear, rect);
    frame.render_widget(Paragraph::new(rows).block(panel), rect);
    let inner = rect.inner(ratatui::layout::Margin {
        horizontal: 1,
        vertical: 1,
    });
    Some((inner, first))
}

fn activity(name: &str) -> &'static str {
    match name.split_whitespace().next().unwrap_or_default() {
        "list_dir" | "read_file" => "Inspect project",
        "write_file" | "edit_file" => "Update files",
        "lean_check" => "Check Lean",
        "nix_check" => "Run verifier",
        "shell" => "Run command",
        _ => "Use tools",
    }
}

impl Chat {
    fn lines(&self, th: &Theme, width: usize, groups: &mut Vec<(usize, usize)>) -> Vec<Line<'_>> {
        let mut lines = Vec::new();
        let mut end_group = 0;
        for (i, item) in self.items.iter().chain(&self.shell_log).enumerate() {
            match item {
                Item::User(s) => {
                    lines.push(Line::raw(""));
                    lines.extend(user_message(s));
                }
                Item::Answer(s) => {
                    lines.push(Line::raw(""));
                    let (entry, folded) = reply(s, width, !self.toggled.contains(&i));
                    if folded {
                        groups.push((lines.len(), i));
                    }
                    lines.extend(entry);
                }
                Item::Tool(name, status) => {
                    if i < self.items.len() && !name.starts_with('!') {
                        if i >= end_group {
                            let calls = &self.items[i..];
                            let count = calls
                                .iter()
                                .take_while(|v| matches!(v,Item::Tool(n,_) if !n.starts_with('!')))
                                .count();
                            end_group = i + count;
                            let label = activity(name);
                            let label = if calls[..count]
                                .iter()
                                .all(|v| matches!(v,Item::Tool(n,_) if activity(n)==label))
                            {
                                label
                            } else {
                                "Project work"
                            };
                            let text = if count > 1 {
                                format!("{label} · {count} calls")
                            } else {
                                label.to_owned()
                            };
                            let active = calls[..count]
                                .iter()
                                .any(|v| matches!(v, Item::Tool(_, None)));
                            let failed = calls[..count]
                                .iter()
                                .any(|v| matches!(v, Item::Tool(_, Some(false))));
                            let state = if active {
                                "running"
                            } else if failed {
                                "failed"
                            } else {
                                "done"
                            };
                            groups.push((lines.len(), i));
                            lines.push(summary(
                                &format!("{text} · {state}"),
                                self.toggled.contains(&i),
                                width,
                            ));
                        }
                        if !self.toggled.contains(&groups.last().unwrap().1) {
                            continue;
                        }
                    }
                    let icon = match status {
                        Some(true) => " ✓ ".fg(th.good),
                        Some(false) => " × ".fg(th.bad),
                        None => " · ".fg(th.lean),
                    };
                    let mut details = vec![Line::from(vec![icon, name.as_str().fg(th.lean)])];
                    if let Some(result) = self.tool_results.get(&i) {
                        details.extend(
                            result
                                .lines()
                                .map(|s| Line::styled(format!("     {s}"), th.dim())),
                        );
                    }
                    if i < self.items.len() && !name.starts_with('!') {
                        lines.extend(indent(details, width));
                    } else {
                        lines.extend(details);
                    }
                }
                Item::Notice(s) | Item::Error(s) => {
                    let st = if matches!(item, Item::Error(_)) {
                        th.base().fg(th.bad)
                    } else {
                        th.dim()
                    };
                    lines.extend(s.lines().map(|t| Line::styled(format!("   {t}"), st)));
                }
            }
        }
        if let Some(note) = self.feedback.notice() {
            lines.push(Line::raw(""));
            lines.extend(
                note.lines()
                    .map(|t| Line::styled(format!("   {t}"), th.dim())),
            );
        }
        if !self.login.is_empty() {
            lines.push(Line::from(
                " Approve sign-in in your browser or open this link".fg(th.neural),
            ));
            lines.push(Line::raw(format!(" {}", self.login)));
        }
        lines
    }

    // @arch node: Lay out and paint one frame
    pub(super) fn draw(&mut self, frame: &mut Frame, busy: bool) {
        let th = theme();
        let area = frame.area();
        self.pointer = Default::default();
        // Leave digits to the editor when the question would be clipped.
        if area.width < 38 || area.height < 11 {
            self.feedback.dismiss();
        }
        frame.render_widget(Block::default().style(th.base()), area);
        if area.width < 7 || area.height < 6 {
            return;
        }
        self.width = usize::from(area.width - 6);
        let height = Composer::height(&self.editor, area.width, area.height.saturating_sub(3));
        let [header, log, prompt, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(height),
            Constraint::Length(1),
        ])
        .areas(area);
        top_bar(frame, header, title(&self.model));
        self.page = usize::from(log.height.saturating_sub(1)).max(1);
        let tool_anchor = self.tool_anchor.take();
        let mut groups = vec![];
        let lines = self.lines(th, log.width.into(), &mut groups);

        let mut logical = 0;
        let mut physical = 0;
        for (row, _) in &mut groups {
            if *row > logical {
                physical += Paragraph::new(lines[logical..*row].to_vec())
                    .wrap(Wrap { trim: false })
                    .line_count(log.width);
            }
            logical = *row;
            *row = physical;
        }
        let history = Paragraph::new(lines).wrap(Wrap { trim: false });
        let drawn = history.line_count(log.width);
        let end = drawn.saturating_sub(log.height.into());
        let more = if self.scroll > 0 {
            drawn.saturating_sub(self.drawn)
        } else {
            0
        };
        let mut scroll = self.scroll.saturating_add(more).min(end);
        if let Some(index) = tool_anchor {
            if let Some((row, _)) = groups.iter().find(|(_, i)| *i == index) {
                scroll = end.saturating_sub(*row);
            }
        }
        let offset = (end - scroll).min(u16::MAX.into()) as u16;
        frame.render_widget(history.scroll((offset, 0)), log);
        self.last_group = groups.last().map(|g| g.1);
        for (row, id) in groups {
            if let Some(y) = row
                .checked_sub(offset as usize)
                .filter(|&y| y < log.height as usize)
            {
                self.pointer
                    .groups
                    .push((Rect::new(log.x, log.y + y as u16, log.width, 1), id));
            }
        }
        self.drawn = drawn;
        self.scroll = scroll;

        let pointer = Composer {
            editor: &self.editor,
            focused: true,
            spec: false,
            quit_armed: self.quit_armed,
            scroll,
        }
        .draw(frame, prompt, busy);
        self.pointer.action = pointer.action;
        self.pointer.top = pointer.top;
        self.pointer.prompt = pointer.prompt;
        self.menu(frame, log);
        self.status(frame, footer, busy, th);
    }

    fn menu(&mut self, frame: &mut Frame, log: Rect) {
        let choices = self.choices();
        let title = match choices.kind {
            MenuType::Commands => " commands · Tab completes ",
            MenuType::Files => " files · Tab attaches ",
            MenuType::Effort => " reasoning effort ",
            MenuType::Agents => " agents · Enter switches ",
        };
        if let Some((inner, first)) = menu(frame, log, title, &choices.rows, self.selected) {
            self.pointer.menu = inner;
            self.pointer.first = first;
        }
    }

    fn status(&self, frame: &mut Frame, area: Rect, busy: bool, th: &Theme) {
        let u = self.meter.total;
        let pct = self.meter.ctx.saturating_mul(100) / u64::from(self.window.max(1));
        let est = if self.meter.estimated { "~" } else { "" };
        let ctx = format!(
            "ctx {est}{}/{} {pct}%",
            human(self.meter.ctx),
            human(self.window.into())
        );
        let spend = format!("~${:.4} ", u.cost);
        let level = self
            .effort
            .as_ref()
            .map_or(String::new(), |s| format!("{s} · "));
        let dropped = self.meter.dropped;
        let cut = if dropped > 0 {
            format!(" · {dropped} trimmed")
        } else {
            String::new()
        };
        let tok = format!(
            "{} in · {} cached · {} out",
            human(u.input),
            human(u.read),
            human(u.output)
        );
        let left = activity_status(busy, self.tick);
        let space = usize::from(area.width).saturating_sub(spend.len());
        let variants = [
            format!("{level}{ctx}{cut} · {tok} · "),
            format!("{level}{ctx} · {} cached · ", human(u.read)),
            format!("{level}{ctx} · "),
            format!("{ctx} · "),
            format!("ctx {pct}% · "),
        ];
        let info = variants
            .iter()
            .find(|v| v.chars().count() + left.width() + 2 <= space)
            .or_else(|| variants.iter().find(|v| v.chars().count() <= space))
            .map_or("", String::as_str);
        if left.width() + info.chars().count() < space {
            frame.render_widget(left, area);
        }
        frame.render_widget(
            Line::from(vec![Span::styled(info, th.dim()), spend.fg(th.lean)]).right_aligned(),
            area,
        );
    }
}
