// @arch module remote: Replace this executable with a published release
//! Install a published build over the executable that invoked this command.
use crate::auth;
use anyhow::{bail, ensure, Context, Result};
use reqwest::Client;
use semver::Version;
use sha2::{Digest, Sha256};
use std::env::consts::{ARCH, OS};
use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const METADATA_LIMIT: usize = 64 * 1024;
const ARCHIVE_LIMIT: usize = 64 * 1024 * 1024;

/// What a person types to update inside Endo, and whether it asks for staging.
pub const USAGE: &str = "Use /update or /update --staging.";

// @arch node: Recognize an update typed in a chat, as a command or as the shell would take it
pub fn request(line: &str) -> Option<bool> {
    let words: Vec<_> = line.split_whitespace().collect();
    match words[..] {
        ["/update"] | ["endo", "update"] => Some(false),
        ["/update", "--staging"] | ["endo", "update", "--staging"] => Some(true),
        _ => None,
    }
}

// @arch node: Pick the release site and find this executable. Says whether it was replaced
pub async fn run(staging: bool, say: impl Fn(String)) -> Result<bool> {
    let site = if staging {
        "https://staging.endo.sh"
    } else {
        "https://endo.sh"
    };
    let exe = std::env::current_exe()?;
    // Linux names a running executable this way once an earlier update has replaced it.
    let path = exe.to_string_lossy();
    let exe = Path::new(path.strip_suffix(" (deleted)").unwrap_or(&path)).canonicalize()?;
    install(site, &exe, say).await
}

// @arch node: Download with a size limit
// @arch external releases: Release site · endo.sh or staging.endo.sh, without sign-in
// @arch io releases: GET /releases/…
async fn fetch(http: &Client, url: String, limit: usize) -> Result<Vec<u8>> {
    let response = http
        .get(&url)
        .timeout(Duration::from_secs(180))
        .send()
        .await?;
    if response.status() == reqwest::StatusCode::NOT_FOUND
        && url == "https://endo.sh/releases/latest"
    {
        bail!("No release is available at endo.sh. Use `endo update --staging` for staging.");
    }
    ensure!(
        response.status().is_success(),
        "{url} returned {}",
        response.status()
    );
    auth::read_bytes(response, limit)
        .await
        .with_context(|| format!("reading {url}"))
}

fn target(os: &str, arch: &str) -> Result<&'static str> {
    match (os, arch) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-musl"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-musl"),
        _ => bail!("no Endo release for {os} on {arch}"),
    }
}

fn checksum<'a>(sums: &'a str, file: &str) -> Result<&'a str> {
    let mut matches = sums.lines().filter_map(|line| {
        let (hash, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim_start();
        (name.strip_prefix('*').unwrap_or(name) == file).then_some(hash)
    });
    let hash = matches
        .next()
        .with_context(|| format!("SHA256SUMS has no entry for {file}"))?;
    ensure!(
        matches.next().is_none() && hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()),
        "invalid or duplicate SHA256SUMS entry for {file}"
    );
    Ok(hash)
}

