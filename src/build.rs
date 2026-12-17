// @arch module remote: Build a Lake project, on the cluster or on this machine
//! `endo lean build`: a whole Lake project built from a git repository, on the cluster
//! (`/lean/v1/builds`) or here (`lean/project.rs`). Either keeps the build's state; this starts it,
//! shows it and stops it. A finished build is a Lean environment of its own, and its key opens a
//! REPL on it.
//!
//! The service needs a commit, not a branch: it has no way out to the internet to ask, so endo
//! resolves the name with `git ls-remote` first.

use crate::auth::{clean, read_capped, Gateway};
use crate::backend::{self, Lean};
use crate::lean::project;
use anyhow::{bail, ensure, Context, Result};
use reqwest::{Method, Response};
use serde_json::{json, Value};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LIMIT: usize = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(60);
/// The most of a log the service sends.
const LOG_TAIL: usize = 262_144;

pub struct Start {
    pub git: String,
    pub rev: Option<String>,
    pub targets: Vec<String>,
    pub size: Option<String>,
    pub watch: bool,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// Server text on one line.
fn one(v: &Value) -> String {
    clean(v.as_str().unwrap_or_default())
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A build id goes into a path: the service makes them from `[a-z0-9]` only.
fn path_id(id: &str) -> Result<&str> {
    ensure!(
        !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
        "{} is not a build id",
        clean(id)
    );
    Ok(id)
}

// @arch node: JSON, or one sentence for why there is none
/// The answer as JSON, or one sentence for why there is none.
async fn answer(gw: &Gateway, r: Response) -> Result<Value> {
    let status = r.status().as_u16();
    let text = read_capped(r, LIMIT).await?;
    let body: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        return Ok(body);
    }
    let code = body["error"]["code"].as_str().unwrap_or_default();
    let reason = body["error"]["message"]
        .as_str()
        .or_else(|| body["error"].as_str())
        .map(|s| clean(s).trim().to_owned())
        .filter(|s| !s.is_empty());
    let because = reason.map(|r| format!(": {r}")).unwrap_or_default();
    match (status, code) {
        (404, "build_not_found") => bail!("No such build, or not one of yours."),
        (404, _) => bail!(
            "This Functorial id ({}) has no build service yet.",
            gw.origin()
        ),
        (401, _) => bail!("The sign-in was not accepted. Run `endo auth login`."),
        (400, _) => bail!("The service refused the build{because}"),
        (403, _) => bail!("Builds are refused for this account{because}"),
        (429, _) => bail!("Too many builds running{because}"),
        (503, _) => bail!("Builds are unavailable here{because}"),
        (n, _) => bail!("HTTP {n}{because}"),
    }
}

async fn get(gw: &Gateway, path: &str) -> Result<Value> {
    let r = gw.request(Method::GET, path, None, TIMEOUT).await?;
    answer(gw, r).await
}

// @arch node: Who builds: the cluster, or this machine
pub enum Builder {
    Cluster(Gateway),
    Here,
}

impl Builder {
    // @arch node: Build where `endo setup` put Lean
    pub fn current() -> Result<Self> {
        Ok(match backend::current().lean {
            Lean::Local => Self::Here,
            Lean::Functorial => Self::Cluster(Gateway::open(false)?),
        })
    }

    // @arch node: Ask for one build, wherever it runs
    // @arch io gateway: GET /lean/v1/builds/{id}
    async fn status(&self, id: &str) -> Result<Value> {
        match self {
            Self::Cluster(gw) => get(gw, &format!("/lean/v1/builds/{id}")).await,
            Self::Here => project::get(id),
        }
    }

