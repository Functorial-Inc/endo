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

pub(crate) fn answer(lines: &mut Vec<Line<'_>>, text: &str, th: &Theme, width: usize) {
    let mut line = Line::raw(" ");
    let mut block = None;
    let mut source = highlight::LeanState::default();
    for (s, math) in latex::segments(text) {
        let mut parts = s.split('\n').peekable();
        while let Some(part) = parts.next() {
            if math {
                line.push_span(Span::styled(part.to_owned(), th.math()));
            } else if let Some(lang) = part.trim_start().strip_prefix("```") {
                block = if block.is_some() {
                    None
                } else {
                    source = highlight::LeanState::default();
                    Some(highlight::is_lean(lang, parts.peek().copied()))
                };
                let name = if block.is_some() && !lang.is_empty() {
                    format!("─ {lang} ")
                } else {
                    "─".to_owned()
                };
                let rule = "─".repeat(width.saturating_sub(2 + name.chars().count()));
                line.push_span(Span::styled(format!("{name}{rule}"), th.dim()));
            } else if let Some(lean) = block {
                let st = th.base().bg(th.panel);
                line.style = st;
                if lean {
                    line.spans
                        .extend(highlight::highlight(part, &mut source, th, st));
                } else {
                    line.push_span(Span::styled(part.to_owned(), st));
                }
            } else {
                // Preserve unmatched backticks while the model is streaming.
                let mut rest = part;
                while let Some((before, after)) = rest.split_once('`') {
                    let Some((inline, tail)) = after.split_once('`') else {
                        break;
                    };
                    line.push_span(before.to_owned());
                    line.push_span(Span::styled(
                        inline.to_owned(),
                        th.base().fg(th.neural).bg(th.panel),
                    ));
                    rest = tail;
                }
                line.push_span(rest.to_owned());
            }
            if parts.peek().is_some() {
                lines.push(line);
                line = Line::raw(" ");
            }
        }
    }
    lines.push(line);
}

