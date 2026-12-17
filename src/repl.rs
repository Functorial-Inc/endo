// @arch module ui: The Lean REPL: prompts, commands and printed answers
//! `endo lean repl`: Lean inputs, one after another, in a session on the
//! cluster or this machine (`session.rs`).
//! Each input runs on the environment the last input that succeeded left; a failed one changes
//! nothing. On a terminal the input is edited inline (`line.rs`) with Lean's `\name` abbreviations
//! and highlighting; from a pipe each line is an input, with no prompts and no colour, and the exit
//! status says whether every input passed.
//!
//! The terminal is touched only by `line.rs` and `Out`, so everything else runs against a loopback
//! gateway in the tests.

mod line;
pub mod paint;

use crate::auth::{clean, Gateway};
use crate::session::{Answer, Session};
use crate::tui::highlight::{highlight, LeanState};
use crate::tui::theme::{theme, Theme};
use anyhow::Result;
use paint::Colors;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use tokio::signal::unix::{signal, Signal, SignalKind};

const HELP: &str = "Each input runs on the environment the last input that succeeded left. An input that fails changes nothing.
  :help        this list
  :reset       back to the base environment
  :load FILE   run a file as one input
  :env [KEY]   show the environment, or start over on another (a build's key, say)
  :q, :quit    leave (so does Ctrl-D)
Enter runs the input, and adds a line while it is unfinished: an open bracket, a line ending in := or by,
or an indented block, which an empty line ends. Alt+Enter, Ctrl+J or a trailing \\ add a line.
Type \\name for a symbol (\\N is ℕ, \\bbZ is ℤ, \\^2 is ²); Tab converts it at once.
Ctrl-C stops a running input and keeps the REPL.";

/// Where printed lines go, and in what colours.
pub struct Out {
    colors: Colors,
    theme: Theme,
}

impl Out {
    fn new(colors: Colors) -> Out {
        Out {
            colors,
            theme: *theme(),
        }
    }

    fn print(&self, lines: &[Line<'_>]) {
        let mut so = std::io::stdout().lock();
        for l in lines {
            let _ = writeln!(so, "{}", paint::line(l, self.colors));
        }
        let _ = so.flush();
    }

    fn say(&self, s: &str) {
        let lines: Vec<Line> = s.lines().map(|l| Line::raw(l.to_owned())).collect();
        self.print(&lines);
    }

    /// A failure or a note, on stderr, line by line: a ratatui `Line` holds no line break.
    fn stderr(&self, s: &str, style: Style) {
        for l in s.lines() {
            let l = Line::styled(l.to_owned(), style);
            eprintln!("{}", paint::line(&l, self.colors));
        }
    }

    fn warn(&self, s: &str) {
        self.stderr(s, Style::default().fg(self.theme.bad));
    }

    fn note(&self, s: &str) {
        self.stderr(s, Style::default().fg(self.theme.muted));
    }
}

/// Highlighted Lean, one line per line of `text`, each indented by `indent`.
fn lean_lines(text: &str, indent: &str, th: &Theme) -> Vec<Line<'static>> {
    let mut st = LeanState::default();
    text.lines()
        .map(|l| {
            let mut spans = vec![Span::raw(indent.to_owned())];
            spans.extend(highlight(l, &mut st, th, Style::default()));
            Line::from(spans)
        })
        .collect()
}

/// A line of a Lean message that holds a term rather than prose: indented, a goal, a hypothesis
/// (`x y : ℕ`) or a case tag.
fn is_term(l: &str) -> bool {
    if l.starts_with([' ', '\t', '⊢']) || l.starts_with("case ") {
        return true;
    }
    l.split_once(" : ").is_some_and(|(names, _)| {
        !names.is_empty()
            && names.split(' ').all(|n| {
                n.chars()
                    .next()
                    .is_some_and(|c| c.is_alphabetic() || c == '_')
                    && n.chars().all(|c| {
                        c.is_alphanumeric() || matches!(c, '_' | '\'' | '.' | '✝') || c > '\u{2000}'
                    })
            })
    })
}

fn severity_style(sev: &str, th: &Theme) -> Style {
    match sev {
        "error" => Style::default().fg(th.bad).add_modifier(Modifier::BOLD),
        "warning" => Style::default().fg(th.lean),
        _ => Style::default().fg(th.muted),
    }
}

fn position(line: Option<u64>, col: Option<u64>) -> String {
    line.zip(col)
        .map(|(l, c)| format!("{l}:{c}: "))
        .unwrap_or_default()
}

// @arch node: Messages, goals and one status line
/// What a person reads for one answer: each message with its position and severity, each
/// `sorry` with its goal, then one status line.
pub fn render(a: &Answer, elapsed: Duration, th: &Theme) -> Vec<Line<'static>> {
    let muted = Style::default().fg(th.muted);
    let mut out = Vec::new();
    for m in &a.messages {
        let sev = clean(&m.severity);
        let sev = if sev.is_empty() { "info".into() } else { sev };
        let text = clean(m.text.trim_end());
        let mut lines = text.lines();
        let first = lines.next().unwrap_or_default();
        let mut head = vec![
            Span::styled(position(m.line, m.col), muted),
            Span::styled(format!("{sev}: "), severity_style(&sev, th)),
        ];
        // An info message is what Lean shows of a term: #eval, #check, a goal.
        let info = matches!(sev.as_str(), "info" | "information");
        let mut st = LeanState::default();
        if info || is_term(first) {
            head.extend(highlight(first, &mut st, th, Style::default()));
        } else {
            head.push(Span::raw(first.to_owned()));
        }
        out.push(Line::from(head));
        for l in lines {
            out.push(if info || is_term(l) {
                Line::from(highlight(l, &mut st, th, Style::default()))
            } else {
                Line::raw(l.to_owned())
            });
        }
    }
    for s in &a.sorries {
        out.push(Line::from(vec![
            Span::styled(position(s.line, s.col), muted),
            Span::styled("sorry", Style::default().fg(th.lean)),
        ]));
        out.extend(lean_lines(&clean(s.goal.trim()), "  ", th));
    }
    let (word, style) = match a.end.as_deref().filter(|e| *e != "done") {
        Some(e) => (format!("ended: {}", clean(e)), Style::default().fg(th.bad)),
        None if a.failed => ("failed".into(), Style::default().fg(th.bad)),
        None => ("ok".into(), Style::default().fg(th.good)),
    };
    let mut status = vec![
        Span::styled(word, style),
        Span::styled(format!(" · {:.2} s", elapsed.as_secs_f64()), muted),
    ];
    if let Some(ms) = a.ms {
        status.push(Span::styled(format!(" · Lean {ms} ms"), muted));
    }
    out.push(Line::from(status));
    out
}

