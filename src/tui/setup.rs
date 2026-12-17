// @arch module ui: The first-run choice of providers, the Lean download and the offer after a memory stop
//! One dialog for the spec editor, the chat and `endo setup`. Its work runs in a task, so the
//! screen behind it stays live, and a download goes on when the dialog is closed.
use super::theme::theme;
use crate::{
    auth::{clean, Gateway},
    backend::{self, Backends, Inference, Lean},
    lean::{local, MemoryStop},
    toolchain,
};
use anyhow::Result;
use ratatui::{
    crossterm::event::{
        self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
    },
    layout::{Constraint, Layout, Margin, Position, Rect},
    style::{Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
    Frame,
};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{sync::oneshot, task::JoinHandle};

const PROVIDERS: [Inference; 3] = [Inference::Claude, Inference::Codex, Inference::Functorial];
const START: usize = 5;

/// What this machine already has.
#[derive(Clone, Copy, Default)]
struct Found {
    claude: bool,
    codex: bool,
    /// Lean can be installed: Nix is here or can be fetched, or elan is.
    lean: bool,
    ready: bool,
    signed_in: bool,
}

impl Found {
    fn look(gateway: Option<&Gateway>) -> Self {
        Self {
            claude: backend::find("claude").is_some(),
            codex: backend::find("codex").is_some(),
            lean: toolchain::can_fetch() || backend::find("elan").is_some(),
            ready: local::ready(),
            signed_in: gateway.is_some_and(|g| g.signed_in().unwrap_or(false)),
        }
    }
    fn has(self, p: Inference) -> bool {
        match p {
            Inference::Claude => self.claude,
            Inference::Codex => self.codex,
            // An added agent is checked when it is chosen, with /agents.
            Inference::Functorial | Inference::Custom(_) => true,
        }
    }
    /// Prefer what works without an account.
    fn suggest(self) -> Backends {
        Backends {
            inference: PROVIDERS
                .into_iter()
                .find(|p| self.has(*p))
                .unwrap_or_default(),
            lean: if self.lean {
                Lean::Local
            } else {
                Lean::Functorial
            },
        }
    }
}

// @arch node: The pages of the dialog
#[derive(Clone, Debug, PartialEq)]
enum Page {
    Choose,
    SignIn,
    Download,
    /// Lean ran out of memory here: offer Functorial.
    Upgrade(String),
    Failed(String),
}

// @arch node: What a key asks the dialog to do
#[derive(Debug, PartialEq)]
enum Do {
    Save,
    /// Save from the local Lean row, which never opens a browser.
    SaveLocal,
    Upgrade,
    Retry,
    Close,
}

// @arch node: The dialog, its choice and the task it waits for
// @arch states setup: First run and upgrade
pub struct Modal {
    page: Page,
    choice: Backends,
    found: Found,
    row: usize,
    note: String,
    url: Arc<Mutex<String>>,
    task: Option<JoinHandle<()>>,
    done: Option<oneshot::Receiver<Result<String>>>,
    /// Download in the background, and come back only if it fails.
    hidden: bool,
    upgrade: bool,
    buttons: Vec<(Rect, usize)>,
}

impl Modal {
    fn new(page: Page, found: Found) -> Self {
        Self {
            page,
            choice: found.suggest(),
            found,
            row: START,
            note: String::new(),
            url: Default::default(),
            task: None,
            done: None,
            hidden: false,
            upgrade: false,
            buttons: Vec::new(),
        }
    }

    // @arch node: Open on the first start without an account or a choice
    pub fn first_run() -> Option<Self> {
        if backend::chosen() {
            return None;
        }
        let gateway = Gateway::open(false).ok()?;
        // @arch state setup: [*] -> Choose: no account and no saved choice, or endo setup
        (!gateway.signed_in().unwrap_or(false))
            .then(|| Self::new(Page::Choose, Found::look(Some(&gateway))))
    }

    fn reopen() -> Self {
        let gateway = Gateway::open(false).ok();
        let mut m = Self::new(Page::Choose, Found::look(gateway.as_ref()));
        if backend::chosen() {
            m.choice = backend::current();
        }
        m
    }

    pub fn visible(&self) -> bool {
        !self.hidden
    }

    // @arch node: Advance the dialog before each frame, and return a notice when it is finished
    /// Opens the offer when Lean has run out of memory on this machine.
    pub fn tick(slot: &mut Option<Self>, muted: &mut bool) -> Option<String> {
        if slot.is_none() && !*muted {
            if let Some(reason) = MemoryStop::take() {
                // @arch state setup: [*] -> Upgrade: Lean ran out of memory on this machine
                let gateway = Gateway::open(false).ok();
                let mut m = Self::new(Page::Upgrade(reason), Found::look(gateway.as_ref()));
                m.row = 0;
                *slot = Some(m);
                // Offer once. The error itself is shown every time.
                *muted = true;
            }
        }
        let modal = slot.as_mut()?;
        let finished = modal.poll()?;
        *slot = None;
        Some(finished)
    }

    fn poll(&mut self) -> Option<String> {
        let result = match self.done.as_mut()?.try_recv() {
            Ok(result) => result,
            Err(oneshot::error::TryRecvError::Empty) => return None,
            Err(_) => Err(anyhow::anyhow!("the setup task stopped")),
        };
        self.done = None;
        self.advance(result)
    }

    // @arch node: Move to the next page when a sign-in or a download ends
    /// `Some` closes the dialog.
    fn advance(&mut self, result: Result<String>) -> Option<String> {
        match result {
            Ok(message) if self.page == Page::SignIn => {
                self.found.signed_in = true;
                if self.upgrade {
                    return Some(switched(&message));
                }
                self.note = message;
                if self.choice.lean == Lean::Local && !self.found.ready {
                    // @arch state setup: SignIn -> Download: signed in, and Lean is local
                    self.download();
                    return None;
                }
                // @arch state setup: SignIn -> [*]: signed in
                Some(self.note.clone())
            }
            // @arch state setup: Download -> [*]: Lean and Mathlib are ready
            Ok(message) => Some(message),
            Err(e) => {
                // @arch state setup: SignIn -> Failed: denied, timed out or offline
                // @arch state setup: Download -> Failed: no space, no network or no Nix
                self.page = Page::Failed(clean(&format!("{e:#}")));
                self.hidden = false;
                self.row = 0;
                None
            }
        }
    }

    fn run(&mut self, work: impl std::future::Future<Output = Result<String>> + Send + 'static) {
        let (tx, rx) = oneshot::channel();
        self.done = Some(rx);
        self.task = Some(tokio::spawn(async move {
            let _ = tx.send(work.await);
        }));
    }

    // @arch node: Start the same browser sign-in as `endo auth login`
    fn sign_in(&mut self) {
        self.page = Page::SignIn;
        let url = self.url.clone();
        self.run(async move {
            let gateway = Gateway::open(false)?;
            gateway
                .login(false, |u| *url.lock().unwrap() = u.to_owned())
                .await
        });
    }

    fn download(&mut self) {
        self.page = Page::Download;
        self.run(async {
            local::prepare().await?;
            Ok("Lean and Mathlib are ready on this computer".into())
        });
    }

    // @arch node: Save the choice and start what it needs
    fn apply(&mut self, what: Do) -> Option<String> {
        match what {
            Do::Save | Do::SaveLocal => {
                if let Err(e) = backend::save(self.choice) {
                    self.note = clean(&format!("{e:#}"));
                    return None;
                }
                let needs_account = self.choice.account() && !self.found.signed_in;
                if needs_account && what == Do::Save {
                    // @arch state setup: Choose -> SignIn: Functorial Lean, or Start with any part on Functorial
                    self.sign_in();
                } else if self.choice.lean == Lean::Local && !self.found.ready {
                    // @arch state setup: Choose -> Download: Lean is local and not here yet
                    self.download();
                } else {
                    // @arch state setup: Choose -> [*]: nothing to fetch
                    return Some(format!(
                        "Saved. Models: {}. Lean: {}.{}",
                        self.choice.inference.name(),
                        self.choice.lean.name(),
                        if needs_account {
                            " Run `endo auth login` before you use Functorial's models."
                        } else {
                            ""
                        }
                    ));
                }
                None
            }
            Do::Upgrade => {
                // @arch state setup: Upgrade -> SignIn: accept
                self.upgrade = true;
                if self.found.signed_in {
                    return Some(switched(""));
                }
                self.sign_in();
                None
            }
            Do::Retry if self.upgrade => {
                self.sign_in();
                None
            }
            Do::Retry => {
                // @arch state setup: Failed -> Choose: try again
                self.page = Page::Choose;
                self.row = START;
                None
            }
            Do::Close if self.page == Page::Download => {
                self.hidden = true;
                None
            }
            Do::Close => {
                if let Some(task) = self.task.take() {
                    task.abort();
                }
                // @arch state setup: Upgrade -> [*]: not now
                Some(String::new())
            }
        }
    }

    // @arch node: Handle an event while the dialog is open, and return a notice if that closes it
    pub fn input(slot: &mut Option<Self>, event: &Event) -> Option<String> {
        let modal = slot.as_mut()?;
        let what = match event {
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                let quit = k.modifiers.contains(KeyModifiers::CONTROL)
                    && matches!(k.code, KeyCode::Char('c' | 'q'));
                modal.key(if quit { KeyCode::Esc } else { k.code })
            }
            Event::Mouse(m) if m.kind == MouseEventKind::Down(MouseButton::Left) => {
                let at = Position::new(m.column, m.row);
                let hit = modal.buttons.iter().find(|(r, _)| r.contains(at));
                let row = hit.map(|(_, row)| *row)?;
                modal.row = row;
                // A click on a choice only chooses it. Start is there to finish with the mouse.
                modal.key(KeyCode::Char(' '))
            }
            _ => None,
        }?;
        let notice = modal.apply(what)?;
        *slot = None;
        Some(notice)
    }

    fn key(&mut self, code: KeyCode) -> Option<Do> {
        let rows = match self.page {
            Page::Choose => START + 1,
            Page::Upgrade(_) | Page::Failed(_) => 2,
            _ => 1,
        };
        match code {
            KeyCode::Esc => return Some(Do::Close),
            KeyCode::Up | KeyCode::BackTab | KeyCode::Left => {
                self.row = (self.row + rows - 1) % rows
            }
            KeyCode::Down | KeyCode::Tab | KeyCode::Right => self.row = (self.row + 1) % rows,
            KeyCode::Enter | KeyCode::Char(' ') => {
                return match (&self.page, self.row) {
                    (Page::Choose, START) => Some(Do::Save),
                    // Lean is the last choice, so Enter there also finishes. Space only chooses.
                    (Page::Choose, row) => {
                        let last = row >= PROVIDERS.len() && code == KeyCode::Enter;
                        (self.pick(row) && last).then_some(match self.choice.lean {
                            Lean::Local => Do::SaveLocal,
                            Lean::Functorial => Do::Save,
                        })
                    }
                    (Page::Upgrade(_), 0) => Some(Do::Upgrade),
                    (Page::Failed(_), 0) => Some(Do::Retry),
                    _ => Some(Do::Close),
                };
            }
            _ => (),
        }
        None
    }

    /// False when the row cannot be chosen. The note then says why.
    fn pick(&mut self, row: usize) -> bool {
        self.note.clear();
        match row {
            0..=2 => {
                let p = PROVIDERS[row];
                if self.found.has(p) {
                    self.choice.inference = p;
                } else {
                    self.note = format!("{} is not installed on this computer", p.name());
                }
            }
            3 if !self.found.lean => {
                self.note = "Install Nix first: https://nixos.org/download".into();
            }
            3 => self.choice.lean = Lean::Local,
            _ => self.choice.lean = Lean::Functorial,
        }
        self.note.is_empty()
    }

    // @arch node: Draw the dialog over whatever is on screen
    pub fn draw(&mut self, f: &mut Frame) {
        self.buttons.clear();
        if self.hidden {
            return;
        }
        let t = theme();
        let full = f.area();
        let height = match &self.page {
            Page::Choose => 18,
            Page::SignIn => 11,
            _ => 13,
        };
        let area = full.inner(Margin {
            horizontal: full.width.saturating_sub(80) / 2,
            vertical: full.height.saturating_sub(height) / 2,
        });
        f.buffer_mut()
            .set_style(full, Style::default().add_modifier(Modifier::DIM));
        f.render_widget(Clear, area);
        let title = match &self.page {
            Page::Choose => " Set up Endo ",
            Page::SignIn => " Sign in to Functorial ",
            Page::Download => " Setting up Lean ",
            Page::Upgrade(_) => " Lean ran out of memory ",
            Page::Failed(_) => " Setup did not finish ",
        };
        let edge = match &self.page {
            Page::Upgrade(_) | Page::Failed(_) => t.bad,
            _ => t.neural,
        };
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .title(title)
            .style(t.base())
            .border_style(t.base().fg(edge).bold());
        let inner = block.inner(area).inner(Margin {
            horizontal: 1,
            vertical: 0,
        });
        f.render_widget(block, area);
        let [body, buttons, help] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        let text = |f: &mut Frame, lines: Vec<Line>| {
            f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body)
        };
        let dim = |s: &str| Line::styled(s.to_owned(), t.dim());
        let (labels, keys): (&[&str], _) = match self.page.clone() {
            Page::Choose => {
                self.options(f, body);
                (
                    &[" Start "],
                    "↑↓ move · Space choose · Enter on Lean saves and closes · Esc decide later",
                )
            }
            Page::SignIn => {
                let url = self.url.lock().unwrap().clone();
                text(
                    f,
                    vec![
                        Line::raw("Finish in your browser. You can create an account and subscribe there."),
                        Line::raw(""),
                        dim("If it did not open, use this address:"),
                        Line::styled(url, t.base().fg(t.neural)),
                    ],
                );
                (&[], "Waiting for the browser · Esc cancel")
            }
            Page::Download => {
                let now = toolchain::progress().unwrap_or_else(|| "starting".into());
                text(
                    f,
                    vec![
                        Line::raw("Downloading Lean and Mathlib into ~/.endo. This happens once and takes a few minutes or more, depending on your connection."),
                        Line::raw(""),
                        Line::styled(now, t.base().fg(t.lean)),
                        Line::raw(""),
                        dim("You can write while it runs. The first check waits for it."),
                    ],
                );
                (&[], "Esc continue in the background")
            }
            Page::Upgrade(reason) => {
                text(
                    f,
                    vec![
                        Line::raw(reason),
                        Line::raw(""),
                        Line::raw("This says nothing about whether your code is right. Functorial can check it on servers with more memory. That needs an account with a subscription."),
                        Line::raw(""),
                        dim("Your models keep running where they run now."),
                    ],
                );
                (
                    if self.found.signed_in {
                        &[" Check Lean on Functorial ", " Not now "]
                    } else {
                        &[" Create an account or sign in ", " Not now "]
                    },
                    "←→ move · Enter choose · Esc not now",
                )
            }
            Page::Failed(why) => {
                text(f, why.lines().map(|l| Line::raw(l.to_owned())).collect());
                (
                    &[" Try again ", " Close "],
                    "←→ move · Enter choose · Esc close",
                )
            }
        };
        let first = if self.page == Page::Choose { START } else { 0 };
        let mut x = buttons.x;
        for (i, label) in labels.iter().enumerate() {
            let w = (label.len() as u16).min(buttons.right().saturating_sub(x));
            let r = Rect::new(x, buttons.y, w, buttons.height);
            let style = if self.row == first + i {
                t.base().fg(t.panel).bg(t.neural).bold()
            } else {
                t.base().bg(t.panel)
            };
            f.render_widget(Line::styled(*label, style), r);
            self.buttons.push((r, first + i));
            x += w + 2;
        }
        f.render_widget(Line::styled(keys, t.dim()), help);
    }

    fn options(&mut self, f: &mut Frame, area: Rect) {
        let t = theme();
        let found = self.found;
        let installed = |yes: bool| {
            if yes {
                "uses the sign-in it already has"
            } else {
                "not installed"
            }
        };
        let account = if found.signed_in {
            "signed in"
        } else {
            "needs an account"
        };
        let rows = [
            (
                "Claude Code",
                installed(found.claude).to_owned(),
                found.claude,
            ),
            ("Codex", installed(found.codex).to_owned(), found.codex),
            (
                "Functorial",
                format!("Ergo, a model for Lean · {account}"),
                true,
            ),
            (
                "This computer",
                match (found.ready, found.lean) {
                    (true, _) => "ready".into(),
                    (_, true) => "free · downloads about 11 GB with Mathlib".into(),
                    _ => "needs Nix: https://nixos.org/download".into(),
                },
                found.lean,
            ),
            (
                "Functorial",
                format!("nothing to download, more memory · {account}"),
                true,
            ),
        ];
        let picked = |i: usize| match i {
            0..=2 => PROVIDERS[i] == self.choice.inference,
            3 => self.choice.lean == Lean::Local,
            _ => self.choice.lean == Lean::Functorial,
        };
        let mut lines = vec![
            Line::styled(
                "Choose what Endo uses. `/agents` or `endo setup` changes this later.",
                t.dim(),
            ),
            Line::raw(""),
        ];
        for (i, (name, about, usable)) in rows.into_iter().enumerate() {
            if i == 0 {
                lines.push("Models".bold().into());
            } else if i == 3 {
                lines.push(Line::raw(""));
                lines.push("Lean".bold().into());
            }
            let y = area.y + lines.len() as u16;
            if y < area.bottom() {
                self.buttons.push((Rect::new(area.x, y, area.width, 1), i));
            }
            let ink = if usable { t.fg } else { t.muted };
            let mut line = Line::from(vec![
                Span::styled(if picked(i) { " ● " } else { " ○ " }, t.base().fg(t.neural)),
                Span::styled(format!("{name:<15}"), t.base().fg(ink)),
                Span::styled(about, t.dim()),
            ]);
            if self.row == i {
                line = line.style(t.base().bg(t.panel)).bold();
            }
            lines.push(line);
        }
        lines.push(Line::raw(""));
        lines.push(if self.note.is_empty() {
            Line::styled(
                "Checking Lean here runs the file as you. Check only code you trust.",
                t.dim(),
            )
        } else {
            Line::styled(self.note.clone(), t.base().fg(t.bad))
        });
        f.render_widget(Paragraph::new(lines), area);
    }
}

