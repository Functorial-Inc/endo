//! Extract Wu et al., arXiv:2605.14972v2 Appendix A and optionally run Endo.
use anyhow::{ensure, Context, Result};
use clap::Parser;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::{ExitCode, Stdio},
    time::Duration,
};
use tokio::{io::AsyncWriteExt, process::Command, time::timeout};

const URL: &str = "https://arxiv.org/pdf/2605.14972v2";
const SHA: &str = "1b4ed5883d7e682a835b3374c2751eb1828294c336694aac87f9e3396c48a0e9";
const IDS: [&str; 17] = [
    "bubblesort",
    "connected_component",
    "shortest_path",
    "knapsack",
    "sudoku",
    "tictactoe",
    "connect4",
    "numberle",
    "condorcet",
    "gaussian_elimination",
    "simplex",
    "log_timestamp_filter",
    "sort_time_stamp",
    "shift_letter",
    "base_addition",
    "cellular_automata",
    "maze",
];

#[derive(Parser)]
#[command(about = "Extract Viverra Appendix A as JSONL")]
struct Args {
    /// Use a cached copy of the pinned PDF
    #[arg(long)]
    pdf: Option<PathBuf>,
    /// Execute a paid model evaluation per task
    #[arg(long, value_name = "ENDO")]
    run: Option<PathBuf>,
    #[arg(long, value_parser = IDS)]
    task: Option<String>,
}

fn appendix(text: &str) -> Result<Vec<Value>> {
    let (_, rest) = text
        .split_once("Benchmark Descriptions")
        .context("missing Appendix A")?;
    let (body, _) = rest
        .split_once("\nB\n\nLLM Prompts")
        .context("missing Appendix B")?;
    let mut tasks: Vec<Value> = Vec::new();
    let mut prompt = String::new();
    for (page, chunk) in body.split('\x0c').enumerate() {
        let chunk = chunk
            .trim_end()
            .strip_suffix(&format!("\n{}", page + 13))
            .unwrap_or(chunk);
        for line in chunk.lines() {
            if let Some((id, first)) = line.split_once(". ").filter(|(id, _)| IDS.contains(id)) {
                if let Some(previous) = tasks.last_mut() {
                    previous["spec"] = json!(prompt.trim());
                }
                ensure!(IDS.get(tasks.len()) == Some(&id), "unexpected task {id}");
                tasks.push(json!({"id":id,"lean":""}));
                prompt.clear();
                prompt.push_str(first);
            } else {
                prompt.push_str(line);
            }
            prompt.push('\n');
        }
    }
    ensure!(
        tasks.len() == IDS.len() && prompt.contains("Shortest Path: 8 steps"),
        "incomplete Appendix A"
    );
    tasks.last_mut().unwrap()["spec"] = json!(prompt.trim());
    Ok(tasks)
}

async fn extract(path: Option<PathBuf>) -> Result<Vec<Value>> {
    let pdf = match path {
        Some(path) => std::fs::read(path)?,
        None => reqwest::get(URL)
            .await?
            .error_for_status()?
            .bytes()
            .await?
            .to_vec(),
    };
    ensure!(
        format!("{:x}", Sha256::digest(&pdf)) == SHA,
        "unexpected PDF revision"
    );
    let mut file = tempfile::NamedTempFile::new()?;
    file.write_all(&pdf)?;
    let out = Command::new("pdftotext")
        .args(["-enc", "UTF-8"])
        .arg(file.path())
        .arg("-")
        .output()
        .await
        .context("running Poppler pdftotext")?;
    ensure!(
        out.status.success(),
        "pdftotext failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    appendix(std::str::from_utf8(&out.stdout)?)
}

async fn evaluate(endo: &Path, case: &Value) -> Result<Value> {
    let mut child = Command::new(endo)
        .args(["spec", "--batch"])
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(case)?)
        .await?;
    let out = child.wait_with_output().await?;
    ensure!(out.status.success(), "harness failed");
    let report: Value = serde_json::from_slice(&out.stdout)?;
    ensure!(report["compiled"].is_boolean(), "invalid harness report");
    Ok(report)
}

#[tokio::main]
async fn main() -> Result<ExitCode> {
    let args = Args::parse();
    let mut failed = false;
    for mut case in extract(args.pdf).await? {
        if args.task.as_ref().is_some_and(|id| case["id"] != *id) {
            continue;
        }
        if let Some(endo) = &args.run {
            match timeout(Duration::from_secs(900), evaluate(endo, &case)).await {
                Err(_) => case["error"] = json!("timeout"),
                Ok(Err(e)) => case["error"] = json!(e.to_string()),
                Ok(Ok(report)) => case
                    .as_object_mut()
                    .unwrap()
                    .extend(report.as_object().unwrap().clone()),
            }
            failed |= case["compiled"] != true;
        }
        println!("{case}");
        io::stdout().flush()?;
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