pub enum Step {
    Go,
    Quit,
}

// @arch node: A session and the output it prints to
pub struct Repl {
    gw: Gateway,
    session: Session,
    out: Out,
    /// Some input failed. A pipe's exit status says so.
    pub failed: bool,
}

impl Repl {
    /// Open a session on `key`. A key the service refuses is an error here, before any input.
    pub async fn start(gw: &Gateway, key: &str, out: Out) -> Result<Repl> {
        let mut session = Session::new(gw, key)?;
        session.open().await?;
        Ok(Repl {
            gw: gw.clone(),
            session,
            out,
            failed: false,
        })
    }

    fn notes(&mut self) {
        for n in self.session.take_notes() {
            self.out.note(&n);
        }
    }

    // @arch node: Run a `:command` or Lean
    /// One input: a `:command`, or Lean to run.
    pub async fn input(&mut self, text: &str) -> Step {
        let t = text.trim();
        if t.is_empty() {
            return Step::Go;
        }
        if t.starts_with(':') && !t.contains('\n') {
            return self.command(t).await;
        }
        self.run(text).await;
        Step::Go
    }

    // @arch node: Run Lean and print the answer
    async fn run(&mut self, code: &str) {
        let t0 = Instant::now();
        // @arch step lean-repl 20: repl -> session: run(input)
        let result = self.session.run(code).await;
        self.notes();
        match result {
            Ok(a) => {
                self.failed |= !a.ok();
                self.out.print(&render(&a, t0.elapsed(), &self.out.theme));
            }
            Err(e) => {
                self.failed = true;
                self.out.warn(&clean(&format!("{e:#}")));
            }
        }
    }

