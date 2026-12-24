// @arch module local: Find or bootstrap Nix, and run pinned packages with it
//! Endo uses the Nix on this machine if there is one. On Linux without Nix it fetches a static
//! client and keeps a private store in ~/.endo, through user namespaces or, where those are
//! blocked, through nix-portable and proot. macOS cannot relocate a store, so without Nix its
//! programs come from the PATH.
use anyhow::{bail, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Stdio,
    sync::Mutex,
    time::Duration,
};
use tokio::process::Command;

/// What Endo is fetching, for the screen that shows it. `None` prints to stderr instead.
static PROGRESS: Mutex<Option<String>> = Mutex::new(None);

// @arch node: Keep progress off stderr while a screen is drawn
pub fn attach_screen() {
    PROGRESS.lock().unwrap().get_or_insert_default();
}

// @arch node: Report a long download or setup step
pub fn say(message: &str) {
    let message = crate::auth::clean(message);
    match &mut *PROGRESS.lock().unwrap() {
        Some(shown) => *shown = message,
        None if !message.is_empty() => eprintln!("Endo · {message}"),
        None => (),
    }
}

// @arch node: The setup step in progress, if a screen should show one
pub fn progress() -> Option<String> {
    PROGRESS.lock().unwrap().clone().filter(|s| !s.is_empty())
}

pub fn home() -> Result<PathBuf> {
    Ok(std::env::home_dir()
        .context("no home directory")?
        .join(".endo"))
}

fn hash(b: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(b))
}

// Each slice is bin/<tool> in exactly one immutable archive. Never unpack other NAR entries.
struct Binary {
    nar: &'static str,
    archive: &'static str,
    start: usize,
    len: usize,
    digest: &'static str,
}
const X64: Binary = Binary {
    nar: "0bszij9ys6lqikv3jh2jymfxq38phb89vsm5z6l4d3jh0jaszljy",
    archive: "dc071dad2f59111a13be3f82b391ee97df736c6511bcc40f9923640d596b5f02",
    start: 400,
    len: 43326512,
    digest: "b712a7f5aca7b7c14f9f6ed743cd67dfee4f8da9e6976d76cc3bde233a10a8a3",
};
const ARM: Binary = Binary {
    nar: "1w56xy87kj1a17xzax2mh01m37wd0zdihicrd0mn7362558sdvd7",
    archive: "12d865aadc89c51bfa9175946d9fd220fbd999631d43088764d48edd96049a65",
    start: 400,
    len: 39652976,
    digest: "1cfd25ccacf52decad146fd0105fb6059801c49171a530f12b00ec8c3782d3c7",
};

// @arch node: Authenticate the compressed archive before decoding
// @arch external packages: Binary cache · cache.nixos.org
// @arch io packages: Downloads the pinned Nix archive without gateway credentials
async fn download(url: String, digest: &str) -> Result<Vec<u8>> {
    say(&format!("fetching {url}"));
    let res = crate::auth::http()?
        .get(url)
        .send()
        .await?
        .error_for_status()?;
    let data = crate::auth::read_bytes(res, 55_000_000).await?;
    ensure!(hash(&data) == digest, "tool archive checksum mismatch");
    Ok(data)
}
impl Binary {
    fn extract(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut decoder =
            ruzstd::decoding::StreamingDecoder::new(data).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        std::io::copy(
            &mut decoder.by_ref().take(self.start as u64),
            &mut std::io::sink(),
        )?;
        let mut buf = vec![0; self.len];
        decoder.read_exact(&mut buf)?;
        ensure!(hash(&buf) == self.digest, "unexpected executable in NAR");
        Ok(buf)
    }
    // @arch node: Atomically install one verified executable per digest
    // @arch io dot-endo: Reads and populates the local tool cache
    async fn get(&self, root: &Path, name: &str) -> Result<PathBuf> {
        let dir = root.join(self.digest);
        fs::create_dir_all(&dir)?;
        let path = dir.join(name);
        if path.try_exists()? {
            ensure!(
                hash(fs::read(&path)?) == self.digest,
                "corrupt tool {}",
                path.display()
            );
        } else {
            let data = download(
                format!("https://cache.nixos.org/nar/{}.nar.zst", self.nar),
                self.archive,
            )
            .await?;
            let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
            tmp.write_all(&self.extract(&data)?)?;
            tmp.as_file()
                .set_permissions(fs::Permissions::from_mode(0o500))?;
            tmp.persist(&path)?;
        }
        Ok(path)
    }
}

