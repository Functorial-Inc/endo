// @arch module ui: Start a named draft or return to a project without mixing revision histories
use super::*;

pub(super) enum Action {
    Stay,
    Cancel,
    Open,
}
pub(super) struct Picker {
    current: PathBuf,
    recent: Vec<PathBuf>,
    selected: usize,
    name: String,
    pub error: String,
    hits: Vec<(Rect, usize)>,
}
impl Picker {
    // @arch node: Offer a new spec next to the active one and previously edited projects
    // @arch io worktree: Resolves the active spec directory
    pub fn new(path: &Path) -> Result<Self> {
        let current = path
            .parent()
            .context("Missing project directory")?
            .canonicalize()?
            .join(path.file_name().context("Missing spec name")?);
        let mut recent = Project::recent()?;
        recent.retain(|p| *p != current);
        Ok(Self {
            current,
            recent,
            selected: 0,
            name: String::new(),
            error: String::new(),
            hits: vec![],
        })
    }
    // @arch node: Prevent a new name from replacing a file or reopening a draft by accident
    // @arch io worktree: Checks whether the selected spec path already exists
    pub fn choose(&self) -> Result<PathBuf> {
        if self.selected > 0 {
            return Ok(self.recent[self.selected - 1].clone());
        }
        let name = self.name.trim();
        ensure!(
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || " -_".contains(c)),
            "Use letters, numbers, spaces, - or _"
        );
        let path = self.current.with_file_name(format!("{name}.spec.json"));
        ensure!(
            path != self.current
                && !self.recent.contains(&path)
                && !path.try_exists()?
                && !path.is_symlink(),
            "Project exists · choose it below or use a different name"
        );
        Ok(path)
    }
    pub fn input(&mut self, event: Event) -> Action {
        self.error.clear();
        match event {
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                let k = controls::normalize(k);
                match k.code {
                    KeyCode::Esc => return Action::Cancel,
                    KeyCode::Char('o') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                        return Action::Cancel
                    }
                    KeyCode::Enter => return Action::Open,
                    KeyCode::Up => self.selected = self.selected.saturating_sub(1),
                    KeyCode::Down => self.selected = (self.selected + 1).min(self.recent.len()),
                    KeyCode::Backspace => {
                        self.selected = 0;
                        self.name.pop();
                    }
                    KeyCode::Char(c)
                        if !k
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        self.selected = 0;
                        self.name.push(c);
                    }
                    _ => {}
                }
            }
            Event::Paste(s) => {
                self.selected = 0;
                self.name.push_str(&clean(&s));
            }
            Event::Mouse(m) if m.kind == MouseEventKind::Down(MouseButton::Left) => {
                if let Some((_, i)) = self
                    .hits
                    .iter()
                    .find(|(r, _)| r.contains((m.column, m.row).into()))
                {
                    self.selected = *i;
                    if *i > 0 {
                        return Action::Open;
                    }
                }
            }
            _ => {}
        }
        Action::Stay
    }
    pub fn draw(&mut self, f: &mut Frame) {
        let t = theme();
        let area = f.area().inner(Margin {
            horizontal: f.area().width / 10,
            vertical: f.area().height / 5,
        });
        f.render_widget(ratatui::widgets::Clear, area);
        let block = Block::bordered()
            .title(" Projects ")
            .style(t.base())
            .border_style(t.base().fg(t.neural));
        let inner = block.inner(area);
        f.render_widget(block, area);
        let [new, dir, body, hint] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        self.hits = vec![(new, 0)];
        let style = |i| {
            if i == self.selected {
                t.base().fg(t.neural).bold()
            } else {
                t.base()
            }
        };
        f.render_widget(
            Paragraph::new(format!(
                "+ New · {}{}.spec.json",
                self.name,
                if self.selected == 0 { "▏" } else { "" }
            ))
            .style(style(0)),
            new,
        );
        f.render_widget(
            Paragraph::new(clean(&format!(
                "  in {}",
                self.current.parent().unwrap_or(Path::new(".")).display()
            )))
            .style(t.dim()),
            dir,
        );
        let start = self.selected.saturating_sub(body.height as usize);
        for (offset, (i, p)) in self
            .recent
            .iter()
            .enumerate()
            .skip(start)
            .take(body.height as usize)
            .enumerate()
        {
            let row = Rect::new(body.x, body.y + offset as u16, body.width, 1);
            self.hits.push((row, i + 1));
            let label = clean(&format!(
                "{} {}  ·  {}",
                if self.selected == i + 1 { "›" } else { " " },
                p.file_name().unwrap_or_default().to_string_lossy(),
                p.parent().unwrap_or(Path::new("")).display()
            ));
            f.render_widget(Paragraph::new(label).style(style(i + 1)), row);
        }
        let text = if self.error.is_empty() {
            "Type a new name · ↑↓ recent · Enter open · Esc cancel"
        } else {
            &self.error
        };
        f.render_widget(
            Paragraph::new(text).style(t.base().fg(if self.error.is_empty() {
                t.muted
            } else {
                t.bad
            })),
            hint,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_names_cannot_replace_projects_or_escape_the_directory() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let current = dir.path().join("endo.spec.json");
        let old = dir.path().join("prior.spec.json");
        std::fs::write(dir.path().join("saved.spec.json"), "existing")?;
        let mut p = Picker {
            current,
            recent: vec![old.clone()],
            selected: 0,
            name: String::new(),
            error: String::new(),
            hits: vec![],
        };
        for name in ["", "endo", "../escape", "prior", "saved"] {
            p.name = name.into();
            assert!(p.choose().is_err())
        }
        p.name = "α".into();
        assert_eq!(p.choose()?, dir.path().join("α.spec.json"));
        p.input(Event::Key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)));
        assert_eq!(p.choose()?, old);
        Ok(())
    }
}