    // @arch node: :reset, :env, :load and the rest
    // @arch io worktree: :load reads a file
    async fn command(&mut self, t: &str) -> Step {
        let (cmd, arg) = t
            .split_once(char::is_whitespace)
            .map_or((t, ""), |(c, a)| (c, a.trim()));
        match (cmd, arg) {
            (":q" | ":quit", "") => return Step::Quit,
            (":help" | ":h" | ":?", "") => self.out.say(HELP),
            (":reset", "") => {
                self.session.reset();
                self.out.say(&format!(
                    "Back to the base environment of {}.",
                    self.session.key()
                ));
            }
            (":env", "") => {
                let n = self.session.depth();
                self.out.say(&format!(
                    "{} · {n} input{} since the base",
                    self.session.key(),
                    if n == 1 { "" } else { "s" }
                ));
            }
            (":env", key) => match self.switch(key).await {
                Ok(()) => self
                    .out
                    .say(&format!("Now on {key}, from its base environment.")),
                Err(e) => {
                    self.failed = true;
                    self.out.warn(&clean(&format!("{e:#}")));
                }
            },
            (":load", "") => {
                self.failed = true;
                self.out.warn(":load FILE runs a file as one input.");
            }
            (":load", file) => match std::fs::read_to_string(file) {
                Ok(src) => self.run(&src).await,
                Err(e) => {
                    self.failed = true;
                    self.out.warn(&format!("{file}: {e}"));
                }
            },
            _ => {
                self.failed = true;
                self.out
                    .warn(&format!("Unknown command {cmd}. :help lists the commands."));
            }
        }
        Step::Go
    }

    /// A session on another environment. The old one ends only once the new one is open.
    async fn switch(&mut self, key: &str) -> Result<()> {
        let mut next = Session::new(&self.gw, key)?;
        next.open().await?;
        let mut old = std::mem::replace(&mut self.session, next);
        old.close().await;
        Ok(())
    }

    // @arch node: End the session on the way out
    /// End the session at the service.
    pub async fn close(&mut self) {
        // @arch step lean-repl 130: repl -> session: close on exit
        self.session.close().await;
    }
}

/// `~/.endo/lean_history`, or `ENDO_LEAN_HISTORY`. Empty keeps no history on disk.
fn history_path() -> Option<PathBuf> {
    std::env::var_os("ENDO_LEAN_HISTORY")
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(".endo/lean_history").into_os_string())
        })
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
}

/// What the person or the pipe gave.
enum Got {
    Input(String),
    Eof,
    /// Ctrl-C at the prompt.
    Interrupted,
}

/// Run `fut`, unless Ctrl-C comes first. Only the request stops, not the REPL. One stream for the
/// whole REPL, so a Ctrl-C that lands between two requests waits for the next select.
async fn unless_interrupted<T>(
    sigint: &mut Signal,
    fut: impl std::future::Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        v = fut => Some(v),
        _ = sigint.recv() => None,
    }
}

