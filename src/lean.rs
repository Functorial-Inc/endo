// @arch module core: Check one Lean file, here or on the cluster, and read its diagnostics
//! Both the agent and `endo lean` check a complete file. `backend.rs` says where.
//! `endo lean repl` keeps a session instead (`session.rs`, `repl.rs`), and `endo lean build`
//! builds a whole Lake project (`build.rs`). Both run in the same place as a check.
pub mod aeneas;
pub mod local;
pub mod project;
pub mod repl;

use crate::auth::{checked, clean, read_capped, retry_after, Gateway};
use crate::backend::{self, Lean};
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

pub const DEFAULT_ENV: &str = "v4.35.0-56a005855ea1";
const LIMIT: usize = 4 * 1024 * 1024;

// @arch node: The Lean environment: flag, LEAN_ENV or the default
/// The Lean environment: `--env`, else `LEAN_ENV`, else the default toolchain with Mathlib.
pub fn env_key(flag: Option<String>) -> String {
    flag.or_else(|| std::env::var("LEAN_ENV").ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_ENV.into())
}

// @arch node: The environment a REPL starts on, where Lean runs now
pub fn session_key(flag: Option<String>) -> String {
    let key = env_key(flag);
    // The default names the same toolchain and Mathlib in both places.
    if backend::current().lean == Lean::Local && key == DEFAULT_ENV {
        local::ENV.into()
    } else {
        key
    }
}

// @arch node: The label that ties evidence to the environment that produced it
/// A verdict from this machine does not count as one from the cluster, or the reverse.
pub fn environment(code: &str) -> String {
    if aeneas::Source::of(code).is_some() {
        return aeneas::ENV.into();
    }
    match backend::current().lean {
        Lean::Local => local::ENV.into(),
        Lean::Functorial => env_key(None),
    }
}

// @arch node: Compile one file. A failure or a `sorry` is an error
// @arch sequence lean-check: Checking one Lean file
pub async fn check(id: &Gateway, code: &str) -> Result<String> {
    ensure!(!code.trim().is_empty(), "empty Lean input");
    let output = match backend::current().lean {
        // Translated Rust is checked where it was translated.
        _ if aeneas::Source::of(code).is_some() => local::check(code).await?,
        Lean::Local => local::check(code).await?,
        Lean::Functorial => tokio::time::timeout(Duration::from_secs(130), evaluate(id, code))
            .await
            .context("Lean timed out")??,
    };
    Ok(if output.is_empty() {
        "Lean compiled successfully.".into()
    } else {
        output
    })
}

// @arch node: Post the file, waiting while every worker is busy
// @arch io gateway: POST /lean/v1/eval
async fn evaluate(id: &Gateway, code: &str) -> Result<String> {
    let env = env_key(None);
    let body = json!({"env":env, "code":code});
    let mut delay = 2;
    // @arch step lean-check 10: loop while every worker is busy (503)
    loop {
        // @arch step lean-check 20: lean -> gateway: POST /lean/v1/eval with env and code
        let r = id.post("/lean/v1/eval", &body, "application/json").await?;
        // A busy pool has no available worker yet. No code has run.
        if r.status() == 503 && delay <= 32 {
            let secs = retry_after(&r).unwrap_or(delay).min(30);
            // @arch step lean-check 30: lean -> lean: wait for Retry-After, or 2 to 32 s
            // @arch step lean-check 40: end
            tokio::time::sleep(Duration::from_secs(secs)).await;
            delay *= 2;
            continue;
        }
        // @arch step lean-check 50: gateway --> lean: messages with severity and position
        let reply = read_capped(checked(r).await?, LIMIT).await?;
        return diagnostics(&reply);
    }
}

#[derive(Deserialize)]
struct Report {
    failed: bool,
    end: Option<String>,
    #[serde(default)]
    messages: Vec<Message>,
}

#[derive(Deserialize)]
struct Message {
    line: Option<u64>,
    col: Option<u64>,
    severity: String,
    text: String,
}

// @arch node: Distinguish running out of memory from an error in the Lean source
#[derive(Debug)]
pub struct MemoryStop(pub String);

/// The last time this machine ran out, until a screen shows it.
static STOPPED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

impl MemoryStop {
    // @arch node: Explain a local memory stop, and leave it for the screen to offer Functorial
    pub fn local(reason: String) -> Self {
        *STOPPED.lock().unwrap() = Some(reason.clone());
        Self(format!(
            "{reason} There is no verdict on the code. Check smaller declarations separately, \
             or run `endo auth login` to check Lean on Functorial's servers."
        ))
    }

    // @arch node: Take the memory stop that no screen has shown yet
    pub fn take() -> Option<String> {
        STOPPED.lock().unwrap().take()
    }
}
impl std::fmt::Display for MemoryStop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lean ended early (memory)\n{}", self.0)
    }
}
impl std::error::Error for MemoryStop {}

fn diagnostics(body: &str) -> Result<String> {
    render(serde_json::from_str(body).context("invalid Lean response")?)
}