    fn poll(&self) -> Duration {
        let usual = match self {
            Self::Cluster(_) => 15,
            Self::Here => 1,
        };
        Duration::from_secs(
            std::env::var("ENDO_BUILD_POLL_S")
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(usual),
        )
    }
}

/// `https://` only, with no credentials, query or fragment: it goes to `git` here and to the
/// service, which takes no other.
fn git_url(s: &str) -> Result<String> {
    let s = s.trim();
    let url = url::Url::parse(s).ok().filter(|u| {
        u.scheme() == "https"
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
            && u.query().is_none()
            && u.fragment().is_none()
    });
    ensure!(
        url.is_some() && !s.contains(char::is_whitespace),
        "{} is not an https:// git repository address such as https://github.com/AxiomMath/CFSG",
        clean(s)
    );
    Ok(s.to_owned())
}

fn is_commit(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The commit `rev` names in `git ls-remote` output: HEAD, a whole ref, a branch, or a tag
/// (an annotated tag's commit is its `^{}` line).
fn pick(listing: &str, rev: &str) -> Option<String> {
    let refs: Vec<(&str, &str)> = listing
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(sha, _)| is_commit(sha))
        .collect();
    [
        rev.to_owned(),
        format!("refs/heads/{rev}"),
        format!("refs/tags/{rev}^{{}}"),
        format!("refs/tags/{rev}"),
    ]
    .iter()
    .find_map(|want| refs.iter().find(|(_, r)| r == want))
    .map(|(sha, _)| sha.to_ascii_lowercase())
}

// @arch node: Turn a branch or tag into the commit the service needs
// @arch external git: git · The git command on this machine
// @arch io git: git ls-remote
/// The commit for `rev` (the remote's HEAD when none is given).
async fn resolve(git: &str, rev: Option<&str>) -> Result<String> {
    let rev = rev
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .unwrap_or("HEAD");
    if is_commit(rev) {
        return Ok(rev.to_ascii_lowercase());
    }
    ensure!(
        !rev.starts_with('-') && !rev.contains(char::is_whitespace),
        "{} is not a branch, tag or commit",
        clean(rev)
    );
    // @arch step lean-build 20: build -> git: ls-remote, unless given a full commit
    let run = tokio::process::Command::new("git")
        .args(["ls-remote", "--", git, rev, &format!("{rev}^{{}}")])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(TIMEOUT, run)
        .await
        .context("git ls-remote took over a minute")?
        .context("could not run git to resolve the revision; pass --rev with a 40-hex commit")?;
    ensure!(
        out.status.success(),
        "git ls-remote {git} failed: {}",
        clean(String::from_utf8_lossy(&out.stderr).trim())
    );
    // @arch step lean-build 30: git --> build: the commit
    pick(&String::from_utf8_lossy(&out.stdout), rev).with_context(|| {
        format!(
            "{} is not a branch or tag of {git}. Pass a branch, a tag or the full 40-hex commit.",
            clean(rev)
        )
    })
}

fn duration(secs: i64) -> String {
    let s = secs.max(0);
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    match (h, m) {
        (0, 0) => format!("{s}s"),
        (0, _) => format!("{m}m {s:02}s"),
        _ => format!("{h}h {m:02}m {s:02}s"),
    }
}

/// The time the build has run: the service's count, else from its start.
fn elapsed(v: &Value, now: i64) -> Option<i64> {
    v["seconds"].as_i64().or_else(|| {
        let start = v["started_at"].as_i64()?;
        Some(v["finished_at"].as_i64().unwrap_or(now) - start)
    })
}

fn progress(v: &Value) -> Option<String> {
    let done = v["progress"]["done"].as_u64()?;
    let total = v["progress"]["total"].as_u64().filter(|t| *t > 0)?;
    Some(format!(
        "{done}/{total} ({:.1}%)",
        done as f64 * 100.0 / total as f64
    ))
}

/// An env key goes into a command line for the person to paste.
fn safe_key(k: &str) -> bool {
    !k.is_empty()
        && k.len() <= 128
        && k.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn money(v: &Value) -> Option<String> {
    v.as_f64().map(|x| format!("${x:.2}"))
}

fn state_line(v: &Value) -> String {
    let state = one(&v["state"]);
    let phase = one(&v["phase"]);
    if phase.is_empty() || matches!(state.as_str(), "ok" | "canceled") {
        state
    } else {
        format!("{state} · {phase}")
    }
}

/// A build's status as a person reads it.
pub fn render(v: &Value, now: i64) -> String {
    let mut out = vec![
        format!("build     {}", one(&v["build"])),
        format!("state     {}", state_line(v)),
    ];
    let rev = one(&v["rev"]);
    let mut source = format!("{} @ {}", one(&v["git"]), &rev[..rev.len().min(12)]);
    let detail: Vec<String> = [one(&v["toolchain"]), one(&v["size"])]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    if !detail.is_empty() {
        source.push_str(&format!(" ({})", detail.join(", ")));
    }
    out.push(format!("source    {source}"));
    let targets: Vec<String> = v["targets"]
        .as_array()
        .map(|a| a.iter().map(one).collect())
        .unwrap_or_default();
    if !targets.is_empty() {
        out.push(format!("targets   {}", targets.join(", ")));
    }
    if let Some(p) = progress(v) {
        out.push(format!("progress  {p} modules"));
    }
    if let Some(s) = elapsed(v, now) {
        out.push(format!("elapsed   {}", duration(s)));
    }
    let message = one(&v["message"]);
    if !message.is_empty() {
        out.push(format!("message   {message}"));
    }
    if let Some(c) = v["cost"].as_object() {
        let mut parts = vec![format!(
            "{} so far",
            money(&c.get("usd").cloned().unwrap_or_default()).unwrap_or("$?".into())
        )];
        if let Some(h) = c.get("usd_per_hour").and_then(money) {
            parts.push(format!("{h}/h"));
        }
        let node = c.get("node").map(one).unwrap_or_default();
        if !node.is_empty() {
            let mut n = node;
            let spec: Vec<String> = [
                c.get("vcpu")
                    .and_then(Value::as_u64)
                    .map(|x| format!("{x} vCPU")),
                c.get("volume_gb")
                    .and_then(Value::as_u64)
                    .map(|x| format!("{x} GB")),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !spec.is_empty() {
                n.push_str(&format!(" ({})", spec.join(", ")));
            }
            parts.push(format!("on {n}"));
        }
        if let Some(p) = c.get("projected_usd").and_then(money) {
            parts.push(format!("projected {p}"));
        }
        out.push(format!("cost      {}", parts.join(" · ")));
    }
    let key = one(&v["env_key"]);
    if v["state"] == "ok" && !key.is_empty() {
        out.push(format!("env       {key}"));
        if safe_key(&key) {
            out.push(format!("          endo lean repl --env {key}"));
        }
    }
    if v["state"] == "failed" {
        let tail = clean(v["log_tail"].as_str().unwrap_or_default());
        let lines: Vec<&str> = tail.trim_end().lines().collect();
        if !lines.is_empty() {
            out.push("log       (last lines; endo lean build log ID shows more)".into());
            for l in &lines[lines.len().saturating_sub(12)..] {
                out.push(format!("  {l}"));
            }
        }
    }
    out.join("\n")
}

/// One line per build, for `list` and for each change while watching.
pub fn summary(v: &Value, now: i64) -> String {
    let mut parts = vec![state_line(v)];
    parts.extend(progress(v));
    parts.extend(elapsed(v, now).map(duration));
    let message = one(&v["message"]);
    if !message.is_empty() && v["state"] != "ok" {
        parts.push(message);
    }
    if let Some(usd) = v["cost"].get("usd").and_then(money) {
        parts.push(usd);
    }
    let key = one(&v["env_key"]);
    if v["state"] == "ok" && !key.is_empty() {
        parts.push(format!("env {key}"));
    }
    parts.join(" · ")
}

fn finished(v: &Value) -> bool {
    matches!(v["state"].as_str(), Some("ok" | "failed" | "canceled"))
}

fn exit(v: &Value) -> ExitCode {
    if v["state"] == "ok" {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The summary less the time, which alone is no change worth a line.
fn change(v: &Value) -> String {
    let mut quiet = v.clone();
    if let Some(o) = quiet.as_object_mut() {
        for k in ["seconds", "started_at", "finished_at"] {
            o.remove(k);
        }
    }
    summary(&quiet, 0)
}

// @arch node: Print each change until the build ends
/// Print a line whenever the build changes, and the whole status once it ends.
async fn watch(on: &Builder, id: &str, mut v: Value) -> Result<ExitCode> {
    eprintln!(
        "Watching. Ctrl-C stops watching, not the build; `endo lean build cancel {id}` stops it."
    );
    let mut last = change(&v);
    // @arch step lean-build 60: loop with --watch, until it is ok, failed or canceled
    while !finished(&v) {
        tokio::time::sleep(on.poll()).await;
        // @arch step lean-build 70: build -> gateway: GET /lean/v1/builds/{id}
        v = on.status(id).await?;
        let now_line = change(&v);
        if now_line != last {
            println!("{}", summary(&v, now()));
            last = now_line;
        }
    }
    // @arch step lean-build 80: end
    // @arch step lean-build 90: build -> user: status, and the key that opens a REPL
    println!("\n{}", render(&v, now()));
    Ok(exit(&v))
}

// @arch node: Start a build, and perhaps follow it
// @arch sequence lean-build: Building a Lake project
// @arch io gateway: POST /lean/v1/builds
pub async fn start(on: &Builder, s: Start) -> Result<ExitCode> {
    let git = git_url(&s.git)?;
    let rev = resolve(&git, s.rev.as_deref()).await?;
    let size = s.size.filter(|s| !s.trim().is_empty());
    let v = match on {
        Builder::Cluster(gw) => {
            let mut body = json!({ "git": git, "rev": rev });
            if !s.targets.is_empty() {
                body["targets"] = json!(s.targets);
            }
            if let Some(size) = size {
                body["size"] = json!(size.trim());
            }
            // @arch step lean-build 40: build -> gateway: POST /lean/v1/builds with git and commit
            // @arch step lean-build 50: gateway --> build: build ID and state
            let r = gw
                .request(Method::POST, "/lean/v1/builds", Some(&body), TIMEOUT)
                .await?;
            answer(gw, r).await?
        }
        Builder::Here => {
            ensure!(
                size.is_none(),
                "--size chooses a machine on Functorial. This build runs on this computer."
            );
            eprintln!(
                "Building on this computer. The project's build code runs with your permissions."
            );
            project::create(&git, &rev, &s.targets).await?
        }
    };
    println!("{}", render(&v, now()));
    let id = one(&v["build"]);
    let id = path_id(&id)?.to_owned();
    if s.watch {
        return watch(on, &id, v).await;
    }
    if !finished(&v) {
        eprintln!("`endo lean build status {id} --watch` follows it.");
    }
    Ok(ExitCode::SUCCESS)
}

// @arch node: Show one build
pub async fn status(on: &Builder, id: &str, follow: bool) -> Result<ExitCode> {
    let id = path_id(id)?;
    let v = on.status(id).await?;
    if follow && !finished(&v) {
        println!("{}", render(&v, now()));
        return watch(on, id, v).await;
    }
    println!("{}", render(&v, now()));
    Ok(ExitCode::SUCCESS)
}

// @arch node: Print the end of a log
// @arch io gateway: GET /lean/v1/builds/{id}/log
pub async fn log(on: &Builder, id: &str) -> Result<ExitCode> {
    let id = path_id(id)?;
    let log = match on {
        Builder::Cluster(gw) => {
            let v = get(gw, &format!("/lean/v1/builds/{id}/log?tail={LOG_TAIL}")).await?;
            v["log"].as_str().unwrap_or_default().to_owned()
        }
        Builder::Here => project::log(id, LOG_TAIL as u64)?,
    };
    let log = clean(&log);
    print!("{log}");
    if !log.is_empty() && !log.ends_with('\n') {
        println!();
    }
    Ok(ExitCode::SUCCESS)
}

// @arch node: List builds
// @arch io gateway: GET /lean/v1/builds
pub async fn list(on: &Builder) -> Result<ExitCode> {
    let builds = match on {
        Builder::Cluster(gw) => {
            let v = get(gw, "/lean/v1/builds").await?;
            v["builds"].as_array().cloned().unwrap_or_default()
        }
        Builder::Here => project::list()?,
    };
    if builds.is_empty() {
        println!("No builds.");
    }
    let now = now();
    for b in &builds {
        let rev = one(&b["rev"]);
        println!(
            "{}  {} @ {}  {}",
            one(&b["build"]),
            one(&b["git"]),
            &rev[..rev.len().min(12)],
            summary(b, now)
        );
    }
    Ok(ExitCode::SUCCESS)
}

// @arch node: Stop a build and keep its volume
// @arch io gateway: DELETE /lean/v1/builds/{id}
pub async fn cancel(on: &Builder, id: &str) -> Result<ExitCode> {
    let id = path_id(id)?;
    let kept = match on {
        Builder::Cluster(gw) => {
            let path = format!("/lean/v1/builds/{id}");
            let r = gw.request(Method::DELETE, &path, None, TIMEOUT).await?;
            answer(gw, r).await?;
            "volume is"
        }
        Builder::Here => {
            project::cancel(id).await?;
            "files are"
        }
    };
    println!("Stopped build {id}. Its {kept} kept: starting the same build again resumes it.");
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn revisions_resolve_to_commits() {
        let listing = format!(
            "{SHA}\tHEAD\n{}\trefs/heads/main\n{}\trefs/tags/v1\n{}\trefs/tags/v1^{{}}\n",
            "a".repeat(40),
            "b".repeat(40),
            "c".repeat(40)
        );
        assert_eq!(pick(&listing, "HEAD").as_deref(), Some(SHA));
        assert_eq!(pick(&listing, "main"), Some("a".repeat(40)));
        // An annotated tag names its commit on the ^{} line.
        assert_eq!(pick(&listing, "v1"), Some("c".repeat(40)));
        assert_eq!(pick(&listing, "refs/heads/main"), Some("a".repeat(40)));
        assert_eq!(pick(&listing, "nope"), None);
        assert!(is_commit(SHA) && !is_commit("0123456"));
    }

    #[test]
    fn only_plain_https_repositories() {
        assert!(git_url("https://github.com/AxiomMath/CFSG").is_ok());
        for bad in [
            "http://github.com/a/b",
            "ext::sh -c x",
            "--upload-pack=x",
            "https://u:p@github.com/a/b",
            "https://github.com/a/b?x=1",
            "file:///etc",
            "git@github.com:a/b.git",
        ] {
            assert!(git_url(bad).is_err(), "{bad}");
        }
        assert!(path_id("b3f9a1").is_ok());
        assert!(path_id("../x").is_err() && path_id("B1").is_err() && path_id("").is_err());
    }

    #[test]
    fn a_status_reads_for_a_person() {
        let v = json!({"build":"b3f9","git":"https://github.com/AxiomMath/CFSG","rev":SHA,
            "targets":[],"size":"xlarge","state":"running","phase":"build",
            "progress":{"done":1234,"total":61000},"started_at":1000,"seconds":5321,
            "toolchain":"v4.36.0","message":"building\u{1b}[2J"});
        let s = render(&v, 9999);
        assert_eq!(
            s,
            "build     b3f9\nstate     running · build\nsource    https://github.com/AxiomMath/CFSG @ 0123456789ab (v4.36.0, xlarge)\nprogress  1234/61000 (2.0%) modules\nelapsed   1h 28m 41s\nmessage   building[2J"
        );
        assert!(!s.contains("cost") && !s.contains("endo lean repl"));
        let ok = json!({"build":"b3f9","state":"ok","phase":"seal","env_key":"cfsg-0123456789ab",
            "started_at":100,"finished_at":160,
            "cost":{"usd":12.714,"usd_per_hour":8.6,"node":"c7i.48xlarge","vcpu":192,"volume_gb":1000,"projected_usd":240.0}});
        let s = render(&ok, 9999);
        assert!(s.contains("state     ok\n"), "{s}");
        assert!(s.contains("elapsed   1m 00s"), "{s}");
        assert!(s.contains("cost      $12.71 so far · $8.60/h · on c7i.48xlarge (192 vCPU, 1000 GB) · projected $240.00"), "{s}");
        assert!(
            s.ends_with(
                "env       cfsg-0123456789ab\n          endo lean repl --env cfsg-0123456789ab"
            ),
            "{s}"
        );
        // A key that is not safe to paste is shown, not offered as a command.
        let odd = json!({"state":"ok","env_key":"a;rm -rf ~"});
        assert!(!render(&odd, 0).contains("endo lean repl"));
        assert_eq!(
            summary(&ok, 0),
            "ok · 1m 00s · $12.71 · env cfsg-0123456789ab"
        );
        assert_eq!(
            summary(&json!({"state":"queued","message":"waiting for a node"}), 0),
            "queued · waiting for a node"
        );
    }
}
