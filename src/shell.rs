// @arch module local: Run a command in the project, and stop all of it on cancel
//! The same shell runs explicit !commands and agent tool calls in the project.
use crate::{auth::clean, tools::clip};
use anyhow::{bail, ensure, Context, Result};
use std::{path::Path, process::Stdio};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::{Child, Command},
};

// @arch node: A process group that dies when dropped
// Esc and Ctrl+C stop the entire pipeline, even while the shell waits on a child.
pub struct Pipeline(pub Child);

impl Drop for Pipeline {
    fn drop(&mut self) {
        if let Some(pid) = self.0.id() {
            // SAFETY: process_group(0) starts a separate group. Until wait reaps
            // the child (and clears its id), this PID cannot be reused.
            unsafe { libc::killpg(pid as libc::pid_t, libc::SIGKILL) };
        }
    }
}

async fn read(mut pipe: impl AsyncRead + Unpin) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    (&mut pipe).take(64 * 1024).read_to_end(&mut bytes).await?;
    // Drain the rest so long-running commands can still finish normally.
    tokio::io::copy(&mut pipe, &mut tokio::io::sink()).await?;
    Ok(bytes)
}

// @arch node: Run a command with captured, clipped output
// @arch external project-shell: Project shell · $SHELL -c in its own process group, with the user's permissions
// @arch io project-shell: Runs the command and reads stdout and stderr
pub async fn run(root: &Path, command: &str) -> Result<String> {
    ensure!(!command.trim().is_empty(), "empty shell command");
    let shell = std::env::var_os("SHELL")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/bin/sh".into());
    let mut child = Pipeline(
        Command::new(shell)
            .args(["-c", command])
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .context("start shell")?,
    );
    let stdout = child.0.stdout.take().unwrap();
    let stderr = child.0.stderr.take().unwrap();
    // Keep the process group leader until both pipes close, even when a
    // background command inherits them after the shell exits.
    let (out, err) = tokio::try_join!(read(stdout), read(stderr))?;
    let status = child.0.wait().await?;
    let text = [out, err]
        .into_iter()
        .map(|b| clean(&String::from_utf8_lossy(&b)).trim_end().to_string())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let text = clip(text);
    if !status.success() {
        bail!("{status}\n{text}");
    }
    Ok(if text.is_empty() {
        "(no output)".into()
    } else {
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn output_errors_directory_and_limit() {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path();
        assert_eq!(
            run(cwd, "printf '∀ n' > test; cat test").await.unwrap(),
            "∀ n"
        );
        assert!(cwd.join("test").is_file());
        let msg = run(cwd, "echo oops >&2; exit 17")
            .await
            .unwrap_err()
            .to_string();
        assert!(msg.contains("oops") && msg.contains("17"));
        let big = run(cwd, "yes y | head -n 100000").await.unwrap();
        assert!(big.ends_with("[output truncated]"));
    }

    #[tokio::test]
    async fn cancellation_stops_child_processes() {
        let mut child = Pipeline(
            Command::new("/bin/sh")
                .args(["-c", "sleep 8 & echo ready; wait"])
                .stdout(Stdio::piped())
                .process_group(0)
                .spawn()
                .unwrap(),
        );
        let mut pipe = child.0.stdout.take().unwrap();
        let mut ready = [0; 6];
        pipe.read_exact(&mut ready).await.unwrap();
        assert_eq!(&ready, b"ready\n");
        drop(child);
        let rest = tokio::time::timeout(std::time::Duration::from_secs(2), read(pipe))
            .await
            .expect("child kept running")
            .unwrap();
        assert!(rest.is_empty());
    }
}