impl Chat {
    fn lines(&self, th: &Theme, width: usize, groups: &mut Vec<(usize, usize)>) -> Vec<Line<'_>> {
        let mut lines = Vec::new();
        let mut end_group = 0;
        for (i, item) in self.items.iter().chain(&self.shell_log).enumerate() {
            match item {
                Item::User(s) => {
                    lines.push(Line::raw(""));
                    lines.extend(
                        s.lines()
                            .map(|t| Line::from(vec![" › ".fg(th.neural).bold(), t.bold()])),
                    );
                }
                Item::Answer(s) => {
                    lines.push(Line::raw(""));
                    answer(&mut lines, s, th, width);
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
                            let mark = if self.open_tools.contains(&i) {
                                "▾"
                            } else {
                                "▸"
                            };
                            let text = if count == 1 {
                                name.lines().next().unwrap_or_default().to_owned()
                            } else {
                                format!(
                                    "{count} tool calls · {}",
                                    name.lines().next().unwrap_or_default()
                                )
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
                            lines.push(Line::styled(
                                format!(" {mark} {text} · {state}"),
                                th.base().fg(if failed { th.bad } else { th.lean }).bold(),
                            ));
                        }
                        if !self.open_tools.contains(&groups.last().unwrap().1) {
                            continue;
                        }
                    }
                    let icon = match status {
                        Some(true) => " ✓ ".fg(th.good),
                        Some(false) => " × ".fg(th.bad),
                        None => " · ".fg(th.lean),
                    };
                    lines.push(Line::from(vec![icon, name.as_str().fg(th.lean)]));
                    if let Some(result) = self.tool_results.get(&i) {
                        lines.extend(
                            result
                                .lines()
                                .map(|s| Line::styled(format!("     {s}"), th.dim())),
                        );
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
        let (input, (x, y)) = self.editor.layout(self.width);
        let height = input
            .len()
            .min(8)
            .min(usize::from(area.height.saturating_sub(6)))
            .max(1) as u16;
        let [title, brand, log, prompt, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(height + 2),
            Constraint::Length(1),
        ])
        .areas(area);
        let bar = th.base().bg(th.panel);
        frame.render_widget(
            Line::from(vec![
                " ⟳ ".fg(th.neural).bold(),
                "Endo".bold(),
                concat!(" v", env!("CARGO_PKG_VERSION")).fg(th.muted),
                "  ·  ".fg(th.muted),
                self.model.as_str().fg(th.muted),
            ])
            .style(bar),
            title,
        );
        frame.render_widget(
            Line::from(vec![" ⥤ ".fg(th.neural).bold(), "Functorial".bold()]),
            brand,
        );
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

        let top = y.saturating_sub(usize::from(height - 1));
        self.pointer.top = top;
        self.pointer.prompt = prompt.inner(ratatui::layout::Margin {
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
                    let hint = if busy {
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
            .border_style(th.neural);
        if let Some(mode) = self.editor.mode() {
            border = border.title(format!(" {mode} "));
        }
        if prompt.width >= 16 && (busy || !self.editor.is_empty()) {
            let label = if busy { " Stop " } else { " Send " };
            border = border.title(Line::styled(label, th.base().fg(th.neural)).right_aligned());
            self.pointer.action = Rect::new(prompt.right() - 7, prompt.y, 6, 1);
        }
        let note = if self.quit_armed {
            " Ctrl+C again to quit ".to_string()
        } else if let Some((name, symbol)) = self.editor.abbr_hint() {
            format!(" {name} → {symbol} · Tab ")
        } else if scroll > 0 {
            format!(" ↑ {scroll} lines below · PgDn ")
        } else {
            String::new()
        };
        if !note.is_empty() {
            border = border.title_bottom(Line::styled(note, th.dim()));
        }
        frame.render_widget(Paragraph::new(rows).block(border), prompt);
        frame.set_cursor_position(Position::new(
            (prompt.x + 4 + x as u16).min(prompt.right() - 2),
            prompt.y + 1 + (y - top) as u16,
        ));
        self.menu(frame, log, th);
        self.status(frame, footer, busy, th);
    }

    fn menu(&mut self, frame: &mut Frame, log: Rect, th: &Theme) {
        let choices = self.choices();
        if choices.rows.is_empty() || log.height < 3 {
            return;
        }
        let title = match choices.kind {
            MenuType::Commands => " commands · Tab completes ",
            MenuType::Files => " files · Tab attaches ",
            MenuType::Effort => " reasoning effort ",
        };
        let height = log.height.min(choices.rows.len() as u16 + 2);
        let rect = Rect::new(
            log.x + 1,
            log.bottom() - height,
            log.width.saturating_sub(2).min(74),
            height,
        );
        let selected = self.selected.min(choices.rows.len() - 1);
        let first = (selected + 1).saturating_sub(usize::from(height - 2));
        let rows: Vec<_> = choices
            .rows
            .into_iter()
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
                    format!(" {name:<10}")
                };
                let info = if picked { style } else { th.dim() };
                Line::from(vec![
                    Span::styled(label, style.bold()),
                    Span::styled(detail, info),
                ])
                .style(style)
            })
            .collect();
        let panel = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(th.rule)
            .title(Line::styled(title, th.dim()))
            .style(th.base().bg(th.panel));
        self.pointer.menu = rect.inner(ratatui::layout::Margin {
            horizontal: 1,
            vertical: 1,
        });
        self.pointer.first = first;
        frame.render_widget(Clear, rect);
        frame.render_widget(Paragraph::new(rows).block(panel), rect);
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
        let left = if busy {
            let rings = ["●∘∘", "∘●∘", "∘∘●", "∘∘∘"][(self.tick / 3) % 4];
            Line::styled(format!(" Working {rings} "), th.card().bold())
        } else {
            Line::from(vec![
                " ∘ ".fg(th.neural).bold(),
                "ready".fg(th.muted).italic(),
            ])
        };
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
