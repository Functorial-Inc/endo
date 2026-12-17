// @arch module remote: A Lean session that survives being lost
//! A Lean session, on the cluster (`/lean/v1/sessions`) or in a process here (`lean/repl.rs`): a
//! warm REPL held for one user, where each command runs on an environment an earlier one left.
//! `endo lean repl` runs each input on the environment of the last one that succeeded.
//!
//! A session can be lost: idle too long, evicted for another, its worker gone, or ended by a
//! command that ran out of time or memory. The service then answers 410 (404 or 409 when it no
//! longer knows the session or the environment). The service keeps no journal in this cut, so endo
//! does: the inputs that succeeded, in order. On a loss it opens a new session and runs them again,
//! and the caller goes on from the same place.

use crate::auth::{clean, read_capped, retry_after, Gateway};
use crate::backend::{self, Lean};
use crate::lean::repl::Worker;
use anyhow::{bail, ensure, Context, Result};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// The largest command the service takes.
pub const MAX_CMD: usize = 1 << 20;
const LIMIT: usize = 4 * 1024 * 1024;
/// A command runs for as long as the caller's class allows, and the service ends it then. This only
/// stops endo from waiting forever on an answer that will not come.
pub const COMMAND_TIMEOUT: Duration = Duration::from_secs(20 * 60);
const OPEN_TIMEOUT: Duration = Duration::from_secs(120);

// @arch node: What Lean said about one input
/// One command's answer, as the service gives it.
#[derive(Debug, Default, Deserialize)]
pub struct Answer {
    pub env: Option<u64>,
    #[serde(default)]
    pub messages: Vec<Message>,
    #[serde(default)]
    pub sorries: Vec<Sorry>,
    #[serde(default)]
    pub failed: bool,
    pub end: Option<String>,
    pub ms: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct Message {
    pub line: Option<u64>,
    pub col: Option<u64>,
    #[serde(default)]
    pub severity: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct Sorry {
    pub line: Option<u64>,
    pub col: Option<u64>,
    #[serde(default)]
    pub goal: String,
}

impl Answer {
    pub fn ok(&self) -> bool {
        !self.failed && self.done()
    }

    fn done(&self) -> bool {
        self.end.as_deref().is_none_or(|e| e == "done")
    }
}

/// A status and a JSON body, read whole.
struct Reply {
    status: u16,
    body: Value,
}

impl Reply {
    fn code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or("")
    }

    // @arch node: Tell a lost session from any other failure
    /// Why the session, or the environment asked for, is not there any more, if that is the answer.
    fn gone(&self) -> Option<String> {
        match (self.status, self.code()) {
            (410, _) => Some(clean(
                self.body["error"]["reason"].as_str().unwrap_or("lost"),
            )),
            (404, "session_not_found") => Some("not found".into()),
            (409, "env_unknown") => Some("it did not know the environment".into()),
            _ => None,
        }
    }

    /// One sentence for an answer that is neither a result nor a lost session.
    fn refusal(&self, origin: &str) -> anyhow::Error {
        let reason = self.body["error"]["message"]
            .as_str()
            .or_else(|| self.body["error"].as_str())
            .map(|s| clean(s).trim().to_owned())
            .filter(|s| !s.is_empty());
        let s = match (self.status, reason) {
            (404, _) => format!("This Functorial id ({origin}) has no Lean sessions yet."),
            (401, _) => "The sign-in was not accepted. Run `endo auth login`.".into(),
            (402, _) => format!("Check your subscription or allowance at {origin}/billing/endo"),
            (413, _) => format!("An input may be at most {} KiB.", MAX_CMD / 1024),
            (503, Some(r)) => format!("Lean is busy: {r}"),
            (503, None) => "Lean is busy. Try again in a minute.".into(),
            (n, Some(r)) => format!("HTTP {n}: {r}"),
            (n, None) => format!("HTTP {n}"),
        };
        anyhow::anyhow!(s)
    }
}

/// How long endo keeps asking while Lean is busy (`503`): every slot is taken and the pool grows.
/// `ENDO_LEAN_BUSY_WAIT_S` changes it, 0 asks once.
fn patience() -> Duration {
    Duration::from_secs(
        std::env::var("ENDO_LEAN_BUSY_WAIT_S")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(90),
    )
}

/// The wait after a `503`: the server's `Retry-After` when it gives one, else 2, 4, 8, then 10 s.
fn busy_delay(attempt: u32, retry_after: Option<u64>) -> Duration {
    Duration::from_secs(
        retry_after
            .map(|s| s.min(30))
            .unwrap_or_else(|| (2u64 << attempt.min(3)).min(10)),
    )
}

// @arch node: Send a request, and ask again while Lean is busy
// @arch io gateway: Any session request, repeated on 503
/// A call, asked again while the answer is `503`. A `503` means the call reached no slot, so
/// asking again never runs a command twice.
async fn call(
    gw: &Gateway,
    method: Method,
    path: &str,
    body: Option<&Value>,
    limit: Duration,
) -> Result<Reply> {
    let until = Instant::now() + patience();
    let mut attempt = 0;
    loop {
        let r = gw.request(method.clone(), path, body, limit).await?;
        let status = r.status().as_u16();
        let wait = busy_delay(attempt, retry_after(&r));
        if status == 503 && Instant::now() + wait <= until {
            drop(r);
            tokio::time::sleep(wait).await;
            attempt += 1;
            continue;
        }
        let text = read_capped(r, LIMIT).await?;
        let body = if text.trim().is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap_or(Value::Null)
        };
        return Ok(Reply { status, body });
    }
}