// @arch node: Render diagnostics and retain the worker's memory stop as a typed error
fn render(report: Report) -> Result<String> {
    let mut failed = report.failed;
    let mut lines = Vec::new();
    for m in report.messages {
        failed |= m.severity == "error"
            || (m.severity == "warning"
                && (m.text.contains("declaration uses `sorry`")
                    || m.text.contains("declaration uses 'sorry'")));
        let pos = m
            .line
            .zip(m.col)
            .map(|(l, c)| format!("{l}:{c}: "))
            .unwrap_or_default();
        lines.push(format!("{pos}{}: {}", m.severity, m.text.trim_end()));
    }
    let output = clean(&lines.join("\n"));
    if let Some(end) = report.end.filter(|s| s != "done") {
        if end == "memory" {
            return Err(MemoryStop(output).into());
        }
        bail!("Lean ended early ({})\n{output}", clean(&end));
    }
    ensure!(!failed, "Lean failed\n{output}");
    Ok(output)
}

// @arch node: Failures an edit added, ignoring moved lines
/// Failures in `after` that `before` lacks, ignoring positions since edits shift lines.
/// Both are `diagnostics` output. Repeated messages count separately.
pub fn new_failures(before: &str, after: &str) -> Vec<String> {
    let mut known: Vec<_> = failures(before).into_iter().map(|(_, m)| m).collect();
    failures(after)
        .into_iter()
        .filter(|(_, m)| match known.iter().position(|k| k == m) {
            Some(i) => {
                known.swap_remove(i);
                false
            }
            None => true,
        })
        .map(|(pos, m)| format!("{pos}{m}"))
        .collect()
}

/// The (line, column, message) of a diagnostic's first line, as `diagnostics` prints it.
/// Lean counts lines from one and columns, in Unicode scalars, from zero.
pub fn position(line: &str) -> Option<(usize, usize, &str)> {
    let (pos, message) = line.split_once(": ")?;
    let (line, col) = pos.split_once(':')?;
    let number = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse().ok())?
    };
    SEVERITIES
        .iter()
        .any(|s| message.starts_with(s))
        .then_some((number(line)?, number(col)?, message))
}

const SEVERITIES: [&str; 3] = ["error: ", "warning: ", "info: "];

/// Split `diagnostics` output into (position, message) and keep what fails a check.
pub fn failures(output: &str) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = vec![];
    for line in output.lines() {
        let (pos, rest) = match position(line) {
            Some((l, c, rest)) => (format!("{l}:{c}: "), rest),
            None => (String::new(), line),
        };
        if SEVERITIES.iter().any(|s| rest.starts_with(s)) {
            all.push((pos, rest.to_owned()));
        } else if let Some((_, m)) = all.last_mut() {
            m.push('\n');
            m.push_str(line);
        }
    }
    all.retain(|(_, m)| {
        m.starts_with("error: ")
            || (m.starts_with("warning: ")
                && (m.contains("declaration uses `sorry`")
                    || m.contains("declaration uses 'sorry'")))
    });
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_failures_ignore_shifted_positions_and_lints() {
        let before = "Lean failed\n136:27: error: mismatch\n  hresolve\n187:6: warning: lint";
        let shifted = "Lean failed\n2:1: warning: other\n138:27: error: mismatch\n  hresolve";
        assert!(new_failures(before, shifted).is_empty());
        let twice = format!("{shifted}\n140:2: error: mismatch\n  hresolve");
        assert_eq!(
            new_failures(before, &twice),
            ["140:2: error: mismatch\n  hresolve"]
        );
        let sorry = format!("{shifted}\n4:0: warning: declaration uses `sorry`");
        assert_eq!(new_failures(before, &sorry).len(), 1);
        assert!(failures("Lean failed\n").is_empty());
    }

    #[test]
    fn memory_stop_uses_the_worker_end_code() {
        let err=diagnostics(r#"{"failed":true,"end":"memory","messages":[{"severity":"error","text":"worker budget"}]}"#).unwrap_err();
        assert!(err.is::<MemoryStop>());
        assert!(err.to_string().contains("worker budget"));
        let ordinary=diagnostics(r#"{"failed":true,"end":"done","messages":[{"severity":"error","text":"Lean ended early (memory)"}]}"#).unwrap_err();
        assert!(!ordinary.is::<MemoryStop>());
    }

    #[test]
    fn require_success_and_keep_source_positions() {
        let ok = r#"{"failed":false,"messages":[{"line":3,"col":4,"severity":"info","text":"Nat : Type"}]}"#;
        assert_eq!(diagnostics(ok).unwrap(), "3:4: info: Nat : Type");
        for invalid in [
            "{}",
            r#"{"failed":true}"#,
            r#"{"failed":false,"end":"timeout"}"#,
            r#"{"failed":false,"messages":[{"severity":"warning","text":"declaration uses `sorry`"}]}"#,
        ] {
            assert!(diagnostics(invalid).is_err());
        }
    }
}
