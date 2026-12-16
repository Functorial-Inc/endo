// @arch module ui: Keep pane proportions separate from transient drag and screen coordinates
use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Divider {
    Intent,
    Rows,
    Lean,
    Chat,
    History,
    HistoryRows,
}

#[derive(Default)]
pub(super) struct Sizes {
    pub(super) panes: PaneSizes,
    drag: Option<(Divider, i32)>,
    body: Rect,
    tree: Rect,
}

fn extent(ratio: Option<f32>, total: u16, initial: u16, min: u16, other: u16) -> u16 {
    let high = total.saturating_sub(other);
    if high < min {
        return initial.min(total);
    }
    ratio
        .map_or(initial, |r| (r * f32::from(total)).round() as u16)
        .clamp(min, high)
}

impl Sizes {
    pub(super) fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub(super) fn layout(&mut self, body: Rect) -> (u16, u16, u16) {
        self.body = body;
        let w = body.width;
        let h = body.height;
        let initial = w - (w / 3).max(24).min(w / 2);
        (
            extent(self.panes.intent, w, initial, 20, 20),
            extent(
                self.panes.rows,
                h,
                (f32::from(h) * 0.27).round() as u16,
                3,
                8,
            ),
            extent(self.panes.lean, w, w / 2, 20, 20),
        )
    }
    pub(super) fn chat_height(&self, available: u16, auto: u16) -> u16 {
        let min = 3 + u16::from(available >= 7);
        self.panes
            .chat
            .map_or(auto, |h| h.clamp(min, available.saturating_sub(2).max(min)))
    }
    pub(super) fn history(&mut self, body: Rect) -> [Rect; 2] {
        let areas = if body.width < 60 {
            let h = extent(
                self.panes.history_rows,
                body.height,
                (f32::from(body.height) * 0.35).round() as u16,
                3,
                5,
            );
            Layout::vertical([Constraint::Length(h), Constraint::Fill(1)]).areas(body)
        } else {
            let w = extent(
                self.panes.history,
                body.width,
                (f32::from(body.width) * 0.38).round() as u16,
                18,
                24,
            );
            Layout::horizontal([Constraint::Length(w), Constraint::Fill(1)]).areas(body)
        };
        self.tree = areas[0];
        areas
    }
}

impl Desk {
    fn dividers(&self) -> Vec<(Divider, Rect)> {
        use Divider::*;
        let mut out = vec![];
        if !self.graph.is_empty() {
            let p = self.preview_area;
            if p.x > self.sizes.tree.x && !p.is_empty() {
                out.push((History, Rect::new(p.x, p.y, 1, p.height)));
            } else if !p.is_empty() && p.width > 20 && self.sizes.tree.height + p.height > 8 {
                out.push((HistoryRows, Rect::new(p.x + 18, p.y, p.width - 19, 1)));
            }
            return out;
        }
        let [intent, lean, chat, log, advice] = self.areas;
        if !intent.is_empty() && !advice.is_empty() {
            if self.sizes.body.height > 11 {
                out.push((
                    Rows,
                    Rect::new(intent.x, intent.bottom() - 1, self.sizes.body.width, 1),
                ));
            }
            if self.sizes.body.width > 40 {
                out.push((
                    Intent,
                    Rect::new(
                        intent.right() - 1,
                        intent.y,
                        2,
                        intent.height.saturating_sub(1),
                    ),
                ));
            }
        }
        if !lean.is_empty() && !chat.is_empty() && self.sizes.body.width > 40 {
            out.push((Lean, Rect::new(lean.right() - 1, lean.y, 1, lean.height)));
        }
        if !chat.is_empty() && chat.width >= 20 && chat.height + log.height > 6 {
            out.push((Chat, Rect::new(chat.x + 9, chat.y, chat.width - 17, 1)));
        }
        out
    }

    pub(super) fn grips(&self, f: &mut Frame) {
        let t = theme();
        for (id, r) in self.dividers() {
            if r.is_empty() {
                continue;
            }
            let vertical = matches!(id, Divider::Rows | Divider::Chat | Divider::HistoryRows);
            let x = if vertical { r.x + r.width / 2 } else { r.x };
            let y = if vertical { r.y } else { r.y + r.height / 2 };
            let active = self.sizes.drag.is_some_and(|(d, _)| d == id);
            let style = if active {
                t.base().fg(t.on_pending).bg(t.neural)
            } else {
                t.base().fg(t.neural)
            };
            f.render_widget(
                Span::styled(if vertical { "↕" } else { "↔" }, style.bold()),
                Rect::new(x, y, 1, 1),
            );
        }
    }