// @arch node: Read inputs from a terminal or a pipe until the end
// @arch calls: Repl::input, Repl::close · `repl` is bound through a match on Ctrl-C
// @arch io user: Inputs from a terminal or stdin, answers on stdout
pub async fn run(gw: &Gateway, key: Option<String>) -> Result<ExitCode> {
    let key = crate::lean::session_key(key);
    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let out = Out::new(if interactive {
        Colors::detect()
    } else {
        Colors::None
    });
    if interactive {
        out.note(&format!(
            "endo lean repl · {key} · :help lists the commands · Ctrl-D leaves"
        ));
    }
    let mut sigint = signal(SignalKind::interrupt())?;
    let mut repl = match unless_interrupted(&mut sigint, Repl::start(gw, &key, out)).await {
        Some(r) => r?,
        None => return Ok(ExitCode::from(130)),
    };
    let code = if interactive {
        let mut reader = line::Reader::new(history_path(), Colors::detect());
        loop {
            // @arch step lean-repl 10: user -> repl: an input
            let got = tokio::task::block_in_place(|| reader.read());
            match got {
                Ok(Got::Input(s)) => {
                    match unless_interrupted(&mut sigint, repl.input(&s)).await {
                        Some(Step::Go) => (),
                        Some(Step::Quit) => break,
                        None => repl.out.warn("cancelled"),
                    }
                    repl.notes();
                }
                Ok(Got::Interrupted) => repl.out.note("Ctrl-D or :q leaves."),
                Ok(Got::Eof) => break,
                Err(e) => {
                    repl.out.warn(&format!("terminal: {e}"));
                    break;
                }
            }
        }
        ExitCode::SUCCESS
    } else {
        let mut lines = pipe_lines();
        let mut interrupted = false;
        loop {
            let got = match unless_interrupted(&mut sigint, lines.recv()).await {
                None => {
                    interrupted = true;
                    break;
                }
                Some(None) => Got::Eof,
                Some(Some(s)) => Got::Input(s),
            };
            let Got::Input(s) = got else { break };
            match unless_interrupted(&mut sigint, repl.input(&s)).await {
                Some(Step::Go) => (),
                Some(Step::Quit) => break,
                None => {
                    repl.failed = true;
                    repl.out.warn("cancelled");
                }
            }
        }
        if interrupted {
            ExitCode::from(130)
        } else if repl.failed {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    };
    repl.close().await;
    Ok(code)
}

/// Standard input as inputs: one per line, where a line ending in `\` goes on to the next.
fn pipe_lines() -> tokio::sync::mpsc::Receiver<String> {
    let (tx, rx) = tokio::sync::mpsc::channel(1);
    std::thread::spawn(move || {
        use std::io::BufRead;
        let mut buf = String::new();
        for l in std::io::stdin().lock().lines() {
            let Ok(l) = l else { break };
            let l = l.trim_end_matches('\r');
            if let Some(head) = l.strip_suffix('\\') {
                buf.push_str(head);
                buf.push('\n');
                continue;
            }
            buf.push_str(l);
            if tx.blocking_send(std::mem::take(&mut buf)).is_err() {
                return;
            }
        }
        if !buf.trim().is_empty() {
            let _ = tx.blocking_send(buf);
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::theme::DARK;

    fn text(lines: &[Line<'_>]) -> String {
        lines
            .iter()
            .map(|l| paint::line(l, Colors::None) + "\n")
            .collect()
    }

    #[test]
    fn an_answer_reads_as_positions_severities_goals_and_a_status() {
        let a: Answer = serde_json::from_str(
            r#"{"env":3,"failed":false,"end":"done","ms":41,
            "messages":[{"line":1,"col":0,"severity":"info","text":"4\n"},
                        {"line":2,"col":8,"severity":"warning","text":"declaration uses 'sorry'"}],
            "sorries":[{"line":2,"col":20,"goal":"x : ℕ\n⊢ x = 2\u001b[0m"}]}"#,
        )
        .unwrap();
        let s = text(&render(&a, Duration::from_millis(520), &DARK));
        assert_eq!(
            s,
            "1:0: info: 4\n2:8: warning: declaration uses 'sorry'\n2:20: sorry\n  x : ℕ\n  ⊢ x = 2[0m\nok · 0.52 s · Lean 41 ms\n"
        );
        let a: Answer =
            serde_json::from_str(r#"{"env":null,"failed":true,"end":"timeout","messages":[]}"#)
                .unwrap();
        assert!(text(&render(&a, Duration::ZERO, &DARK)).starts_with("ended: timeout"));
    }

    #[test]
    fn terms_in_messages_are_highlighted_and_prose_is_not() {
        let a: Answer = serde_json::from_str(
            r#"{"env":null,"failed":true,"messages":[{"line":1,"col":4,"severity":"error",
            "text":"type mismatch\n  h\nhas type\n  Nat : Type\nx y : ℕ\n⊢ x = y"}]}"#,
        )
        .unwrap();
        let lines = render(&a, Duration::ZERO, &DARK);
        let fg = |i: usize, w: &str| {
            lines[i]
                .spans
                .iter()
                .find(|s| s.content == w)
                .and_then(|s| s.style.fg)
        };
        assert_eq!(fg(0, "type mismatch"), None);
        assert_eq!(fg(3, "Nat"), Some(DARK.ty));
        assert_eq!(fg(5, "⊢"), Some(DARK.lean));
        assert!(is_term("x y : ℕ") && is_term("h✝ : a = b") && !is_term("has type"));
        assert!(text(&lines).ends_with("failed · 0.00 s\n"));
    }
}
