// @arch module local: Check Lean on this machine, with a toolchain and Mathlib that Nix helps fetch
//! elan and Git come from Nix. elan installs the official Lean release that the cluster runs, and
//! Mathlib arrives compiled, from its own cache. Everything stays in ~/.endo.
use super::{MemoryStop, Message, Report};
use crate::{auth::clean, memory, toolchain};
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
};

/// The toolchain and Mathlib commit of `DEFAULT_ENV`, which evidence from here is labelled with.
pub const ENV: &str = "local-v4.35.0-56a005855ea1";
const TOOLCHAIN: &str = "leanprover/lean4:v4.35.0";
const MATHLIB: &str = "56a005855ea17e0b0958f73ec801ae140b0a1679";
const PACKAGES: [&str; 3] = ["elan", "git", "curl"];
const TIMEOUT: Duration = Duration::from_secs(130);
/// Measured: 7.2 GB of Mathlib, 2.8 GB of Lean, and the archives while they unpack.
const DISK: u64 = 11 << 30;
/// Below this a check cannot finish: refuse it before it starts. MiB, like every size here.
const LEAST: u64 = 512;
/// Left for everything else on the machine.
const RESERVE: u64 = 512;

fn elan_home() -> Result<PathBuf> {
    Ok(toolchain::home()?.join("elan"))
}

fn project() -> Result<PathBuf> {
    Ok(toolchain::home()?
        .join("lean")
        .join(ENV.trim_start_matches("local-")))
}

// @arch node: Has the download already happened
pub fn ready() -> bool {
    project().is_ok_and(|d| d.join(".ready").is_file())
}

// @arch node: Take a lock that other Endo processes respect
// @arch io dot-endo: Creates elan.lock and mathlib.lock
/// One process downloads, and the others wait for it.
pub(super) async fn lock(name: &str) -> Result<fs::File> {
    let dir = toolchain::home()?;
    fs::create_dir_all(&dir)?;
    let lock = fs::File::create(dir.join(name))?;
    Ok(tokio::task::spawn_blocking(move || lock.lock().map(|()| lock)).await??)
}

// @arch node: Install the pinned Lean release with elan, without Mathlib
// @arch io mathlib: elan downloads the official release
// @arch io dot-endo: Keeps Lean toolchains in elan/
async fn install() -> Result<()> {
    let home = elan_home()?;
    let name = TOOLCHAIN.replace('/', "--").replace(':', "---");
    let installed = || {
        home.join("toolchains")
            .join(&name)
            .join("bin/lean")
            .is_file()
    };
    if installed() {
        return Ok(());
    }
    toolchain::require("elan").await?;
    let _quiet = Quiet;
    toolchain::say("Lean setup · fetching elan with Nix");
    let _lock = lock("elan.lock").await?;
    if installed() {
        return Ok(());
    }
    toolchain::keep(&PACKAGES).await?;
    toolchain::say(&format!("Lean setup · downloading {TOOLCHAIN}"));
    let mut cmd = toolchain::command(&PACKAGES).await?;
    cmd.env("ELAN_HOME", &home)
        .args(["elan", "toolchain", "install", TOOLCHAIN]);
    let (out, err, status) =
        toolchain::finish(cmd, "", Duration::from_secs(3600), u64::MAX).await?;
    ensure!(
        status.success(),
        "Could not install Lean on this machine\n{}\n{}",
        clean(out.trim()),
        clean(err.trim())
    );
    Ok(())
}

// @arch node: A command on the pinned toolchain, which is installed on first use
pub async fn tool(name: &str) -> Result<Command> {
    install().await?;
    let mut cmd = toolchain::command(&PACKAGES).await?;
    cmd.env("ELAN_HOME", elan_home()?)
        .args(["elan", "run", TOOLCHAIN, name]);
    Ok(cmd)
}

// @arch node: Lean on an environment, and the modules to import there
pub struct Imports {
    /// Expects a program of the toolchain and its arguments.
    pub command: Command,
    pub modules: Vec<String>,
}