// The nix-portable release, for hosts that refuse user namespaces.
const PORTABLE_X64: &str = "b409c55904c909ac3aeda3fb1253319f86a89ddd1ba31a5dec33d4a06414c72a";
const PORTABLE_ARM: &str = "af41d8defdb9fa17ee361220ee05a0c758d3e6231384a3f969a314f9133744ea";
const PORTABLE: &str = "https://github.com/DavHau/nix-portable/releases/download/v012/nix-portable";

// @arch node: Fetch the Nix that works without user namespaces
/// GitHub answers a release download with a redirect. Follow only to its own storage.
// @arch external nix-portable: nix-portable · Static Nix with proot, from its GitHub release
// @arch io nix-portable: Downloads the pinned release, checked against its digest
async fn portable(root: &Path) -> Result<PathBuf> {
    let (arch, digest) = match std::env::consts::ARCH {
        "x86_64" => ("x86_64", PORTABLE_X64),
        _ => ("aarch64", PORTABLE_ARM),
    };
    let dir = root.join(digest);
    fs::create_dir_all(&dir)?;
    // It decides what to be from its own file name.
    let path = dir.join("nix-portable");
    if path.try_exists()? {
        ensure!(
            hash(fs::read(&path)?) == digest,
            "corrupt tool {}",
            path.display()
        );
        return Ok(path);
    }
    let url = format!("{PORTABLE}-{arch}");
    say(&format!("fetching {url}"));
    let http = crate::auth::http()?;
    let mut res = http.get(&url).send().await?;
    if res.status().is_redirection() {
        let next = res
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| reqwest::Url::parse(s).ok())
            .filter(|u| {
                u.scheme() == "https"
                    && u.host_str()
                        .is_some_and(|h| h.ends_with(".githubusercontent.com"))
            })
            .context("unexpected redirect from the nix-portable release")?;
        res = http.get(next).send().await?;
    }
    let data = crate::auth::read_bytes(res.error_for_status()?, 120_000_000).await?;
    ensure!(hash(&data) == digest, "nix-portable checksum mismatch");
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&data)?;
    tmp.as_file()
        .set_permissions(fs::Permissions::from_mode(0o500))?;
    tmp.persist(&path)?;
    Ok(path)
}

// @arch node: Where Nix packages run on this machine
enum Runtime {
    /// The Nix already installed here, with its own store.
    System(PathBuf),
    /// A static client and a private store, mounted at /nix in a user namespace.
    Private { nix: PathBuf, root: PathBuf },
    /// nix-portable with proot: slower, but needs no namespaces.
    Portable { exe: PathBuf, home: PathBuf },
    /// macOS without Nix. Programs come from the PATH.
    Host,
}

fn installed() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .filter(|d| d.is_absolute())
        .chain([PathBuf::from("/nix/var/nix/profiles/default/bin")])
        .map(|d| d.join("nix"))
        .find(|p| p.is_file())
}

// @arch node: Can this machine get packages without anyone installing something first
pub fn can_fetch() -> bool {
    installed().is_some()
        || (cfg!(target_os = "linux") && cfg!(any(target_arch = "x86_64", target_arch = "aarch64")))
}

// @arch node: Can an unprivileged process mount its own store here
// @arch external kernel-namespaces: User namespaces · Linux lets a process mount a private /nix, unless an administrator forbids it
// @arch io kernel-namespaces: Tries the two calls in a child that then exits
/// Nix mounts its private store with these two calls. Ubuntu allows the first and blocks the
/// second, so try both, in a child that then does nothing.
#[cfg(target_os = "linux")]
fn namespaces() -> bool {
    use std::os::unix::process::CommandExt;
    let mut probe = std::process::Command::new("/bin/sh");
    probe.args(["-c", ":"]);
    // SAFETY: the closure makes two system calls between fork and exec and allocates nothing.
    unsafe {
        probe.pre_exec(|| {
            let flags = libc::MS_REC | libc::MS_PRIVATE;
            if libc::unshare(libc::CLONE_NEWUSER | libc::CLONE_NEWNS) == 0
                && libc::mount(
                    std::ptr::null(),
                    c"/".as_ptr(),
                    std::ptr::null(),
                    flags,
                    std::ptr::null(),
                ) == 0
            {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error())
            }
        });
    }
    probe.status().is_ok_and(|s| s.success())
}
#[cfg(not(target_os = "linux"))]
fn namespaces() -> bool {
    false
}

