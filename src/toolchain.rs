// @arch module local: Bootstrap private checker tools without installing a system profile
use anyhow::{bail, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
};
use tokio::process::Command;

pub fn hash(b: impl AsRef<[u8]>) -> String {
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
const CBMC: Binary = Binary {
    nar: "04bf4crnpsq21bd94p350ak9zn1f86yaycdnsq6djz48k2icfwb5",
    archive: "1339f83441cb49fcf8d93e2dbda1a4a9cf5afdc614295fff2e98d391deaeceb3",
    start: 5595216,
    len: 12957488,
    digest: "a33a27f346bf0aa3d12dd538143c75f75ebeddfa9133542be02250c753d48a19",
};
const ZIG: &str = "3cc2bab367e185cdfb27501c4b30b1b0653c28d9f73df8dc91488e66ece5fa6b";

// @arch node: Authenticate the compressed archive before decoding
// @arch external packages: Binary caches · cache.nixos.org and ziglang.org
// @arch io packages: Downloads pinned archives without gateway credentials
async fn download(url: String, digest: &str) -> Result<Vec<u8>> {
    eprintln!("Endo · fetching {url} into the private tool cache");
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

// @arch node: Unpack the Apple Silicon compiler with its own headers
// @arch io dot-endo: Publishes a complete Zig directory in one rename
// @arch io worktree: Runs the system tar in a private directory
async fn zig(root: &Path) -> Result<PathBuf> {
    let dir = root.join(ZIG);
    let exe = dir.join("zig");
    if !exe.try_exists()? {
        let data = download(
            "https://ziglang.org/download/0.15.2/zig-aarch64-macos-0.15.2.tar.xz".into(),
            ZIG,
        )
        .await?;
        let temp = tempfile::tempdir_in(root)?;
        fs::write(temp.path().join("tool.tar.xz"), data)?;
        ensure!(
            Command::new("/usr/bin/tar")
                .env_clear()
                .current_dir(temp.path())
                .args(["-xf", "tool.tar.xz"])
                .kill_on_drop(true)
                .status()
                .await?
                .success(),
            "compiler extraction failed"
        );
        if let Err(e) = fs::rename(temp.path().join("zig-aarch64-macos-0.15.2"), &dir) {
            if !exe.exists() {
                return Err(e.into());
            }
        }
    }
    ensure!(
        hash(fs::read(&exe)?) == "c65cd34917923f575448cc0603dd7c2326da0af0e5c323043d090662dcdf351c",
        "corrupt compiler"
    );
    Ok(exe)
}

pub enum Tools {
    Linux(PathBuf, PathBuf),
    Mac(PathBuf, PathBuf),
}
// @arch node: Select a private Linux chroot store or relocatable Darwin binaries
// @arch io dot-endo: Creates local tools and store directories
pub async fn prepare() -> Result<Tools> {
    let home = std::env::home_dir()
        .context("no home directory")?
        .join(".endo");
    let dir = home.join("tools");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", arch @ ("x86_64" | "aarch64")) => {
            let binary = if arch == "x86_64" { &X64 } else { &ARM };
            let root = home.join("root");
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&root)?;
            Ok(Tools::Linux(binary.get(&dir, "nix").await?, root))
        }
        ("macos", "aarch64") => Ok(Tools::Mac(CBMC.get(&dir, "cbmc").await?, zig(&dir).await?)),
        _ => bail!("no private checker toolchain for this platform"),
    }
}
const PKGS: &str = "github:NixOS/nixpkgs/898d20eb25585b8c1943adfe41b3da52a14f4575";
// @arch node: Pin the registry source and keep Nix state beneath the private root
// @arch io packages: Starts the embedded Linux Nix client
fn shell(nix: &Path, root: &Path, packages: &[&str]) -> Command {
    let mut c = Command::new(nix);
    c.env_clear()
        .env("HOME", root)
        .env("PATH", "/usr/bin:/bin")
        .env("NIX_CONFIG", "accept-flake-config = false\nmax-jobs = 0")
        .args([
            "--extra-experimental-features",
            "nix-command flakes",
            "--store",
        ])
        .arg(root)
        .args(["shell", "--no-write-lock-file"])
        .args(packages.iter().map(|p| format!("{PKGS}#{p}")))
        .arg("--command");
    c
}