// @arch node: Verify a newer release, then swap it in atomically
// @arch sequence update: Updating Endo
// @arch external executable: Endo executable · The installed binary on disk
// @arch io releases: latest, SHA256SUMS and the archive for this platform
// @arch io executable: Unpacks beside it, tests it and renames it over the old one
async fn install(site: &str, exe: &Path, say: impl Fn(String)) -> Result<bool> {
    let http = auth::http()?;
    // @arch step update 5: note update: Started by endo update, or by /update in the chat or the spec editor
    // @arch step update 10: update -> releases: GET /releases/latest
    // @arch step update 20: releases --> update: vX.Y.Z
    let latest =
        String::from_utf8(fetch(&http, format!("{site}/releases/latest"), METADATA_LIMIT).await?)?;
    let version = latest
        .trim()
        .strip_prefix('v')
        .and_then(|s| Version::parse(s).ok())
        .filter(|v| v.pre.is_empty() && v.build.is_empty())
        .with_context(|| format!("{site}/releases/latest must contain vX.Y.Z"))?;
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    if current == version {
        say(format!("⟳ endo {current} is up to date on {site}"));
        return Ok(false);
    }
    if current > version {
        say(format!(
            "⟳ Keeping endo {current}. The latest release on {site} is {version}."
        ));
        return Ok(false);
    }

    let release = format!("{site}/releases/v{version}");
    let file = format!("endo-{}.tar.gz", target(OS, ARCH)?);
    // @arch step update 30: opt it is newer than this build
    // @arch step update 40: update -> releases: GET SHA256SUMS
    let sums =
        String::from_utf8(fetch(&http, format!("{release}/SHA256SUMS"), METADATA_LIMIT).await?)?;
    let expected = checksum(&sums, &file)?;
    say(format!("⟳ Downloading endo {version} from {site}"));
    // @arch step update 50: update -> releases: GET endo-TARGET.tar.gz
    let archive = fetch(&http, format!("{release}/{file}"), ARCHIVE_LIMIT).await?;
    // @arch step update 60: update -> update: compare SHA-256
    let digest = format!("{:x}", Sha256::digest(&archive));
    ensure!(
        digest.eq_ignore_ascii_case(expected),
        "SHA-256 mismatch for {file}"
    );

    // Extract only the binary, on the same filesystem for an atomic replacement.
    let dir = exe.parent().context("missing Endo install directory")?;
    let temp =
        tempfile::tempdir_in(dir).with_context(|| format!("cannot write to {}", dir.display()))?;
    let tgz = temp.path().join(&file);
    let binary = temp.path().join("endo");
    fs::write(&tgz, archive)?;
    // @arch step update 70: update -> executable: unpack beside it and run --version
    // Captured, because a chat may own the terminal.
    let unpacked = Command::new("tar")
        .arg("-xzOf")
        .arg(&tgz)
        .arg("endo")
        .env_remove("TAR_OPTIONS")
        .stdout(File::create_new(&binary)?)
        .output()
        .context("could not run tar")?;
    ensure!(
        unpacked.status.success(),
        "could not unpack {file}: {}",
        String::from_utf8_lossy(&unpacked.stderr).trim()
    );
    fs::set_permissions(&binary, Permissions::from_mode(0o755))?;
    let check = Command::new(&binary)
        .arg("--version")
        .output()
        .context("cannot run downloaded Endo")?;
    ensure!(
        check.status.success()
            && String::from_utf8_lossy(&check.stdout).trim() == format!("endo {version}"),
        "{file} did not report endo {version}"
    );
    // @arch step update 80: update -> executable: rename over it
    // @arch step update 90: end
    fs::rename(&binary, exe).with_context(|| format!("cannot replace {}", exe.display()))?;
    say(format!(
        "⟳ Updated endo {current} → {version} at {}",
        exe.display()
    ));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{routing::get, Router};
    use std::io::Read;

    async fn serve(app: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        site
    }

    fn latest(tag: String) -> Router {
        Router::new().route("/releases/latest", get(move || async move { tag }))
    }

    async fn release(reported_version: &str, corrupt: bool) -> String {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("endo"),
            format!("#!/bin/sh\necho 'endo {reported_version}'\n"),
        )
        .unwrap();
        let output = Command::new("tar")
            .args(["-czf", "-", "endo"])
            .current_dir(dir.path())
            .env("COPYFILE_DISABLE", "1")
            .output()
            .unwrap();
        assert!(output.status.success());
        let mut bytes = output.stdout;
        let file = format!("endo-{}.tar.gz", target(OS, ARCH).unwrap());
        let sums = format!("{:x}  {file}\n", Sha256::digest(&bytes));
        if corrupt {
            bytes.push(0);
        }
        serve(
            latest("v99.2.0\n".into())
                .route(
                    "/releases/v99.2.0/SHA256SUMS",
                    get(move || async move { sums }),
                )
                .route(
                    &format!("/releases/v99.2.0/{file}"),
                    get(move || async move { bytes }),
                ),
        )
        .await
    }

    #[tokio::test]
    async fn installs_the_verified_target_with_an_atomic_rename() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("endo");
        fs::write(&exe, b"old").unwrap();
        let mut original = File::open(&exe).unwrap();
        let said = std::cell::RefCell::new(vec![]);
        let site = release("99.2.0", false).await;
        let replaced = install(&site, &exe, |s| said.borrow_mut().push(s)).await;
        assert!(replaced.unwrap());
        let said = said.into_inner();
        assert!(said.len() == 2 && said[1].contains("→ 99.2.0"), "{said:?}");
        let result = Command::new(&exe).arg("--version").output().unwrap();
        assert_eq!(result.stdout, b"endo 99.2.0\n");
        let mut bytes = vec![];
        original.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"old");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn failed_verification_keeps_the_original_executable() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("endo");
        fs::write(&exe, b"original").unwrap();
        for (site, reason) in [
            (release("99.2.0", true).await, "SHA-256 mismatch"),
            (release("99.1.0", false).await, "did not report endo 99.2.0"),
            (
                serve(latest("v1.0.0/../invalid".into())).await,
                "must contain vX.Y.Z",
            ),
        ] {
            let err = install(&site, &exe, |_| ()).await.unwrap_err();
            assert!(err.to_string().contains(reason), "{err:#}");
            assert_eq!(fs::read(&exe).unwrap(), b"original");
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }

    #[tokio::test]
    async fn current_and_newer_installs_only_read_latest() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("endo");
        for tag in [concat!("v", env!("CARGO_PKG_VERSION")), "v0.0.1"] {
            let site = serve(latest(tag.into())).await;
            assert!(!install(&site, &exe, |_| ()).await.unwrap());
            assert!(!exe.exists());
        }
    }

    #[test]
    fn only_a_whole_update_command_is_an_update() {
        assert_eq!(request("/update"), Some(false));
        assert_eq!(request("  endo  update "), Some(false));
        assert_eq!(request("/update --staging"), Some(true));
        assert_eq!(request("endo update --staging"), Some(true));
        for line in ["/updates", "endo update please", "/update now", "update"] {
            assert_eq!(request(line), None);
        }
    }

    #[test]
    fn checksums_match_one_exact_filename() {
        let hash = "a".repeat(64);
        assert_eq!(checksum(&format!("{hash} *endo"), "endo").unwrap(), hash);
        assert!(checksum(&format!("{hash}  endo-old"), "endo").is_err());
        assert!(checksum(&format!("{hash}  endo\n{hash}  endo"), "endo").is_err());
        assert!(checksum("bad  endo", "endo").is_err());
    }
}