// @arch node: Use the installed Nix, or set up a private one on Linux
// @arch io dot-endo: Creates local tools and store directories
async fn runtime() -> Result<Runtime> {
    let choice = std::env::var("ENDO_NIX").unwrap_or_default();
    ensure!(
        matches!(choice.as_str(), "" | "system" | "private" | "portable"),
        "ENDO_NIX is system, private or portable"
    );
    if matches!(choice.as_str(), "" | "system") {
        if let Some(nix) = installed() {
            return Ok(Runtime::System(nix));
        }
        ensure!(choice.is_empty(), "no Nix is installed here");
    }
    let binary = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => &X64,
        ("linux", "aarch64") => &ARM,
        ("macos", _) if choice.is_empty() => return Ok(Runtime::Host),
        _ => bail!("a private Nix store requires Linux on x86-64 or arm64"),
    };
    let home = home()?;
    let (dir, root) = (home.join("tools"), home.join("root"));
    for d in [&dir, &root] {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(d)?;
    }
    if choice == "portable" || (choice.is_empty() && !namespaces()) {
        let exe = portable(&dir).await?;
        return Ok(Runtime::Portable { exe, home: dir });
    }
    Ok(Runtime::Private {
        nix: binary.get(&dir, "nix").await?,
        root,
    })
}
const PKGS: &str = "github:NixOS/nixpkgs/898d20eb25585b8c1943adfe41b3da52a14f4575";
const OPTIONS: [&str; 8] = [
    "--extra-experimental-features",
    "nix-command flakes",
    "--option",
    "accept-flake-config",
    "false",
    "--option",
    "max-jobs",
    "0",
];
const CERTIFICATES: [&str; 4] = [
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/ca-bundle.pem",
    "/etc/ssl/cert.pem",
];

impl Runtime {
    // @arch node: Pin the package source, drop the caller's environment and never build from source
    // @arch io packages: Starts Nix, which fetches signed binaries
    /// A command that runs the arguments added to it with `packages` on its PATH.
    fn command(&self, packages: &[&str]) -> Command {
        let mut path = "/usr/bin:/bin".to_owned();
        let mut c = match self {
            Self::System(nix) => Command::new(nix),
            Self::Private { nix, .. } => Command::new(nix),
            Self::Portable { exe, .. } => {
                let mut c = Command::new(exe);
                c.arg("nix");
                c
            }
            Self::Host => {
                let user = std::env::var("PATH").unwrap_or_default();
                let elan = std::env::home_dir().unwrap_or_default().join(".elan/bin");
                path = format!("{user}:{}:{path}", elan.display());
                Command::new("/usr/bin/env")
            }
        };
        let user = std::env::home_dir().unwrap_or_default();
        c.env_clear()
            .env("PATH", path)
            // Someone's Git settings can rewrite the addresses Lake fetches from.
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
        match self {
            Self::Private { root, .. } => c.env("HOME", root),
            Self::Portable { home, .. } => c
                .env("HOME", home)
                .env("NP_LOCATION", home)
                .env("NP_RUNTIME", "proot")
                // It would otherwise install its own Git first.
                .env("NP_GIT", "/bin/false"),
            _ => c.env("HOME", user),
        };
        for name in ["TMPDIR", "USER", "LANG", "HTTPS_PROXY", "https_proxy"] {
            if let Some(v) = std::env::var_os(name) {
                c.env(name, v);
            }
        }
        if let Some(file) = CERTIFICATES.iter().find(|p| Path::new(p).is_file()) {
            for name in ["NIX_SSL_CERT_FILE", "SSL_CERT_FILE", "GIT_SSL_CAINFO"] {
                c.env(name, file);
            }
        }
        if matches!(self, Self::Host) {
            return c;
        }
        // As options, not NIX_CONFIG: nix-portable builds something small to test itself first.
        c.args(OPTIONS);
        if let Self::Private { root, .. } = self {
            c.arg("--store").arg(root);
        }
        c.args(["shell", "--no-write-lock-file"]);
        for p in packages {
            c.arg(format!("{PKGS}#{p}"));
        }
        c.arg("--command");
        c
    }
}

