// @arch module local: Bootstrap a private Nix store without installing a system profile
use anyhow::{bail, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
};
use tokio::process::Command;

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

// @arch node: Install the pinned Nix client and create the private chroot store
// @arch io dot-endo: Creates local tools and store directories
async fn prepare() -> Result<(PathBuf, PathBuf)> {
    let binary = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => &X64,
        ("linux", "aarch64") => &ARM,
        _ => bail!("the private Nix store requires Linux on x86-64 or arm64"),
    };
    let home = std::env::home_dir()
        .context("no home directory")?
        .join(".endo");
    let (dir, root) = (home.join("tools"), home.join("root"));
    for d in [&dir, &root] {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(d)?;
    }
    Ok((binary.get(&dir, "nix").await?, root))
}
const PKGS: &str = "github:NixOS/nixpkgs/898d20eb25585b8c1943adfe41b3da52a14f4575";
// @arch node: Pin the registry source and keep Nix state beneath the private root
// @arch io packages: Starts the embedded Linux Nix client
fn shell(nix: &Path, root: &Path, package: &str) -> Command {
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
        .arg(format!("{PKGS}#{package}"))
        .arg("--command");
    c
}

// @arch node: Run an explicitly requested package in the user store
// @arch io packages: Static Nix fetches signed closures for pinned nixpkgs
// @arch io dot-endo: Nix maps the private store for this command on Linux
pub async fn package(package: String, args: Vec<String>) -> Result<()> {
    ensure!(
        !package.is_empty()
            && package
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c)),
        "expected a nixpkgs attribute"
    );
    let (nix, root) = prepare().await?;
    let mut cmd = shell(&nix, &root, &package);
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