    pub(super) fn resize_event(&mut self, event: &Event) -> bool {
        use Divider::*;
        let Event::Mouse(m) = event else {
            self.sizes.drag = None;
            return false;
        };
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let pos = (m.column, m.row).into();
                self.sizes.drag = self
                    .dividers()
                    .into_iter()
                    .find(|(_, r)| r.contains(pos))
                    .map(|(id, r)| {
                        let offset = match id {
                            Intent | Lean => i32::from(r.x) + 1 - i32::from(m.column),
                            Rows => 1,
                            Chat | History | HistoryRows => 0,
                        };
                        (id, offset)
                    });
                self.sizes.drag.is_some()
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                let Some((id, offset)) = self.sizes.drag else {
                    return false;
                };
                let body = self.sizes.body;
                let ratio = |cursor: u16, start: u16, total: u16| {
                    let distance = i32::from(cursor) + offset - i32::from(start);
                    Some((distance as f32 / f32::from(total.max(1))).clamp(0., 1.))
                };
                match id {
                    Intent => self.sizes.panes.intent = ratio(m.column, body.x, body.width),
                    Rows => self.sizes.panes.rows = ratio(m.row, body.y, body.height),
                    Lean => self.sizes.panes.lean = ratio(m.column, body.x, body.width),
                    Chat => self.sizes.panes.chat = Some(body.bottom().saturating_sub(m.row)),
                    HistoryRows => {
                        self.sizes.panes.history_rows = ratio(
                            m.row,
                            self.sizes.tree.y,
                            self.sizes.tree.height + self.preview_area.height,
                        )
                    }
                    History => {
                        self.sizes.panes.history = ratio(
                            m.column,
                            self.sizes.tree.x,
                            self.sizes.tree.width + self.preview_area.width,
                        )
                    }
                }
                true
            }
            MouseEventKind::Up(MouseButton::Left) => self.sizes.drag.take().is_some(),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    fn mouse(kind: MouseEventKind, x: u16, y: u16) -> MouseEvent {
        MouseEvent {
            kind,
            column: x,
            row: y,
            modifiers: KeyModifiers::NONE,
        }
    }
    fn drag(d: &mut Desk, divider: Divider, dx: i16, dy: i16) {
        let (_, r) = d
            .dividers()
            .into_iter()
            .find(|(id, _)| *id == divider)
            .unwrap();
        let (x, y) = (r.x + r.width / 2, r.y + r.height / 2);
        let left = MouseButton::Left;
        let end = mouse(
            MouseEventKind::Drag(left),
            x.saturating_add_signed(dx),
            y.saturating_add_signed(dy),
        );
        assert!(d.resize_event(&Event::Mouse(mouse(MouseEventKind::Down(left), x, y))));
        assert!(d.resize_event(&Event::Mouse(end)));
        assert!(d.resize_event(&Event::Mouse(mouse(
            MouseEventKind::Up(left),
            end.column,
            end.row
        ))));
        assert!(!d.resize_event(&Event::Mouse(end)));
    }

    #[test]
    fn drag_preserves_focus_and_routes_clicks_and_scroll_to_resized_panes() -> Result<()> {
        let mut d = Desk::default();
        d.editors[2].set("draft");
        d.toggle_split();
        let mut t = Terminal::new(TestBackend::new(120, 36))?;
        let draw = |d: &mut Desk, t: &mut Terminal<TestBackend>| {
            t.draw(|f| d.draw(f, &[], true)).map(|_| ())
        };
        draw(&mut d, &mut t)?;
        let [intent, lean, chat, ..] = d.areas;
        drag(&mut d, Divider::Lean, 15, 0);
        drag(&mut d, Divider::Intent, -11, 0);
        drag(&mut d, Divider::Rows, 0, 3);
        drag(&mut d, Divider::Chat, 0, -2);
        draw(&mut d, &mut t)?;
        let [nl, code, prompt, log, advice] = d.areas;
        assert_eq!(d.focus, 0);
        assert_eq!(nl.width, intent.width - 11);
        assert_eq!(nl.height, intent.height + 3);
        assert_eq!(nl.right(), advice.x);
        assert_eq!(code.width, lean.width + 15);
        assert_eq!(code.right(), log.x);
        assert_eq!(prompt.x, code.right());
        assert_eq!(prompt.height, chat.height + 2);
        d.mouse(mouse(MouseEventKind::ScrollUp, log.x + 1, log.y + 1));
        assert_eq!(d.scroll, 3);
        d.mouse(mouse(
            MouseEventKind::Down(MouseButton::Left),
            prompt.x + 6,
            prompt.y + 1,
        ));
        assert_eq!((d.focus, d.editors[2].cur), (2, 2));
        d.toggle_split();
        draw(&mut d, &mut t)?;
        assert_eq!(d.areas[3].width, 120);
        d.toggle_split();
        draw(&mut d, &mut t)?;
        assert_eq!(d.areas[1], code);
        drag(&mut d, Divider::Lean, 200, 0);
        drag(&mut d, Divider::Rows, 0, 100);
        draw(&mut d, &mut t)?;
        assert_eq!(d.areas[3].width, 20);
        assert!(d.areas[2].height >= 3);
        assert_eq!(d.editors[2].string(), "draft");
        Ok(())
    }

    #[test]
    fn history_drag_keeps_selection_on_wide_and_narrow_screens() -> Result<()> {
        let mut d = Desk {
            graph: vec![(1, "root".into())],
            ..Desk::default()
        };
        for (w, divider, dx, dy) in [
            (120, Divider::History, 5, 0),
            (55, Divider::HistoryRows, 0, 2),
        ] {
            let mut t = Terminal::new(TestBackend::new(w, 35))?;
            t.draw(|f| d.draw(f, &[], false))?;
            let p = d.preview_area;
            drag(&mut d, divider, dx, dy);
            t.draw(|f| d.draw(f, &[], false))?;
            assert_eq!(d.preview_area.x, p.x + dx as u16);
            assert_eq!(d.preview_area.y, p.y + dy as u16);
            assert_eq!(d.selected, 0);
        }
        Ok(())
    }
}
