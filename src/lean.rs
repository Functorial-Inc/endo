//! Both the agent and `endo lean` send a complete file to Functorial.
//! `endo lean repl` keeps a session instead (`session.rs`, `repl.rs`), and `endo lean build`
//! builds a whole Lake project on the cluster (`build.rs`).
use crate::auth::{checked, clean, read_capped, retry_after, Gateway};
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

pub const DEFAULT_ENV: &str = "v4.35.0-56a005855ea1";
const LIMIT: usize = 4 * 1024 * 1024;

/// The Lean environment: `--env`, else `LEAN_ENV`, else the default toolchain with Mathlib.
pub fn env_key(flag: Option<String>) -> String {
    flag.or_else(|| std::env::var("LEAN_ENV").ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_ENV.into())
}

pub async fn check(id: &Gateway, code: &str) -> Result<String> {
    ensure!(!code.trim().is_empty(), "empty Lean input");
    let output = tokio::time::timeout(Duration::from_secs(130), evaluate(id, code))
        .await
        .context("Lean timed out")??;
    Ok(if output.is_empty() {
        "Lean compiled successfully.".into()
    } else {
        output
    })
}

async fn evaluate(id: &Gateway, code: &str) -> Result<String> {
    let env = env_key(None);
    let body = json!({"env":env, "code":code});
    let mut delay = 2;
    loop {
        let r = id.post("/lean/v1/eval", &body, "application/json").await?;
        // A busy pool has no available worker yet. No code has run.
        if r.status() == 503 && delay <= 32 {
            let secs = retry_after(&r).unwrap_or(delay).min(30);
            tokio::time::sleep(Duration::from_secs(secs)).await;
            delay *= 2;
            continue;
        }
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

fn diagnostics(body: &str) -> Result<String> {
    let report: Report = serde_json::from_str(body).context("invalid Lean response")?;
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
        bail!("Lean ended early ({})\n{output}", clean(&end));
    }
    ensure!(!failed, "Lean failed\n{output}");
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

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
