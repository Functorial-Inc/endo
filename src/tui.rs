// @arch module ui: The standalone chat: its state and event loop
//! One transcript. A turn, a shell command or model discovery can be stopped
//! while the editor stays live for the next draft.
pub(crate) mod editor;
mod feedback;
pub(crate) mod highlight;
mod input;
mod latex;
mod pointer;
mod restart;
pub(crate) mod screen;
pub(crate) mod symbols;
pub(crate) mod theme;

use crate::accounting::Meter;
use crate::agent::{Agent, Update};
use crate::auth::{self, clean};
use crate::inference::Reply;
use crate::shell;
use anyhow::Result;
use editor::Editor;
use ratatui::crossterm::{
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    },
    execute,
};
use serde::{Deserialize, Serialize};
use std::{io::stdout, path::PathBuf, time::Duration};

#[derive(Serialize, Deserialize)]
enum Item {
    User(String),
    Answer(String),
    Tool(String, Option<bool>),
    Notice(String),
    Error(String),
}

// @arch node: What a key press asks the loop to do
enum Action {
    Open(&'static [&'static str]),
    Send(String),
    Feedback(serde_json::Value),
    Shell(String),
    Models(Option<String>),
    Restart,
    Cancel,
    Clear,
    Quit,
}

// @arch node: The transcript, the draft and everything drawn around them
#[derive(Default)]
struct Chat {
    pointer: pointer::Pointer,
    tool_anchor: Option<usize>,
    last_group: Option<usize>,
    open_tools: std::collections::HashSet<usize>,
    tool_results: std::collections::HashMap<usize, String>,
    items: Vec<Item>,
    feedback: feedback::Feedback,
    notes: String,
    shell_log: Vec<Item>,
    running_shell: bool,
    editor: Editor,
    root: PathBuf,
    history_path: Option<PathBuf>,
    files: Vec<String>,
    selected: usize,
    scroll: usize,
    drawn: usize,
    page: usize,
    width: usize,
    quit_armed: bool,
    tick: usize,
    model: String,
    effort: Option<String>,
    meter: Meter,
    window: u32,
    login: String,
}

impl Chat {
    // @arch node: Set up the chat, and resume after /restart
    fn start(agent: &mut Agent, resume: Option<String>) -> Result<Self> {
        let history_path = std::env::var_os("ENDO_HISTORY")
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|h| PathBuf::from(h).join(".endo/history").into_os_string())
            })
            .filter(|p| !p.is_empty())
            .map(PathBuf::from);
        let mut chat = Self {
            editor: Editor::configured(),
            root: agent.root.clone(),
            history_path,
            feedback: feedback::Feedback::from_env(),
            ..Self::default()
        };
        if let Some(tag) = resume {
            restart::load(&tag, agent, &mut chat)?;
        }
        if let Some(path) = &chat.history_path {
            chat.editor.load_history(path);
        }
        chat.model = agent.session.model.clone();
        chat.window = agent.session.window;
        chat.meter = agent.session.meter;
        chat.effort = agent.session.effort.clone();
        Ok(chat)
    }

    fn update(&mut self, event: Update) {
        match event {
            Update::Meter(meter, window) => {
                self.meter = meter;
                self.window = window;
            }
            Update::Login(url) => self.login = url,
            Update::Notice(s) => self.items.push(Item::Notice(s)),
            Update::Text(text) => match self.items.last_mut() {
                Some(Item::Answer(s)) => s.push_str(&text),
                _ => self.items.push(Item::Answer(text)),
            },
            Update::Tool(name) => self.items.push(Item::Tool(name, None)),
            Update::Result { ok, text } => {
                if let Some(Item::Tool(_, status)) = self.items.last_mut() {
                    *status = Some(ok);
                    self.tool_results.insert(self.items.len() - 1, clean(&text));
                }
                if !ok {
                    let message = text.lines().take(6).collect::<Vec<_>>().join("\n");
                    self.items
                        .push(Item::Error(message.chars().take(800).collect()));
                }
            }
        }
    }

    // @arch node: Run a !command beside whatever the model is doing
    fn start_shell(
        &mut self,
        cmd: String,
    ) -> impl std::future::Future<Output = (String, Result<String>)> + 'static {
        self.running_shell = true;
        self.shell_log.push(Item::Tool(format!("! {cmd}"), None));
        let root = self.root.clone();
        async move {
            let result = shell::run(&root, &cmd).await;
            (cmd, result)
        }
    }

    fn finish_shell(&mut self, result: Option<(String, Result<String>)>) {
        self.running_shell = false;
        let ok = result.as_ref().is_some_and(|(_, r)| r.is_ok());
        if let Some(Item::Tool(_, status)) = self.shell_log.last_mut() {
            *status = Some(ok);
        }
        let Some((cmd, result)) = result else {
            self.shell_log.push(Item::Notice("Command stopped.".into()));
            return;
        };
        let text = result.unwrap_or_else(|e| clean(&format!("{e:#}")));
        self.notes.push_str(&format!(
            "I ran this command in the working directory:\n$ {cmd}\n{text}\n\n"
        ));
        self.shell_log.push(if ok {
            Item::Notice(text)
        } else {
            Item::Error(text)
        });
    }

    fn stop(&mut self) {
        self.feedback.clear();
        if let Some(Item::Tool(_, status @ None)) = self.items.last_mut() {
            *status = Some(false);
        }
        self.items
            .push(Item::Notice("Stopped. Existing edits were kept.".into()));
    }

    fn clear(&mut self, agent: &mut Agent) {
        agent.clear();
        self.feedback.clear();
        self.meter = agent.session.meter;
        self.notes.clear();
        self.items.clear();
        self.open_tools.clear();
        self.last_group = None;
        self.tool_results.clear();
        self.scroll = 0;
        self.drawn = 0;
    }
}