// @arch node: Find the environment for a REPL: Mathlib, or a project built here
pub async fn imports(key: &str) -> Result<Imports> {
    if key == ENV || key == super::DEFAULT_ENV {
        let dir = prepare().await?;
        let mut command = tool("lake").await?;
        command.arg("-d").arg(dir).arg("env");
        return Ok(Imports {
            command,
            modules: vec!["Mathlib".into()],
        });
    }
    let (src, modules) = super::project::environment(key)?;
    let mut command = lake(&src).await?;
    command.args(["lake", "env"]);
    Ok(Imports { command, modules })
}

// @arch node: A command in a project, with elan, Git and the toolchain that the project names
pub async fn lake(dir: &Path) -> Result<Command> {
    toolchain::require("elan").await?;
    toolchain::keep(&PACKAGES).await?;
    let mut cmd = toolchain::command(&PACKAGES).await?;
    cmd.current_dir(dir).env("ELAN_HOME", elan_home()?);
    let named = dir.join("lean-toolchain").is_file();
    if !named {
        cmd.env("ELAN_TOOLCHAIN", TOOLCHAIN);
    }
    Ok(cmd)
}

async fn show(mut pipe: impl AsyncRead + Unpin) -> std::io::Result<String> {
    let mut tail = String::new();
    let mut buf = [0; 4096];
    let mut last = None;
    loop {
        let n = pipe.read(&mut buf).await?;
        if n == 0 {
            return Ok(tail);
        }
        tail.push_str(&String::from_utf8_lossy(&buf[..n]));
        // Progress lines end in a carriage return. Keep enough to explain a failure.
        let cut = tail.ceil_char_boundary(tail.len().saturating_sub(4096));
        tail.drain(..cut);
        if last.is_some_and(|t: Instant| t.elapsed() < Duration::from_secs(1)) {
            continue;
        }
        last = Some(Instant::now());
        if let Some(line) = tail
            .split(['\n', '\r'])
            .map(str::trim)
            .rfind(|s| !s.is_empty())
        {
            let line: String = line.chars().take(90).collect();
            toolchain::say(&format!("Lean setup · {line}"));
        }
    }
}

pub(super) struct Quiet;
impl Drop for Quiet {
    fn drop(&mut self) {
        toolchain::say("");
    }
}

// @arch node: Fetch Lean and Mathlib once, whichever Endo process asks first
// @arch external mathlib: Lean and Mathlib releases · releases.lean-lang.org, GitHub and Mathlib's build cache
// @arch io mathlib: elan, Lake and Mathlib's cache tool download the pinned versions
// @arch io dot-endo: Creates lean/ with a Lake project that requires Mathlib
// @arch sequence lean-local: Checking Lean on this machine
pub async fn prepare() -> Result<PathBuf> {
    let dir = project()?;
    if ready() {
        return Ok(dir);
    }
    fs::create_dir_all(&dir)?;
    let _quiet = Quiet;
    toolchain::say("Lean setup · waiting for another setup to finish");
    // @arch step lean-local 10: lean::local -> dot-endo: lock, so that one process downloads
    let _lock = lock("mathlib.lock").await?;
    if ready() {
        return Ok(dir);
    }
    room(&dir)?;
    fs::write(dir.join("lean-toolchain"), format!("{TOOLCHAIN}\n"))?;
    fs::write(
        dir.join("lakefile.toml"),
        format!(
            "name = \"endo_env\"\ndefaultTargets = []\n\n[[require]]\nname = \"mathlib\"\n\
             git = \"https://github.com/leanprover-community/mathlib4\"\nrev = \"{MATHLIB}\"\n"
        ),
    )?;
    install().await?;
    let archives = dir.join("archives");
    // @arch step lean-local 20: opt the first check on this machine
    // @arch step lean-local 30: lean::local -> toolchain: elan, Git and curl from pinned nixpkgs
    // @arch step lean-local 40: lean::local -> mathlib: Lean, Mathlib's sources and its compiled files
    // @arch step lean-local 50: end
    let mut cmd = toolchain::command(&PACKAGES).await?;
    let mut child = crate::shell::Pipeline(
        cmd.current_dir(&dir)
            .env("ELAN_HOME", elan_home()?)
            .env("MATHLIB_CACHE_DIR", &archives)
            .env("MATHLIB_NO_CACHE_ON_UPDATE", "1")
            .args(["sh", "-c", SETUP])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()?,
    );
    let (out, err) = tokio::try_join!(
        show(child.0.stdout.take().unwrap()),
        show(child.0.stderr.take().unwrap())
    )?;
    ensure!(
        child.0.wait().await?.success(),
        "Could not set up Lean on this machine. Trying again resumes the download.\n{}\n{}",
        clean(out.trim()),
        clean(err.trim())
    );
    let _ = fs::remove_dir_all(archives);
    fs::write(dir.join(".ready"), "")?;
    Ok(dir)
}