/// A session id is opaque, but it goes into a path: only URL-safe characters are taken.
fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 512
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.~".contains(&b))
}

// @arch node: Who runs the inputs: the cluster, or a Lean process on this machine
enum Host {
    Cluster(Gateway),
    /// Empty when the process is gone: an input that is cancelled drops it.
    Here(Option<Box<Worker>>),
}

// @arch node: A session ID and the journal of inputs that can rebuild it
// @arch states lean-session: Lean session
pub struct Session {
    host: Host,
    key: String,
    id: Option<String>,
    /// The service's id for the session's base environment, the header's import.
    base: u64,
    /// The inputs that succeeded since the base, each with the environment it left. Each ran on
    /// the one before it, so the last is where the next input runs.
    journal: Vec<(String, u64)>,
    /// Why the session is known to be gone. The next command opens a new one first.
    lost: Option<String>,
    notes: Vec<String>,
}

impl Session {
    // @arch node: Remember the environment. Nothing is opened yet
    /// A session for the environment `key`, not opened yet.
    pub fn new(gw: &Gateway, key: &str) -> Result<Session> {
        // @arch state lean-session: [*] -> Unopened: new
        Ok(Session {
            host: match backend::current().lean {
                Lean::Local => Host::Here(None),
                Lean::Functorial => Host::Cluster(gw.patient(COMMAND_TIMEOUT)?),
            },
            key: key.to_owned(),
            id: None,
            base: 0,
            journal: Vec::new(),
            lost: None,
            notes: Vec::new(),
        })
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    /// How many inputs the current environment rests on.
    pub fn depth(&self) -> usize {
        self.journal.len()
    }

    /// What happened that the person should know, such as a restore.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// Back to the base environment. Environments are never changed by a command, so the session
    /// stays, and only the journal is forgotten.
    pub fn reset(&mut self) {
        self.journal.clear();
    }

    /// Who refused a request. Only the cluster does.
    fn origin(&self) -> &str {
        match &self.host {
            Host::Cluster(gw) => gw.origin(),
            Host::Here(_) => "this computer",
        }
    }

    fn tip(&self) -> u64 {
        self.journal.last().map_or(self.base, |(_, e)| *e)
    }

    // @arch node: Make sure there is a live session
    /// Open the session now, so a key the service does not know is said at once.
    pub async fn open(&mut self) -> Result<()> {
        if self.id.is_none() || self.lost.is_some() {
            self.reopen().await?;
        }
        Ok(())
    }

    // @arch node: Ask for a session on an environment
    // @arch io gateway: POST /lean/v1/sessions
    async fn create(&mut self) -> Result<()> {
        let gw = match &mut self.host {
            Host::Cluster(gw) => gw,
            Host::Here(slot) => {
                *slot = Some(Box::new(Worker::start(&self.key).await?));
                self.id = Some("local".into());
                self.base = 0;
                return Ok(());
            }
        };
        // @arch step lean-repl 40: session -> gateway: POST /lean/v1/sessions
        let r = call(
            gw,
            Method::POST,
            "/lean/v1/sessions",
            Some(&json!({ "env": self.key })),
            OPEN_TIMEOUT,
        )
        .await?;
        if r.status != 200 {
            return Err(r.refusal(gw.origin()));
        }
        match (
            r.body["session"].as_str().filter(|s| valid_id(s)),
            r.body["env"].as_u64(),
        ) {
            // @arch step lean-repl 50: gateway --> session: a session ID and the base environment
            // @arch state lean-session: Unopened -> Open: create
            (Some(id), Some(env)) => {
                self.id = Some(id.to_owned());
                self.base = env;
                Ok(())
            }
            _ => bail!("the Lean service answered the new session with something endo does not read as one"),
        }
    }

    // @arch node: Open a new session and run the journal again
    /// Open a session, and when one was there before, run the journal again in the new one.
    async fn reopen(&mut self) -> Result<()> {
        // @arch step lean-repl 30: opt there is no session, or it was lost
        let old = self.id.take();
        if let Some(old) = &old {
            // A session that only forgot an environment may still hold a slot: give it back.
            self.delete(old).await;
        }
        self.create().await?;
        let n = self.journal.len();
        // @arch step lean-repl 60: loop each input in the journal
        for i in 0..n {
            let on = if i == 0 {
                self.base
            } else {
                self.journal[i - 1].1
            };
            let cmd = self.journal[i].0.clone();
            // @arch step lean-repl 70: session -> gateway: run it again
            let r = self.command(&cmd, on).await?;
            let answer = match r.status {
                200 => serde_json::from_value::<Answer>(r.body).ok(),
                _ if r.gone().is_some() => bail!(
                    "The Lean session was lost, and the new one was lost too while endo ran the earlier inputs again. Try again, or :reset."
                ),
                _ => return Err(r.refusal(self.origin())),
            };
            match answer.filter(Answer::ok).and_then(|a| a.env) {
                Some(e) => self.journal[i].1 = e,
                None => bail!(
                    "The Lean session was lost, and input {} of {n} failed when endo ran it again in a new one. :reset starts over.",
                    i + 1
                ),
            }
        }
        // @arch step lean-repl 80: end
        // @arch step lean-repl 90: end
        // @arch state lean-session: Lost -> Open: reopen, and replay the journal
        if old.is_some() {
            let why = self.lost.take().unwrap_or_else(|| "lost".into());
            self.notes.push(format!(
                "The Lean session was lost ({why}). endo opened a new one and ran {n} earlier input{} again.",
                if n == 1 { "" } else { "s" }
            ));
        }
        self.lost = None;
        Ok(())
    }

    // @arch node: Run Lean on an environment
    // @arch io gateway: POST /lean/v1/sessions/{id}/commands
    async fn command(&mut self, cmd: &str, env: u64) -> Result<Reply> {
        let id = self.id.as_deref().context("no Lean session")?;
        let gw = match &mut self.host {
            Host::Cluster(gw) => gw,
            Host::Here(slot) => {
                // Ctrl-C drops this future, and the worker in it: its answer would come too late.
                let Some(mut worker) = slot.take() else {
                    return Ok(Reply {
                        status: 410,
                        body: json!({"error":{"reason":"the last input was stopped"}}),
                    });
                };
                let (body, alive) = worker.run(cmd, env, COMMAND_TIMEOUT).await?;
                if alive {
                    *slot = Some(worker);
                }
                return Ok(Reply { status: 200, body });
            }
        };
        call(
            gw,
            Method::POST,
            &format!("/lean/v1/sessions/{id}/commands"),
            Some(&json!({ "cmd": cmd, "env": env })),
            COMMAND_TIMEOUT,
        )
        .await
    }

    // @arch node: Run one input, restoring a lost session once
    // @arch sequence lean-repl: Lean REPL input and session recovery
    /// Run `cmd` on the environment the last good input left. When it succeeds, the next input
    /// runs on the environment it left. A failed input changes nothing.
    pub async fn run(&mut self, cmd: &str) -> Result<Answer> {
        ensure!(
            cmd.len() <= MAX_CMD,
            "{} KiB of Lean is more than one input may carry ({} KiB)",
            cmd.len() / 1024,
            MAX_CMD / 1024
        );
        let mut retried = false;
        loop {
            self.open().await?;
            // @arch step lean-repl 100: session -> gateway: POST the command with the last good environment
            let r = self.command(cmd, self.tip()).await?;
            if let Some(why) = r.gone() {
                ensure!(!retried, "The Lean session was lost again ({why}).");
                retried = true;
                // @arch step lean-repl 115: note session: 410, 404 or 409 means lost. Reopen and try once more
                // @arch state lean-session: Open -> Lost: 410, or an unknown session or environment
                self.lost = Some(why);
                continue;
            }
            if r.status != 200 {
                return Err(r.refusal(self.origin()));
            }
            let answer: Answer =
                serde_json::from_value(r.body).context("invalid Lean session answer")?;
            if !answer.done() {
                // The command took the slot with it: the next input restores the session.
                let end = clean(answer.end.as_deref().unwrap_or_default());
                // @arch state lean-session: Open -> Lost: the input ran out of time or memory
                self.lost = Some(format!("the last input ended: {end}"));
            } else if answer.ok() {
                let env = answer
                    .env
                    .context("the Lean service did not say which environment the input left")?;
                self.journal.push((cmd.to_owned(), env));
            }
            // @arch step lean-repl 110: gateway --> session: messages and the new environment
            // @arch step lean-repl 120: session --> repl: Answer
            return Ok(answer);
        }
    }

    // @arch node: Give the slot back. Failure is fine
    // @arch io gateway: DELETE /lean/v1/sessions/{id}
    async fn delete(&mut self, id: &str) {
        let gw = match &mut self.host {
            Host::Cluster(gw) => gw,
            Host::Here(slot) => {
                *slot = None;
                return;
            }
        };
        // @arch step lean-repl 140: session -> gateway: DELETE the session
        let _ = gw
            .request(
                Method::DELETE,
                &format!("/lean/v1/sessions/{id}"),
                None,
                Duration::from_secs(10),
            )
            .await;
    }

    // @arch node: End the session at the service
    /// End the session at the service. A failure is ignored: an idle session ends by itself.
    pub async fn close(&mut self) {
        if let Some(id) = self.id.take() {
            // @arch state lean-session: Open -> Closed: close
            self.delete(&id).await;
        }
        self.journal.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(status: u16, body: &str) -> Reply {
        Reply {
            status,
            body: serde_json::from_str(body).unwrap_or(Value::Null),
        }
    }

    #[test]
    fn what_counts_as_a_lost_session() {
        let gone = |s, b| reply(s, b).gone();
        assert_eq!(
            gone(
                410,
                r#"{"error":{"code":"session_lost","reason":"evicted"}}"#
            )
            .as_deref(),
            Some("evicted")
        );
        assert!(gone(404, r#"{"error":{"code":"session_not_found"}}"#).is_some());
        assert!(gone(409, r#"{"error":{"code":"env_unknown"}}"#).is_some());
        // A 404 without the code is a gateway with no Lean sessions.
        assert!(gone(404, r#"{"error":"no such route"}"#).is_none());
        assert!(gone(503, r#"{"error":{"code":"lean_busy"}}"#).is_none());
        let no = reply(404, "").refusal("https://id.example").to_string();
        assert!(no.contains("no Lean sessions"), "{no}");
    }

    #[test]
    fn busy_waits_grow_and_follow_retry_after() {
        let d = |a, r| busy_delay(a, r).as_secs();
        assert_eq!(
            (d(0, None), d(1, None), d(2, None), d(3, None), d(9, None)),
            (2, 4, 8, 10, 10)
        );
        assert_eq!((d(0, Some(0)), d(5, Some(7)), d(0, Some(600))), (0, 7, 30));
    }

    #[test]
    fn ids_go_into_paths_only_when_safe() {
        assert!(valid_id("pod-a_Zx9~"));
        for bad in ["", "..", "a/b", "a?b", "a b", "a%2f"] {
            assert!(!valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn an_answer_passes_only_when_done_and_not_failed() {
        let a = |s: &str| serde_json::from_str::<Answer>(s).unwrap().ok();
        assert!(a(r#"{"env":1,"failed":false,"end":"done"}"#));
        assert!(!a(r#"{"env":null,"failed":false,"end":"timeout"}"#));
        assert!(!a(r#"{"env":2,"failed":true,"end":"done"}"#));
    }
}