// @arch node: Run an explicitly requested package in the user store
// @arch io packages: Static Nix fetches signed closures for pinned nixpkgs
// @arch io dot-endo: Nix maps the private store for this command on Linux
pub async fn package(package: String, args: Vec<String>) -> Result<()> {
    ensure!(
        cfg!(target_os = "linux"),
        "Nix chroot stores require Linux with user and mount namespaces"
    );
    ensure!(
        !package.is_empty()
            && package
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c)),
        "expected a nixpkgs attribute"
    );
    let Tools::Linux(nix, root) = prepare().await? else {
        unreachable!()
    };
    let mut cmd = shell(&nix, &root, &[&package]);
    if args.is_empty() {
        cmd.arg(&package);
    } else {
        cmd.args(args);
    }
    ensure!(
        cmd.status().await?.success(),
        "package failed (Linux must enable user and mount namespaces)"
    );
    Ok(())
}

impl Tools {
    pub fn identity(&self) -> serde_json::Value {
        match self {
            Self::Linux(nix, _) => {
                serde_json::json!({"nix":"2.35.6","nixpkgs":PKGS,"nix_digest":nix.parent().and_then(Path::file_name).and_then(|s|s.to_str())})
            }
            Self::Mac(..) => {
                serde_json::json!({"cbmc":"6.11.0","cbmc_digest":CBMC.digest,"zig_archive":ZIG,"sandbox":hash(include_str!("checker.sb"))})
            }
        }
    }
    pub fn compiler(&self) -> &str {
        match self {
            Self::Linux(..) => "gcc",
            Self::Mac(..) => "zig cc (Clang) 0.15.2",
        }
    }
    // @arch node: Keep the C worker outside the user environment
    // @arch io bounded: Configures bubblewrap or the macOS sandbox
    pub fn command(&self, tool: &str, work: &Path) -> Command {
        let mut c = match self {
            Self::Linux(nix, root) => {
                let mut c = shell(nix, root, &["gcc", "clang", "cbmc", "bubblewrap"]);
                c.args([
                    "bwrap",
                    "--unshare-all",
                    "--die-with-parent",
                    "--ro-bind",
                    "/nix/store",
                    "/nix/store",
                    "--dev",
                    "/dev",
                    "--proc",
                    "/proc",
                    "--bind",
                ])
                .arg(work)
                .args(["/tmp", "--chdir", "/tmp", "--setenv", "HOME", "/tmp", tool]);
                c
            }
            Self::Mac(cbmc, zig) => {
                let mut c = Command::new("/usr/bin/sandbox-exec");
                c.env_clear()
                    .env("PATH", "/usr/bin:/bin")
                    .env("HOME", work)
                    .env("TMPDIR", work)
                    .env("ZIG_GLOBAL_CACHE_DIR", work.join("cache"))
                    .arg("-D")
                    .arg(format!("WORK={}", work.display()))
                    .arg("-D")
                    .arg(format!(
                        "TOOLS={}",
                        zig.parent().unwrap().parent().unwrap().display()
                    ))
                    .args(["-p", include_str!("checker.sb")]);
                if tool == "cbmc" {
                    c.arg(cbmc);
                } else {
                    c.env("ZIG_LIB_DIR", zig.parent().unwrap().join("lib"))
                        .arg(zig)
                        .args([
                            "clang",
                            "-target",
                            "arm64-apple-macos13",
                            "-nostdinc",
                            "-isystem",
                        ])
                        .arg(zig.parent().unwrap().join("lib/include"))
                        .arg("-isystem")
                        .arg(zig.parent().unwrap().join("lib/libc/include/any-macos-any"));
                }
                c
            }
        };
        c.current_dir(work).kill_on_drop(true);
        c
    }
}
