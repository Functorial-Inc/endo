// @arch module local: A Lean process on this machine that keeps its environments between inputs
//! The local side of `session.rs`: one `lean --run repl.lean`, which imports once and then answers
//! requests over its pipes. An input that is cancelled or runs out of memory takes the process with
//! it, and the session starts another.
use super::local::{self, Imports};
use crate::{auth::clean, memory, shell::Pipeline};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines},
    process::{ChildStdin, ChildStdout},
};

const PROGRAM: &str = include_str!("repl.lean");
/// Importing Mathlib from a cold disk can take a minute.
const START: Duration = Duration::from_secs(300);

// @arch node: The process, its pipes and the memory it may use
pub struct Worker {
    child: Pipeline,
    group: u32,
    stdin: ChildStdin,
    stdout: Lines<BufReader<ChildStdout>>,
    /// The end of its standard error, which explains a crash.
    stderr: Arc<Mutex<String>>,
    /// Starts each answer. Anything else on stdout was printed by the code.
    mark: String,
    budget: u64,
    _scratch: tempfile::TempDir,
}

/// How a request ended: an answer, or a process that is gone.
enum Ended {
    Answer(Value),
    Gone { end: &'static str, why: String },
}

impl Worker {
    // @arch node: Start Lean on an environment and wait until its imports are loaded
    // @arch io lean-tools: Starts Lean with the REPL program and keeps it running
    pub async fn start(key: &str) -> Result<Self> {
        let Imports {
            mut command,
            modules,
        } = local::imports(key).await?;
        let budget = local::budget()?;
        let scratch = tempfile::tempdir()?;
        let program = scratch.path().join("Repl.lean");
        std::fs::write(&program, PROGRAM)?;
        let mut mark = [0u8; 8];
        getrandom::fill(&mut mark).map_err(|e| anyhow::anyhow!("no randomness: {e}"))?;
        let mark = format!("endo-{:016x} ", u64::from_le_bytes(mark));
        command
            .args(["lean", "--run"])
            .arg(&program)
            .arg(&mark)
            .args(&modules);
        let mut child = Pipeline(
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .process_group(0)
                .spawn()
                .context("start Lean")?,
        );
        let stderr = Arc::new(Mutex::new(String::new()));
        let mut pipe = child.0.stderr.take().unwrap();
        let tail = stderr.clone();
        tokio::spawn(async move {
            let mut buf = [0; 4096];
            while let Ok(n @ 1..) = pipe.read(&mut buf).await {
                let mut tail = tail.lock().unwrap();
                tail.push_str(&String::from_utf8_lossy(&buf[..n]));
                let cut = tail.ceil_char_boundary(tail.len().saturating_sub(4096));
                tail.drain(..cut);
            }
        });
        let mut worker = Self {
            group: child.0.id().context("Lean already ended")?,
            stdin: child.0.stdin.take().unwrap(),
            stdout: BufReader::new(child.0.stdout.take().unwrap()).lines(),
            child,
            stderr,
            mark,
            budget,
            _scratch: scratch,
        };
        match worker.answer(START).await? {
            Ended::Answer(_) => Ok(worker),
            Ended::Gone { why, .. } => bail!("Lean did not start on {}\n{why}", clean(key)),
        }
    }

    // @arch node: Run one input on an environment. `false` means that the process is gone
    /// The answer has the shape of the cluster's.
    pub async fn run(&mut self, cmd: &str, env: u64, limit: Duration) -> Result<(Value, bool)> {
        let request = format!("{}\n", json!({"cmd":cmd, "env":env}));
        // If the process has ended, reading its answer says why.
        let _ = self.stdin.write_all(request.as_bytes()).await;
        let _ = self.stdin.flush().await;
        Ok(match self.answer(limit).await? {
            Ended::Answer(v) => (v, true),
            Ended::Gone { end, why } => (
                json!({"failed":true, "end":end, "messages":[{"severity":"error", "text":why}]}),
                false,
            ),
        })
    }

    async fn answer(&mut self, limit: Duration) -> Result<Ended> {
        let (group, budget) = (self.group, self.budget);
        let read = async {
            while let Some(line) = self.stdout.next_line().await? {
                if let Some(answer) = line.strip_prefix(&self.mark) {
                    return Ok(Some(serde_json::from_str(answer)?));
                }
            }
            anyhow::Ok(None)
        };
        let watch = async {
            loop {
                tokio::time::sleep(Duration::from_millis(250)).await;
                if memory::held(group).is_some_and(|held| held > budget) {
                    break;
                }
            }
        };
        let answer = tokio::select! {
            answer = tokio::time::timeout(limit, read) => match answer {
                Ok(answer) => answer?,
                Err(_) => return Ok(Ended::Gone {
                    end: "timeout",
                    why: format!("Lean did not answer in {} minutes, so Endo stopped it.", limit.as_secs() / 60),
                }),
            },
            () = watch => return Ok(Ended::Gone {
                end: "memory",
                why: format!("Lean used more than the {budget} MiB of memory that this computer can spare, so Endo stopped it."),
            }),
        };
        if let Some(answer) = answer {
            return Ok(Ended::Answer(answer));
        }
        let status = self.child.0.wait().await?;
        // The task that reads standard error may be one step behind.
        tokio::time::sleep(Duration::from_millis(50)).await;
        let said = clean(self.stderr.lock().unwrap().trim());
        Ok(if local::ran_out(&said, status) {
            Ended::Gone {
                end: "memory",
                why: "Lean needed more memory than this computer could give it.".into(),
            }
        } else {
            Ended::Gone {
                end: "crash",
                why: format!("Lean stopped ({status})\n{said}").trim().to_owned(),
            }
        })
    }
}