// @arch node: Move Lean to Functorial and say what happened
// @arch state setup: SignIn -> [*]: signed in after the offer, so Lean moves to Functorial
pub fn switched(signed_in: &str) -> String {
    let moved = match backend::upgrade_lean() {
        Ok(true) if backend::current().lean == Lean::Functorial => {
            "Lean now runs on Functorial. `endo setup` changes this."
        }
        Ok(true) => "ENDO_LEAN still selects this computer. Unset it to use Functorial.",
        Ok(false) if backend::current().lean == Lean::Local => {
            "ENDO_LEAN selects this computer. Unset it to use Functorial."
        }
        Ok(false) => "",
        Err(_) => "Could not save the choice. Run `endo setup`.",
    };
    format!("{signed_in} {moved}").trim().to_owned()
}

// @arch node: Show the dialog by itself for `endo setup`
// @arch io user: Keys and mouse events
pub async fn run() -> Result<String> {
    super::theme::follow_system();
    toolchain::attach_screen();
    let mut terminal = ratatui::try_init()?;
    let _restore = super::Restore;
    ratatui::crossterm::execute!(std::io::stdout(), event::EnableMouseCapture)?;
    let mut slot = Some(Modal::reopen());
    loop {
        if let Some(notice) = Modal::tick(&mut slot, &mut true) {
            return Ok(notice);
        }
        terminal.draw(|f| {
            f.render_widget(Block::default().style(theme().base()), f.area());
            if let Some(m) = &mut slot {
                m.draw(f);
            }
        })?;
        if event::poll(Duration::from_millis(100))? {
            if let Some(notice) = Modal::input(&mut slot, &event::read()?) {
                return Ok(notice);
            }
            // Nothing is behind this screen to return to.
            if slot.as_ref().is_some_and(|m| !m.visible()) {
                return Ok("Setup stopped. The next Lean check resumes the download.".into());
            }
        }
        tokio::task::yield_now().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{backend::TestBackend, Terminal};

    const ALL: Found = Found {
        claude: true,
        codex: true,
        lean: true,
        ready: false,
        signed_in: false,
    };

    fn screen(m: &mut Modal, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| m.draw(f)).unwrap();
        let cells = &t.backend().buffer().content;
        cells
            .chunks(w.into())
            .map(|r| r.iter().map(|c| c.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn suggest_what_is_installed_and_fall_back_to_functorial() {
        assert!(!ALL.suggest().account());
        let codex = Found {
            claude: false,
            ..ALL
        };
        assert_eq!(codex.suggest().inference, Inference::Codex);
        assert_eq!(Found::default().suggest(), Backends::default());
    }

    #[test]
    fn choose_with_the_keyboard_or_mouse_but_never_something_missing() {
        let mut m = Modal::new(
            Page::Choose,
            Found {
                codex: false,
                ..ALL
            },
        );
        let text = screen(&mut m, 100, 30);
        for s in [
            "Set up Endo",
            "● Claude Code",
            "● This computer",
            "11 GB",
            "not installed",
        ] {
            assert!(text.contains(s), "{s}\n{text}");
        }
        assert_eq!(m.key(KeyCode::Enter), Some(Do::Save));
        // Wraps from Start to the first row.
        for _ in 0..2 {
            assert_eq!(m.key(KeyCode::Down), None);
        }
        m.key(KeyCode::Enter);
        assert_eq!(m.choice.inference, Inference::Claude);
        assert!(screen(&mut m, 100, 30).contains("Codex is not installed"));
        m.key(KeyCode::Down);
        m.key(KeyCode::Char(' '));
        assert_eq!(m.choice.inference, Inference::Functorial);
        let (r, _) = m.buttons[4];
        let click = Event::Mouse(event::MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: r.x + 3,
            row: r.y,
            modifiers: KeyModifiers::NONE,
        });
        let mut slot = Some(m);
        assert!(Modal::input(&mut slot, &click).is_none());
        let m = slot.as_mut().unwrap();
        assert_eq!(m.choice.lean, Lean::Functorial);
        assert!(screen(m, 100, 30).contains("● Functorial     nothing to download"));
        let esc = Event::Key(KeyCode::Esc.into());
        assert_eq!(Modal::input(&mut slot, &esc).as_deref(), Some(""));
        assert!(slot.is_none());
    }

    #[test]
    fn enter_on_lean_finishes_and_space_only_chooses() {
        let mut m = Modal::new(Page::Choose, ALL);
        m.choice.lean = Lean::Functorial;
        m.row = 3;
        assert_eq!(m.key(KeyCode::Char(' ')), None);
        assert_eq!(m.choice.lean, Lean::Local);
        m.choice.lean = Lean::Functorial;
        assert_eq!(m.key(KeyCode::Enter), Some(Do::SaveLocal));
        assert_eq!(m.choice.lean, Lean::Local);
        m.row = 4;
        assert_eq!(m.key(KeyCode::Enter), Some(Do::Save));
        assert_eq!(m.choice.lean, Lean::Functorial);
        // A model is not the last choice.
        m.row = 1;
        assert_eq!(m.key(KeyCode::Enter), None);
        assert_eq!(m.choice.inference, Inference::Codex);
        // What cannot be installed is not saved.
        m.found.lean = false;
        m.row = 3;
        assert_eq!(m.key(KeyCode::Enter), None);
        assert_eq!(m.choice.lean, Lean::Functorial);
        assert!(screen(&mut m, 100, 30).contains("Install Nix first"));
    }

    #[test]
    fn a_memory_stop_leads_to_the_sign_in() {
        let mut m = Modal::new(Page::Upgrade("Lean passed 900 MiB.".into()), ALL);
        m.row = 0;
        let text = screen(&mut m, 90, 24);
        for s in [
            "Lean ran out of memory",
            "900 MiB",
            "subscription",
            "Create an account or sign in",
            "Not now",
        ] {
            assert!(text.contains(s), "{s}\n{text}");
        }
        assert_eq!(m.key(KeyCode::Enter), Some(Do::Upgrade));
        m.key(KeyCode::Right);
        assert_eq!(m.key(KeyCode::Enter), Some(Do::Close));
        m.page = Page::SignIn;
        *m.url.lock().unwrap() = "https://id.example/oauth/authorize?x=1".into();
        assert!(screen(&mut m, 90, 24).contains("id.example/oauth/authorize"));
        assert!(m.advance(Err(anyhow::anyhow!("Sign-in denied."))).is_none());
        assert!(screen(&mut m, 90, 24).contains("Sign-in denied."));
        assert_eq!(m.key(KeyCode::Enter), Some(Do::Retry));
    }

    #[test]
    fn a_download_continues_when_hidden_and_returns_if_it_fails() {
        let mut m = Modal::new(Page::Download, ALL);
        assert!(m.apply(Do::Close).is_none() && !m.visible());
        assert!(!screen(&mut m, 80, 24).contains("Setting up Lean"));
        assert!(m.advance(Err(anyhow::anyhow!("no space"))).is_none());
        assert!(m.visible() && screen(&mut m, 80, 24).contains("no space"));
        m.page = Page::Download;
        assert_eq!(m.advance(Ok("ready".into())).as_deref(), Some("ready"));
        for (w, h) in [(80, 24), (30, 8), (6, 4), (2, 1)] {
            for page in [
                Page::Choose,
                Page::SignIn,
                Page::Download,
                Page::Upgrade("x".into()),
            ] {
                m.page = page;
                screen(&mut m, w, h);
            }
        }
    }
}