// @arch node: Do one action against the agent
async fn work(
    agent: &mut Agent,
    action: &Action,
    notes: &str,
    mut emit: impl FnMut(Update),
) -> Result<Option<Reply>> {
    match action {
        Action::Send(prompt) => {
            agent.sign_in(&mut emit).await?;
            // @arch step turn 20: tui -> agent: turn(prompt, notes)
            return agent.turn(prompt.clone(), notes, emit).await.map(Some);
        }
        Action::Models(pick) => {
            agent.sign_in(&mut emit).await?;
            emit(Update::Notice(agent.models(pick.as_deref()).await?));
        }
        Action::Feedback(body) => {
            let receipt = feedback::send(&agent.gateway, body).await?;
            emit(Update::Notice(receipt.to_owned()));
        }
        Action::Shell(_) => (),
        _ => unreachable!(),
    }
    Ok(None)
}

// Restore the terminal even if the outer Ctrl+C handler drops the UI future.
struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = execute!(stdout(), DisableBracketedPaste, DisableMouseCapture);
        ratatui::restore();
    }
}

// @arch node: The event loop: draw, read a key, and stay live while work runs
// @arch io user: Keys, pastes and mouse events
// @arch io executable: /spec and /lean repl run Endo again in this terminal
pub async fn run(mut agent: Agent, resume: Option<String>) -> Result<()> {
    let mut chat = Chat::start(&mut agent, resume)?;
    theme::follow_system();
    let mut terminal = ratatui::try_init()?;
    let mut restore = Restore;
    execute!(stdout(), EnableBracketedPaste, EnableMouseCapture)?;
    loop {
        terminal.draw(|f| chat.draw(f, false))?;
        if !event::poll(Duration::from_millis(400))? {
            continue;
        }
        let Some(action) = chat.input(event::read()?, false) else {
            continue;
        };
        agent.session.effort = chat.effort.clone();
        match action {
            Action::Quit => return Ok(()),
            Action::Open(args) => {
                drop(restore);
                let status = tokio::process::Command::new(std::env::current_exe()?)
                    .args(args)
                    .kill_on_drop(true)
                    .status()
                    .await;
                terminal = ratatui::try_init()?;
                restore = Restore;
                execute!(stdout(), EnableBracketedPaste, EnableMouseCapture)?;
                if !matches!(status,Ok(s) if s.success()) {
                    chat.items.push(Item::Error(format!(
                        "{} exited unsuccessfully",
                        args.join(" ")
                    )));
                }
                continue;
            }
            Action::Clear => {
                chat.clear(&mut agent);
                continue;
            }
            Action::Restart => {
                // @arch step feedback 10: tui -> tui::feedback: offer(prompt, reply)
                chat.feedback.clear();
                // @arch step restart 20: tui -> auth: finish_refresh()
                auth::finish_refresh().await;
                // @arch step restart 30: tui -> tui::restart: prepare(agent, chat)
                match restart::prepare(&agent, &chat) {
                    Ok(saved) => {
                        drop(restore);
                        return restart::exec(saved);
                    }
                    Err(e) => chat
                        .items
                        .push(Item::Error(clean(&format!("Could not restart: {e:#}")))),
                }
                continue;
            }
            Action::Cancel => continue,
            _ => (),
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let notes = chat.notes.clone();
        let result = {
            let task = work(&mut agent, &action, &notes, |update| {
                let _ = tx.send(update);
            });
            tokio::pin!(task);
            // A !command stays available during sign-in, model streams and
            // tool calls. Keep its output separate from streamed answer text.
            let mut command = match &action {
                Action::Shell(cmd) => Some(Box::pin(chat.start_shell(cmd.clone()))),
                _ => None,
            };
            terminal.draw(|f| chat.draw(f, true))?;
            let mut done = None;
            'working: loop {
                tokio::select! {
                    result=&mut task, if done.is_none() => done = Some(result),
                    output=async {command.as_mut().unwrap().await}, if command.is_some() => {
                        chat.finish_shell(Some(output));
                        command = None;
                    }
                    _=tokio::time::sleep(Duration::from_millis(40))=>(),
                };
                for update in rx.try_iter() {
                    chat.update(update);
                }
                if done.is_some() && command.is_none() {
                    break done;
                }
                while event::poll(Duration::ZERO)? {
                    match chat.input(event::read()?, true) {
                        Some(Action::Quit) => return Ok(()),
                        Some(Action::Shell(cmd)) => command = Some(Box::pin(chat.start_shell(cmd))),
                        Some(Action::Cancel) if command.is_some() => {
                            command = None;
                            chat.finish_shell(None);
                        }
                        Some(Action::Cancel) => break 'working None,
                        _ => (),
                    }
                }
                chat.tick = chat.tick.wrapping_add(1);
                terminal.draw(|f| chat.draw(f, true))?;
            }
        };
        chat.login.clear();
        chat.meter = agent.session.meter;
        chat.model = agent.session.model.clone();
        chat.window = agent.session.window;
        match (action, result) {
            (_, None) => chat.stop(),
            (_, Some(Err(e))) => chat.items.push(Item::Error(clean(&format!("{e:#}")))),
            (Action::Send(prompt), Some(Ok(Some(reply)))) => {
                chat.notes.drain(..notes.len());
                chat.feedback
                    .offer(prompt, reply, chat.editor.is_empty() && chat.scroll == 0);
            }
            (Action::Feedback(_), Some(Ok(_))) => chat.feedback.clear(),
            _ => (),
        }
        chat.items.append(&mut chat.shell_log);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    use ratatui::Terminal;

    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn one_turn_at_a_time_with_a_unicode_draft() {
        let mut chat = Chat::default();
        for c in r"\forall n : \N".chars() {
            chat.input(key(KeyCode::Char(c)), false);
        }
        assert!(
            matches!(chat.input(key(KeyCode::Enter),false),Some(Action::Send(s)) if s == "∀ n : ℕ")
        );
        chat.input(Event::Paste("α\r\nβ".into()), true);
        assert!(chat.input(key(KeyCode::Enter), true).is_none());
        assert!(matches!(
            chat.input(key(KeyCode::Esc), true),
            Some(Action::Cancel)
        ));
        assert!(
            matches!(chat.input(key(KeyCode::Enter),false),Some(Action::Send(s)) if s == "α\nβ")
        );
    }

    #[test]
    fn math_survives_streaming_and_terminal_resize() {
        let mut chat = Chat::default();
        let mut term = Terminal::new(TestBackend::new(50, 10)).unwrap();
        for s in [r"Use $\mathbb{", r"R}^3$."] {
            chat.update(Update::Text(s.to_owned()));
            term.draw(|frame| chat.draw(frame, true)).unwrap();
        }
        let surface: String = term
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(surface.contains("Use ℝ³."));
        chat.input(Event::Paste("x\n".repeat(65_536)), false);
        for (w, h) in [(12, 6), (6, 5), (2, 1)] {
            term.backend_mut().resize(w, h);
            term.draw(|frame| chat.draw(frame, false)).unwrap();
        }
    }

    fn type_line(chat: &mut Chat, s: &str) -> Option<Action> {
        chat.input(Event::Paste(s.into()), false);
        chat.input(key(KeyCode::Enter), false)
    }

    fn offer_answer(chat: &mut Chat) {
        chat.feedback.offer(
            "question".into(),
            Reply {
                request_id: Some("a".repeat(32)),
                text: "answer".into(),
                calls: vec![],
            },
            chat.editor.is_empty() && chat.scroll == 0,
        );
    }

    fn ctrl_g() -> Event {
        Event::Key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL))
    }

    #[test]
    fn feedback_takes_one_key_and_never_enters_chat_or_history() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history");
        let mut chat = Chat {
            history_path: Some(path.clone()),
            ..Chat::default()
        };
        offer_answer(&mut chat);
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| chat.draw(f, false)).unwrap();
        let screen: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(screen.contains("How is endo doing?"));
        assert!(screen.contains("0: Bad, 1: Fine, 2: Good, 3: Great!"));
        assert!(matches!(
            chat.input(key(KeyCode::Char('0')), false),
            Some(Action::Feedback(body)) if body["rating"] == 1 && body.get("context").is_none()
        ));
        assert!(chat.feedback.notice().is_none());
        assert!(!path.exists());
        chat.input(key(KeyCode::Up), false);
        assert!(chat.editor.is_empty());
        assert!(chat.input(key(KeyCode::Char('2')), false).is_none());
        assert!(
            matches!(chat.input(key(KeyCode::Enter), false), Some(Action::Send(s)) if s == "2")
        );
        chat.input(ctrl_g(), false);
        assert!(chat.feedback.notice().is_none());
        offer_answer(&mut chat);
        assert!(
            chat.feedback.notice().is_none(),
            "only ask once per session"
        );
        chat.input(ctrl_g(), false);
        chat.input(key(KeyCode::Tab), false);
        assert!(chat.feedback.notice().unwrap().contains("Endo’s answer"));
        chat.input(key(KeyCode::Char('y')), false);
        assert!(matches!(
            chat.input(key(KeyCode::Char('3')), false),
            Some(Action::Feedback(body)) if body["rating"] == 4 && body["context"]["prompt"] == "question"
        ));
        assert_eq!(std::fs::read_to_string(path).unwrap(), "\"2\"\n");
        chat.stop();
        chat.input(ctrl_g(), false);
        assert!(chat.feedback.notice().is_none());
        offer_answer(&mut chat);
        chat.clear(&mut Agent::new().unwrap());
        chat.input(ctrl_g(), false);
        assert!(chat.feedback.notice().is_none());
    }

    #[test]
    fn feedback_leaves_typing_pastes_and_offscreen_digits_in_the_editor() {
        for (first, expected) in [
            (key(KeyCode::Esc), "0"),
            (key(KeyCode::Char('x')), "x0"),
            (key(KeyCode::Char('4')), "40"),
            (Event::Paste("1".into()), "10"),
            (key(KeyCode::Home), "0"),
        ] {
            let mut chat = Chat::default();
            offer_answer(&mut chat);
            assert!(chat.input(first, false).is_none());
            assert!(chat.input(key(KeyCode::Char('0')), false).is_none());
            assert_eq!(chat.editor.string(), expected);
            assert!(chat.feedback.notice().is_none());
        }
        let mut chat = Chat::default();
        chat.input(key(KeyCode::Char('2')), true);
        offer_answer(&mut chat);
        chat.input(ctrl_g(), false);
        assert!(chat.feedback.notice().is_none());
        assert!(chat.input(key(KeyCode::Char('3')), false).is_none());
        assert_eq!(chat.editor.string(), "23");
    }

    #[test]
    fn command_menu_and_emacs_bindings() {
        let mut c = Chat {
            width: 74,
            ..Default::default()
        };
        c.input(key(KeyCode::Char('/')), false);
        assert_eq!(
            c.choices()
                .rows
                .iter()
                .map(|(s, _)| s.as_str())
                .collect::<Vec<_>>(),
            [
                "/help",
                "/models",
                "/effort",
                "/clear",
                "/restart",
                "/quit",
                "/spec",
                "/lean repl"
            ]
        );
        c.input(key(KeyCode::Down), false);
        c.input(key(KeyCode::Tab), false);
        assert_eq!(c.editor.string(), "/models ");
        assert!(
            matches!(type_line(&mut c,"ergo-1.0"),Some(Action::Models(Some(m))) if m=="ergo-1.0")
        );
        type_line(&mut c, "/effort");
        assert_eq!(c.choices().rows.len(), 6);
        c.input(key(KeyCode::Down), false);
        c.input(key(KeyCode::Enter), false);
        assert_eq!(c.effort.as_deref(), Some("low"));
        type_line(&mut c, "/effort invalid");
        assert_eq!(c.effort.as_deref(), Some("low"));
        type_line(&mut c, "/effort default");
        assert!(c.effort.is_none());
        assert!(matches!(type_line(&mut c, "/clear"), Some(Action::Clear)));
        assert!(matches!(
            type_line(&mut c, "/restart"),
            Some(Action::Restart)
        ));
        assert!(matches!(
            type_line(&mut c, "/spec"),
            Some(Action::Open(["spec"]))
        ));
        assert!(matches!(
            type_line(&mut c, "/lean repl"),
            Some(Action::Open(["lean", "repl"]))
        ));
        assert!(matches!(type_line(&mut c, "/quit"), Some(Action::Quit)));
        let ctrl = |ch| Event::Key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL));
        c.input(Event::Paste("α last".into()), false);
        c.input(
            Event::Key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::ALT)),
            false,
        );
        assert_eq!(c.editor.string(), "α ");
        c.input(ctrl('a'), false);
        c.input(key(KeyCode::Char('∀')), false);
        c.input(ctrl('e'), false);
        c.input(ctrl('y'), false);
        assert_eq!(c.editor.string(), "∀α last");
        c.input(ctrl('b'), false);
        assert!(c.input(ctrl('d'), false).is_none());
        assert_eq!(c.editor.string(), "∀α las");
        c.input(ctrl('u'), false);
        assert!(matches!(c.input(ctrl('d'), false), Some(Action::Quit)));
    }

    #[test]
    fn startup_box_help_and_context_fit() {
        let mut chat = Chat {
            window: 200_000,
            model: crate::inference::MODEL.to_string(),
            ..Default::default()
        };
        let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
        let render = |term: &mut Terminal<TestBackend>, c: &mut Chat| {
            term.draw(|f| c.draw(f, false)).unwrap();
            term.backend()
                .buffer()
                .content
                .chunks(80)
                .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
                .collect::<Vec<_>>()
        };
        let rows = render(&mut term, &mut chat);
        assert_eq!(
            rows[0].trim(),
            format!("⟳ Endo v{}  ·  ergo-1.0", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(rows[1].trim(), "⥤ Functorial");
        assert!(rows[2..20].iter().all(|l| l.trim().is_empty()));
        assert!(rows[20].starts_with('╭') && rows[22].ends_with('╯'));
        assert_eq!(term.backend().buffer()[(0, 20)].fg, theme::theme().neural);
        assert!(rows[21].contains("/ for commands, @ for files, ! for the shell"));
        assert!(rows[23].contains("ctx 0/200k 0%") && rows[23].contains("$0.0000"));
        type_line(&mut chat, "/help");
        let rows = render(&mut term, &mut chat);
        assert!(rows[2].contains("Commands") && rows[19].contains("Session"));
        assert!(rows.join(" ").contains("Alt+Backspace"));
    }

    #[tokio::test]
    async fn a_command_can_run_during_streaming() {
        let root = tempfile::tempdir().unwrap();
        let mut c = Chat {
            root: root.path().into(),
            ..Default::default()
        };
        c.update(Update::Text("one".into()));
        c.input(Event::Paste("!echo π".into()), true);
        let Some(Action::Shell(cmd)) = c.input(key(KeyCode::Enter), true) else {
            panic!("shell unavailable")
        };
        let result = c.start_shell(cmd).await;
        c.update(Update::Text(" two".into()));
        c.finish_shell(Some(result));
        assert!(matches!(&c.items[0],Item::Answer(s) if s=="one two"));
        assert!(c.notes.contains("echo π\nπ"));
        assert!(!c.running_shell);
    }

    #[test]
    fn private_restart_round_trip_and_clear() {
        let mut agent = Agent::new().unwrap();
        agent.session.meter.total.cost = 0.1875;
        agent.session.meter.ctx = 521;
        agent.session.effort = Some("high".into());
        let mut chat = Chat {
            notes: "shell output".to_owned(),
            items: vec![Item::Answer("∀".into())],
            ..Default::default()
        };
        let file = restart::prepare(&agent, &chat).unwrap();
        let name = file.path().file_name().unwrap().to_str().unwrap();
        agent.clear();
        chat.notes.clear();
        restart::load(name, &mut agent, &mut chat).unwrap();
        assert!(!file.path().exists());
        assert!(restart::load(name, &mut agent, &mut chat).is_err());
        assert_eq!(agent.session.meter.ctx, 521);
        assert_eq!(agent.session.effort.as_deref(), Some("high"));
        assert_eq!(chat.notes, "shell output");
        assert!(matches!(&chat.items[0], Item::Answer(s) if s=="∀"));
        chat.clear(&mut agent);
        assert_eq!(chat.meter.ctx, 0);
        assert_eq!(chat.meter.total.cost, 0.1875);
        assert!(chat.items.is_empty() && chat.notes.is_empty());
    }
}