// @arch node: Refuse a copy of Mathlib that the disk cannot hold
pub fn room(dir: &Path) -> Result<()> {
    let free = free_disk(dir).unwrap_or(u64::MAX);
    ensure!(
        free >= DISK,
        "Local Lean and Mathlib need about 11 GB of disk space. {} has {} GB free.",
        dir.display(),
        free >> 30
    );
    Ok(())
}

// Never compile Mathlib here: the check at the end fails if a compiled file is missing.
const SETUP: &str = "set -e
lake update
lake exe cache get
echo 'import Mathlib' > Check.lean
lake env lean Check.lean
rm Check.lean";

#[allow(clippy::useless_conversion)] // The fields are u32 on macOS and u64 on Linux, or the reverse.
fn free_disk(dir: &Path) -> Option<u64> {
    let path = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()).ok()?;
    // SAFETY: the path ends in NUL, and all zeros is a valid statvfs.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(path.as_ptr(), &mut s) == 0)
            .then(|| u64::from(s.f_bavail).saturating_mul(u64::from(s.f_frsize)))
    }
}

// @arch node: How much private memory a check may take, or why it would run out
/// In MiB. `ENDO_LEAN_MEMORY` replaces the estimate.
pub fn budget() -> Result<u64> {
    if let Some(v) = std::env::var_os("ENDO_LEAN_MEMORY") {
        return v
            .to_str()
            .and_then(|s| s.trim().parse().ok())
            .filter(|n| *n > 0)
            .context("ENDO_LEAN_MEMORY is a number of MiB");
    }
    allowance(memory::available())
}

fn allowance(free: Option<u64>) -> Result<u64> {
    let Some(free) = free else {
        return Ok(u64::MAX);
    };
    if free < LEAST + RESERVE {
        return Err(MemoryStop::local(format!(
            "This computer has {free} MiB of memory free. Lean needs at least {} MiB, so Endo did not start it.",
            LEAST + RESERVE
        ))
        .into());
    }
    Ok(free - RESERVE)
}

/// Lean gives up by itself in some cases, and the system ends it in others.
pub fn ran_out(text: &str, status: std::process::ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt;
    text.contains("excessive memory consumption detected")
        || text.contains("INTERNAL PANIC: out of memory")
        || text.contains("std::bad_alloc")
        || status.signal() == Some(libc::SIGKILL)
        || status.code() == Some(128 + libc::SIGKILL)
}

// @arch node: Run a compiler within the memory budget, and say plainly when it runs out
// @arch io lean-tools: Starts Lean and reads its output
pub async fn finish(
    cmd: Command,
    input: &str,
    limit: Duration,
) -> Result<(String, String, std::process::ExitStatus)> {
    let budget = budget()?;
    match toolchain::finish(cmd, input, limit, budget).await {
        Ok((out, err, status)) if ran_out(&out, status) || ran_out(&err, status) => {
            Err(MemoryStop::local("Lean needed more memory than this computer could give it.".into()).into())
        }
        Err(e) if e.is::<toolchain::OverBudget>() => Err(MemoryStop::local(format!(
            "Lean used more than the {budget} MiB of memory that this computer can spare, so Endo stopped it."
        ))
        .into()),
        other => other,
    }
}

#[derive(Deserialize)]
struct Line {
    severity: String,
    data: String,
    pos: Option<Position>,
}
#[derive(Deserialize)]
struct Position {
    line: u64,
    column: u64,
}

