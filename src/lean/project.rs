// @arch module local: Build a Lake project on this machine, in the background
//! `endo lean build` with a local Lean. A build lives in ~/.endo/builds/ID: the checkout, the log
//! and `build.json`, which has the fields of the cluster's answer, so `build.rs` prints both alike.
//! A detached Endo runs it and holds its lock, so a free lock means that nobody is building.
use super::local;
use crate::{auth::clean, memory, toolchain};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn root() -> Result<PathBuf> {
    Ok(toolchain::home()?.join("builds"))
}

// @arch node: One build's folder
struct Build {
    dir: PathBuf,
}

impl Build {
    fn find(id: &str) -> Result<Self> {
        let build = Self::at(&root()?, id);
        ensure!(
            build.dir.join("build.json").is_file(),
            "There is no build {id} on this computer. `endo lean build list` shows them. ENDO_LEAN=functorial before the command asks Functorial instead."
        );
        Ok(build)
    }

    fn at(root: &Path, id: &str) -> Self {
        Self { dir: root.join(id) }
    }

    fn src(&self) -> PathBuf {
        self.dir.join("src")
    }

    // @arch node: Claim a build, so that one process runs it
    // @arch io dot-endo: Creates and locks builds/ID/lock
    /// The lock, if nobody holds it.
    fn lock(&self) -> Result<Option<fs::File>> {
        let file = fs::File::create(self.dir.join("lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(e)) => Err(e.into()),
        }
    }

    // @arch node: Is the process that runs the build still alive
    // @arch io dot-endo: Tries the lock
    fn running(&self) -> bool {
        // A shared lock, so that two people who ask do not see each other.
        fs::File::open(self.dir.join("lock"))
            .is_ok_and(|f| matches!(f.try_lock_shared(), Err(fs::TryLockError::WouldBlock)))
    }

    // @arch node: The state as the build last saved it
    // @arch io dot-endo: Reads builds/ID/build.json
    fn saved(&self) -> Result<Value> {
        let path = self.dir.join("build.json");
        serde_json::from_slice(&fs::read(&path)?).with_context(|| format!("{}", path.display()))
    }

    fn save(&self, v: &Value) -> Result<()> {
        let mut tmp = tempfile::NamedTempFile::new_in(&self.dir)?;
        tmp.write_all(v.to_string().as_bytes())?;
        tmp.persist(self.dir.join("build.json"))?;
        Ok(())
    }

    /// Change some fields of the saved state.
    fn update(&self, fields: Value) -> Result<()> {
        let mut v = self.saved()?;
        for (k, x) in fields.as_object().into_iter().flatten() {
            v[k] = x.clone();
        }
        self.save(&v)
    }

    // @arch node: The end of the log
    // @arch io dot-endo: Reads builds/ID/log
    fn tail(&self, bytes: u64) -> String {
        let read = || -> std::io::Result<Vec<u8>> {
            let mut f = fs::File::open(self.dir.join("log"))?;
            let len = f.metadata()?.len();
            f.seek(SeekFrom::Start(len.saturating_sub(bytes)))?;
            let mut out = Vec::new();
            f.read_to_end(&mut out)?;
            Ok(out)
        };
        String::from_utf8_lossy(&read().unwrap_or_default()).into_owned()
    }

    // @arch node: The saved state, corrected when the process that wrote it is gone
    fn state(&self) -> Result<Value> {
        // Ask before reading: a build that ends in between has saved its result.
        let running = self.running();
        let mut v = self.saved()?;
        let tail = self.tail(16 * 1024);
        if matches!(v["state"].as_str(), Some("queued" | "running")) {
            if !running {
                v["state"] = json!("failed");
                v["message"] = json!(
                    "The build stopped before it finished. Start it again to continue from there."
                );
                v["finished_at"] = v["started_at"].clone();
            } else if v["phase"] == "build" {
                if let Some((done, total)) = progress(&tail) {
                    v["progress"] = json!({"done":done, "total":total});
                }
            }
        }
        v["log_tail"] = json!(tail);
        Ok(v)
    }
}

/// The last `[done/total]` that Lake printed.
fn progress(log: &str) -> Option<(u64, u64)> {
    log.lines().rev().find_map(|l| {
        let (_, rest) = l.split_once('[')?;
        let (done, total) = rest.split_once(']')?.0.split_once('/')?;
        Some((done.trim().parse().ok()?, total.trim().parse().ok()?))
    })
}

/// The same repository, commit and targets are the same build, so starting it again resumes it.
fn identify(git: &str, rev: &str, targets: &[String]) -> String {
    let mut hash = Sha256::new();
    for part in [git, rev]
        .into_iter()
        .chain(targets.iter().map(String::as_str))
    {
        hash.update(part);
        hash.update([0]);
    }
    format!("{:x}", hash.finalize())[..12].to_owned()
}

// @arch node: Start a build in a process that outlives this one
// @arch io dot-endo: Creates builds/ID with its state, log and lock
// @arch io executable: Starts Endo again, detached, with the lock as its standard input
pub async fn create(git: &str, rev: &str, targets: &[String]) -> Result<Value> {
    ensure!(
        targets.iter().all(|t| !t.starts_with('-') && !t.is_empty()),
        "a target cannot start with -"
    );
    let id = identify(git, rev, targets);
    let build = Build::at(&root()?, &id);
    fs::create_dir_all(&build.dir)?;
    let Some(lock) = build.lock()? else {
        // Someone else started it. Their state is saved right after the lock is taken.
        tokio::time::sleep(Duration::from_millis(200)).await;
        return build.state();
    };
    if let Ok(v) = build.saved() {
        if v["state"] == "ok" && build.src().is_dir() {
            return build.state();
        }
    }
    build.save(&json!({
        "build":id, "git":git, "rev":rev, "targets":targets, "state":"queued",
        "started_at":now(),
    }))?;
    let log = fs::File::create(build.dir.join("log"))?;
    let mut cmd = std::process::Command::new(std::env::current_exe()?);
    cmd.args(["lean", "build", "run", &id])
        // The lock belongs to the open file. It is free again when that process ends.
        .stdin(lock)
        .stdout(log.try_clone()?)
        .stderr(log);
    // SAFETY: setsid is async-signal-safe. It only detaches the child from this terminal.
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    cmd.spawn().context("start the build")?;
    build.state()
}

pub fn get(id: &str) -> Result<Value> {
    Build::find(id)?.state()
}

pub fn log(id: &str, bytes: u64) -> Result<String> {
    Ok(Build::find(id)?.tail(bytes))
}

// @arch node: Every build on this machine, newest first
// @arch io dot-endo: Reads builds/
pub fn list() -> Result<Vec<Value>> {
    let entries = match fs::read_dir(root()?) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut all: Vec<_> = entries
        .flatten()
        .filter_map(|e| Build::find(e.file_name().to_str()?).ok()?.state().ok())
        .collect();
    all.sort_by_key(|v| std::cmp::Reverse(v["started_at"].as_i64()));
    Ok(all)
}

// @arch node: Stop a build and everything it started
pub async fn cancel(id: &str) -> Result<()> {
    let build = Build::find(id)?;
    for _ in 0..40 {
        ensure!(build.running(), "Build {id} is not running.");
        // The process saves its ID first. While it holds the lock, the ID is its own.
        if let Some(pid) = build.saved()?["pid"].as_i64().filter(|p| *p > 1) {
            // SAFETY: the process leads the session that `create` gave it.
            unsafe { libc::killpg(pid as libc::pid_t, libc::SIGKILL) };
            while build.running() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            return build.update(json!({"state":"canceled", "finished_at":now()}));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    bail!("Build {id} has not started yet. Try again.")
}

// @arch node: Run a build to its end inside the detached process
// @arch calls: lean::project::steps · the future is raced against the memory watch
pub async fn run(id: &str) -> Result<()> {
    let build = Build::find(id)?;
    // SAFETY: getpgrp takes no arguments and always succeeds.
    let group = unsafe { libc::getpgrp() } as u32;
    ensure!(
        group == std::process::id() && build.running(),
        "`endo lean build` starts this itself"
    );
    build.update(json!({"state":"running", "pid":group}))?;
    let result = async {
        let budget = local::budget()?;
        let watch = async {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                if memory::held(group).is_some_and(|held| held > budget) {
                    break;
                }
            }
        };
        tokio::select! {
            result = steps(&build) => result,
            () = watch => bail!(
                "The build used more than the {budget} MiB of memory that this computer can spare, so Endo stopped it. This says nothing about the code."
            ),
        }
    }
    .await;
    let mut end = match result {
        Ok(()) => {
            json!({"state":"ok", "phase":"done", "message":"", "env_key":format!("local-{id}")})
        }
        Err(e) => json!({"state":"failed", "message":clean(&format!("{e:#}"))}),
    };
    end["finished_at"] = json!(now());
    build.update(end)?;
    // A failed step can leave compilers behind. This ends them, and this process with them.
    // SAFETY: this process leads the group, as checked above.
    unsafe { libc::killpg(group as libc::pid_t, libc::SIGKILL) };
    Ok(())
}

const FETCH: &str = "set -e
[ -d src/.git ] || git init -q src
cd src
git cat-file -e \"$2^{commit}\" 2>/dev/null || git fetch --depth 1 \"$1\" \"$2\"
git checkout -q --force --detach \"$2\"";

// @arch node: Fetch the commit, get Mathlib compiled if it is used, and build
// @arch io dot-endo: Reads the checkout for its toolchain and lakefile
async fn steps(build: &Build) -> Result<()> {
    let v = build.saved()?;
    let text = |k: &str| v[k].as_str().unwrap_or_default();
    let src = build.src();
    let phase = |name: &str| build.update(json!({"phase":name}));
    phase("fetch")?;
    let mut cmd = local::lake(&build.dir).await?;
    cmd.env("GIT_TERMINAL_PROMPT", "0").args([
        "sh",
        "-c",
        FETCH,
        "fetch",
        text("git"),
        text("rev"),
    ]);
    step(cmd, "Could not fetch the repository").await?;
    ensure!(
        ["lakefile.toml", "lakefile.lean"]
            .iter()
            .any(|f| src.join(f).is_file()),
        "The repository has no lakefile at its top level"
    );
    if let Ok(name) = fs::read_to_string(src.join("lean-toolchain")) {
        let name = name.trim();
        let name = name.rsplit(':').next().unwrap_or(name);
        build.update(json!({"toolchain":clean(name)}))?;
    }
    if uses_mathlib(&src) {
        phase("cache")?;
        local::room(&src)?;
        let archives = build.dir.join("archives");
        let mut cmd = local::lake(&src).await?;
        cmd.env("MATHLIB_CACHE_DIR", &archives)
            .args(["lake", "exe", "cache", "get"]);
        // Without the cache Lake compiles Mathlib itself, which is slow but right.
        if let Err(e) = step(cmd, "Mathlib's compiled files are not available").await {
            println!("{e:#}. Building Mathlib from source.");
        }
        let _ = fs::remove_dir_all(archives);
    }
    phase("build")?;
    let mut cmd = local::lake(&src).await?;
    cmd.args(["lake", "build"]);
    cmd.args(
        v["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str),
    );
    step(cmd, "Lake could not build the project").await
}

// @arch node: Run one program of a build, with its output in the log
// @arch io lean-tools: Starts Git and Lake in the checkout
async fn step(mut cmd: tokio::process::Command, failed: &str) -> Result<()> {
    // Not a new process group: stopping the build stops this too.
    let status = cmd.stdin(Stdio::null()).status().await?;
    ensure!(status.success(), "{failed} ({status})");
    Ok(())
}

// @arch node: Does the project depend on Mathlib
// @arch io dot-endo: Reads the checkout's lake-manifest.json
fn uses_mathlib(src: &Path) -> bool {
    fs::read(src.join("lake-manifest.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .is_some_and(|v| {
            let packages = v["packages"].as_array();
            packages.is_some_and(|all| all.iter().any(|p| p["name"] == "mathlib"))
        })
}

// @arch node: Where a finished build is, and the modules that a REPL on it imports
pub fn environment(key: &str) -> Result<(PathBuf, Vec<String>)> {
    let id = key
        .strip_prefix("local-")
        .filter(|id| id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        .with_context(|| {
            format!(
                "{} is not an environment on this computer. Use {} or the key of a build that `endo lean build list` shows.",
                clean(key),
                local::ENV
            )
        })?;
    let build = Build::find(id)?;
    ensure!(
        build.saved()?["state"] == "ok",
        "Build {id} has not finished. `endo lean build status {id}` shows it."
    );
    let src = build.src();
    let modules = modules(&src);
    ensure!(
        !modules.is_empty(),
        "Build {id} has no compiled modules in .lake/build/lib"
    );
    Ok((src, modules))
}

// @arch node: Find what a REPL on a build imports
// @arch io dot-endo: Lists the compiled modules
/// The library roots, which import the rest. A build of single modules may have none.
fn modules(src: &Path) -> Vec<String> {
    let lib = src.join(".lake/build/lib");
    // Lake moved the files down a level in 2025.
    let lib = Some(lib.join("lean")).filter(|d| d.is_dir()).unwrap_or(lib);
    let mut all = Vec::new();
    let mut queue = vec![(lib, String::new())];
    while let Some((dir, prefix)) = queue.pop() {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if path.is_dir() {
                queue.push((path, format!("{prefix}{name}.")));
            } else if let Some(stem) = name.strip_suffix(".olean") {
                all.push(format!("{prefix}{stem}"));
            }
        }
    }
    all.sort();
    // Two programs both define `main`, and cannot be imported together.
    let roots: Vec<_> = all
        .iter()
        .filter(|m| !m.contains('.') && *m != "Main")
        .cloned()
        .collect();
    if roots.is_empty() {
        all
    } else {
        roots
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_is_named_by_what_it_builds() {
        let targets = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let id = identify("https://a/b", "c", &[]);
        assert_eq!(id, identify("https://a/b", "c", &[]));
        assert_ne!(id, identify("https://a/b", "c", &targets(&["T"])));
        assert_ne!(
            identify("g", "r", &targets(&["a", "b"])),
            identify("g", "r", &targets(&["ab"]))
        );
        assert_eq!(id.len(), 12);
    }

    #[test]
    fn progress_is_the_last_count_that_lake_printed() {
        let log = "✔ [2/9] Built A\nwarning: x[i]\n⚠ [7/9] Built B\nnote [a/b]\n";
        assert_eq!(progress(log), Some((7, 9)));
        assert_eq!(progress("nothing"), None);
    }

    #[test]
    fn a_repl_imports_the_library_roots() {
        let dir = tempfile::tempdir().unwrap();
        let lib = dir.path().join(".lake/build/lib/lean");
        fs::create_dir_all(lib.join("Foo")).unwrap();
        fs::write(lib.join("Foo/Bar.olean"), "").unwrap();
        fs::write(lib.join("Main.olean"), "").unwrap();
        assert_eq!(modules(dir.path()), ["Foo.Bar", "Main"]);
        fs::write(lib.join("Foo.olean"), "").unwrap();
        fs::write(lib.join("Foo.olean.private"), "").unwrap();
        assert_eq!(modules(dir.path()), ["Foo"]);
    }

    #[test]
    fn a_build_whose_process_is_gone_has_failed() {
        let dir = tempfile::tempdir().unwrap();
        let build = Build::at(dir.path(), "x");
        fs::create_dir(&build.dir).unwrap();
        build
            .save(&json!({"state":"running", "phase":"build", "started_at":5}))
            .unwrap();
        fs::write(build.dir.join("log"), "✔ [1/4] Built A\n").unwrap();
        let lock = build.lock().unwrap().unwrap();
        assert!(build.lock().unwrap().is_none());
        let v = build.state().unwrap();
        assert_eq!(
            (&v["state"], &v["progress"]["done"]),
            (&json!("running"), &json!(1))
        );
        // Dropping it is not enough: a program that another test starts may hold a copy for a moment.
        lock.unlock().unwrap();
        assert_eq!(build.state().unwrap()["state"], "failed");
    }
}