// @arch node: A command with these packages on its PATH, whatever provides them here
pub async fn command(packages: &[&str]) -> Result<Command> {
    Ok(runtime().await?.command(packages))
}

// @arch node: Say what to install on a Mac that has neither Nix nor the program
pub async fn require(program: &str) -> Result<()> {
    if matches!(runtime().await?, Runtime::Host) {
        let mut find = Runtime::Host.command(&[]);
        let found = find
            .args(["sh", "-c", "command -v \"$1\"", "find", program])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await?;
        ensure!(
            found.success(),
            "{program} is not available. On macOS Endo gets it from Nix. Install Nix from https://nixos.org/download and try again."
        );
    }
    Ok(())
}

// @arch node: A program was stopped because it took more memory than it was allowed
#[derive(Debug)]
pub struct OverBudget;
impl std::fmt::Display for OverBudget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the program used too much memory")
    }
}
impl std::error::Error for OverBudget {}

// @arch node: Keep packages that installed toolchains point into from being garbage collected
/// elan rewrites the programs it installs on Linux to load libraries from its own closure.
// @arch io packages: `nix build` fetches each package and registers a root
// @arch io dot-endo: Links the roots in tools/roots
pub async fn keep(packages: &[&str]) -> Result<()> {
    let runtime = runtime().await?;
    let Runtime::System(nix) = &runtime else {
        return Ok(());
    };
    let roots = home()?.join("tools").join("roots");
    fs::create_dir_all(&roots)?;
    for p in packages {
        let mut c = Command::new(nix);
        c.args(OPTIONS)
            .args(["build", "--no-write-lock-file", "--out-link"])
            .arg(roots.join(p))
            .arg(format!("{PKGS}#{p}"))
            .stdin(Stdio::null());
        let out = c.output().await?;
        ensure!(
            out.status.success(),
            "Nix could not fetch {p}\n{}",
            crate::auth::clean(&String::from_utf8_lossy(&out.stderr))
        );
    }
    Ok(())
}

// @arch node: Build a pinned flake that no cache holds, and keep it from being garbage collected
// @arch io packages: `nix build` compiles it on this machine
pub async fn build(flake: &str, link: &Path) -> Result<()> {
    let runtime = runtime().await?;
    let Runtime::System(nix) = &runtime else {
        bail!("Endo needs an installed Nix to build {flake}. See https://nixos.org/download");
    };
    let out = Command::new(nix)
        .args(&OPTIONS[..5])
        .args(["build", "--no-write-lock-file", "--out-link"])
        .arg(link)
        .arg(flake)
        .stdin(Stdio::null())
        .output()
        .await?;
    ensure!(
        out.status.success(),
        "Nix could not build {flake}\n{}",
        crate::auth::clean(&String::from_utf8_lossy(&out.stderr))
    );
    Ok(())
}

// @arch node: Run a program to its end with a deadline and a memory budget, and stop its whole process group on cancel
/// Standard output, standard error and the status. `budget` is private memory in MiB.
pub async fn finish(
    mut cmd: Command,
    input: &str,
    limit: Duration,
    budget: u64,
) -> Result<(String, String, std::process::ExitStatus)> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let program = cmd.as_std().get_program().to_string_lossy().into_owned();
    let mut child = crate::shell::Pipeline(
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .with_context(|| format!("Cannot start {program}"))?,
    );
    // The child leads its own group.
    let child_group = child.0.id().context("program already ended")?;
    let mut stdin = child.0.stdin.take().unwrap();
    let mut stdout = child.0.stdout.take().unwrap().take(8 * 1024 * 1024);
    let mut stderr = child.0.stderr.take().unwrap().take(1024 * 1024);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let run = async {
        let write = async {
            // A program may exit without reading its input.
            let _ = stdin.write_all(input.as_bytes()).await;
            drop(stdin);
            Ok(0)
        };
        tokio::try_join!(
            write,
            stdout.read_to_end(&mut out),
            stderr.read_to_end(&mut err)
        )?;
        child.0.wait().await
    };
    let group = child_group;
    let watch = async {
        loop {
            tokio::time::sleep(Duration::from_millis(250)).await;
            if crate::memory::held(group).is_some_and(|held| held > budget) {
                break;
            }
        }
    };
    let status = tokio::select! {
        status = tokio::time::timeout(limit, run) => status
            .with_context(|| format!("timed out after {} seconds", limit.as_secs()))??,
        () = watch => bail!(OverBudget),
    };
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    Ok((text(out), text(err), status))
}