/// Lean's own JSON, as the cluster's report. Line 1 is the import that `check` adds.
fn report(out: &str, err: &str, success: bool) -> Result<Report> {
    let mut messages = Vec::new();
    for line in out.lines().filter(|l| !l.trim().is_empty()) {
        // A program run by #eval can print anything.
        let Ok(m) = serde_json::from_str::<Line>(line) else {
            messages.push(Message {
                line: None,
                col: None,
                severity: "info".into(),
                text: line.to_owned(),
            });
            continue;
        };
        let pos = m.pos.filter(|p| p.line > 1);
        messages.push(Message {
            line: pos.as_ref().map(|p| p.line - 1),
            col: pos.as_ref().map(|p| p.column),
            severity: match m.severity.as_str() {
                "information" => "info".into(),
                _ => m.severity,
            },
            text: m.data,
        });
    }
    if !success && !messages.iter().any(|m| m.severity == "error") {
        bail!(
            "Lean stopped without a verdict\n{}",
            clean(err.trim()).chars().take(2000).collect::<String>()
        );
    }
    Ok(Report {
        failed: !success,
        end: None,
        messages,
    })
}

// @arch node: Compile one file with Mathlib imported, as the cluster does
// @arch io lean-tools: Writes the file to a temporary folder and starts Lean there
pub async fn check(code: &str) -> Result<String> {
    if let Some(source) = super::aeneas::Source::of(code) {
        let (out, err, success) = super::aeneas::json(&source, code).await?;
        return super::render(report(&out, &err, success)?);
    }
    let dir = prepare().await?;
    let scratch = tempfile::tempdir()?;
    let file = scratch.path().join("Main.lean");
    // The cluster imports Mathlib whether or not the file does.
    fs::write(&file, format!("import Mathlib\n{code}"))?;
    let mut cmd = tool("lake").await?;
    cmd.arg("-d")
        .arg(dir)
        .args(["env", "lean", "--json"])
        .arg(&file)
        .current_dir(scratch.path());
    // @arch step lean-local 60: lean::local -> lean-tools: compile the file, watching its memory
    // @arch step lean-local 70: lean-tools --> lean::local: JSON messages, or no verdict if memory ran out
    let (out, err, status) = finish(cmd, "", TIMEOUT).await?;
    super::render(report(&out, &err, status.success())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn messages_point_at_the_callers_lines() {
        let out = r#"{"data":"'x' depends on axioms: [propext]","pos":{"column":0,"line":3},"severity":"information"}
printed by a program
{"data":"declaration uses `sorry`","pos":{"column":8,"line":2},"severity":"warning"}"#;
        let error = super::super::render(report(out, "", true).unwrap()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Lean failed\n2:0: info: 'x' depends on axioms: [propext]\ninfo: printed by a program\n1:8: warning: declaration uses `sorry`"
        );
        let silent = report("", "dyld: missing library", false).err().unwrap();
        assert!(silent.to_string().contains("missing library"));
    }

    #[test]
    fn running_out_of_memory_is_never_a_failed_proof() {
        let exit = |raw| std::process::ExitStatus::from_raw(raw);
        assert!(ran_out(
            "(kernel) excessive memory consumption detected",
            exit(256)
        ));
        assert!(ran_out("", exit(libc::SIGKILL)));
        assert!(ran_out("", exit(137 << 8)));
        assert!(!ran_out("type mismatch", exit(256)));
        let stop = allowance(Some(900)).unwrap_err();
        assert!(stop.is::<MemoryStop>());
        assert!(
            stop.to_string().contains("900 MiB") && stop.to_string().contains("endo auth login")
        );
        assert_eq!(allowance(Some(9000)).unwrap(), 9000 - RESERVE);
        assert_eq!(allowance(None).unwrap(), u64::MAX);
    }

    #[test]
    fn the_local_environment_is_the_clusters() {
        assert_eq!(ENV, format!("local-{}", super::super::DEFAULT_ENV));
        assert!(
            ENV.ends_with(&MATHLIB[..12]) && ENV.contains(TOOLCHAIN.split(':').nth(1).unwrap())
        );
    }
}