// @arch node: Run an explicitly requested package in the user store
// @arch io packages: Nix fetches signed closures for pinned nixpkgs
pub async fn package(package: String, args: Vec<String>) -> Result<()> {
    ensure!(
        !package.is_empty()
            && package
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c)),
        "expected a nixpkgs attribute"
    );
    let runtime = runtime().await?;
    ensure!(
        !matches!(runtime, Runtime::Host),
        "endo package needs Nix on macOS. Install it from https://nixos.org/download."
    );
    let mut cmd = runtime.command(&[&package]);
    if args.is_empty() {
        cmd.arg(&package);
    } else {
        cmd.args(args);
    }
    ensure!(cmd.status().await?.success(), "package failed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(c: &Command) -> (Vec<String>, std::collections::HashMap<String, String>) {
        let c = c.as_std();
        let text = |s: &std::ffi::OsStr| s.to_string_lossy().into_owned();
        (
            c.get_args().map(text).collect(),
            c.get_envs()
                .filter_map(|(k, v)| Some((text(k), text(v?))))
                .collect(),
        )
    }

    #[test]
    fn every_runtime_pins_packages_and_refuses_source_builds() {
        let root = PathBuf::from("/private/root");
        for (runtime, first) in [
            (
                Runtime::System("/nix/bin/nix".into()),
                "--extra-experimental-features",
            ),
            (
                Runtime::Private {
                    nix: "/t/nix".into(),
                    root: root.clone(),
                },
                "--extra-experimental-features",
            ),
            (
                Runtime::Portable {
                    exe: "/t/nix-portable".into(),
                    home: root.clone(),
                },
                "nix",
            ),
        ] {
            let (args, env) = parts(&runtime.command(&["elan", "git"]));
            assert_eq!(args[0], first);
            assert!(
                args.contains(&format!("{PKGS}#elan")) && args.contains(&format!("{PKGS}#git"))
            );
            assert_eq!(args.last().unwrap(), "--command");
            assert!(args.windows(2).any(|w| w == ["max-jobs", "0"]));
            assert_eq!(
                args.iter().any(|a| a == "--store"),
                matches!(runtime, Runtime::Private { .. })
            );
            assert_eq!(
                env.get("NP_RUNTIME").map(String::as_str),
                matches!(runtime, Runtime::Portable { .. }).then_some("proot")
            );
        }
        let (args, env) = parts(&Runtime::Host.command(&["elan"]));
        assert!(args.is_empty() && env["PATH"].contains(".elan/bin"));
    }

    #[tokio::test]
    async fn a_program_is_stopped_at_its_deadline_and_may_ignore_its_input() {
        let sh = |script: &str| {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", script]);
            c
        };
        let second = Duration::from_secs(1);
        let (out, err, status) =
            finish(sh("echo a; echo b >&2; exit 3"), "x", 5 * second, u64::MAX)
                .await
                .unwrap();
        assert_eq!((out.trim(), err.trim(), status.code()), ("a", "b", Some(3)));
        let slow = finish(sh("sleep 30"), "", second / 10, u64::MAX).await;
        assert!(slow.unwrap_err().to_string().contains("timed out"));
        // awk holds one long string, so the memory is its own.
        let hog = "awk 'BEGIN { s = \"x\"; while (length(s) < 200000000) s = s s; while (1) {} }'";
        let large = finish(sh(hog), "", 20 * second, 50).await;
        assert!(large.unwrap_err().is::<OverBudget>());
    }
}
