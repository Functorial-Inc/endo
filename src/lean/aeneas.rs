// @arch module local: Translate one Rust file to Lean with Aeneas, and check Lean that is about it
//! A spec about Rust starts with `import Model -- @rust FILE sha256:…`. The file is translated once
//! per content. The digest is part of the Lean, so evidence about older Rust never counts for newer.
use super::local;
use crate::{auth::clean, toolchain};
use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::process::Command;

/// The commit of Aeneas, its Lean library and Charon. `proofs/lakefile.toml` names the same one.
const REV: &str = "bdd300bddcc9704c6c46273d38478ed30af1c5f3";
/// What evidence about Rust is labelled with.
pub const ENV: &str = "aeneas-bdd300bddcc9-v4.36.0";
const TOOLCHAIN: &str = include_str!("../../proofs/lean-toolchain");
const MANIFEST: &str = include_str!("../../proofs/lake-manifest.json");
/// Proofs about translated code are larger than the ones `lean::local` checks.
const TIMEOUT: Duration = Duration::from_secs(600);
const MARK: &str = "import Model -- @rust ";

// @arch node: The Rust file a spec is about, and the content its proofs are about
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// Relative to the spec.
    pub file: String,
    pub sha256: String,
}

impl Source {
    // @arch node: Read the first line of a spec's Lean
    pub fn of(lean: &str) -> Option<Self> {
        let line = lean.lines().next()?.strip_prefix(MARK)?;
        let (file, digest) = line.trim_end().rsplit_once(" sha256:")?;
        (digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())).then(|| Self {
            file: file.to_owned(),
            sha256: digest.to_owned(),
        })
    }

    pub fn line(&self) -> String {
        format!("{MARK}{} sha256:{}", self.file, self.sha256)
    }

    // @arch node: The crate name Charon sees, which is the Lean namespace of the translation
    pub fn namespace(&self) -> Result<String> {
        namespace(Path::new(&self.file))
    }

    fn model(&self) -> Result<PathBuf> {
        Ok(models()?.join(format!("{}-{}", self.namespace()?, self.sha256)))
    }

    // @arch node: The Lean that Aeneas wrote for this content
    pub fn lean(&self) -> Result<String> {
        self.read("Model.lean")
    }

    // @arch node: The Rust that was translated, which the file beside the spec may no longer hold
    pub fn rust(&self) -> Result<String> {
        self.read("source.rs")
    }

    // @arch node: Open one file of a translation, or say how to make it
    // @arch io dot-endo: Reads a translation in aeneas/
    fn read(&self, name: &str) -> Result<String> {
        fs::read_to_string(self.model()?.join(name)).with_context(|| {
            format!(
                "{} has not been translated on this machine. Refine or build the spec beside it",
                self.file
            )
        })
    }
}

fn namespace(file: &Path) -> Result<String> {
    let name = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .replace('-', "_");
    ensure!(
        file.extension().is_some_and(|e| e == "rs")
            && name.starts_with(|c: char| c.is_ascii_lowercase())
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
        "Cannot name a Lean module after {}",
        file.display()
    );
    Ok(name)
}

fn home() -> Result<PathBuf> {
    match std::env::var_os("ENDO_AENEAS") {
        Some(dir) => Ok(dir.into()),
        None => Ok(toolchain::home()?.join("aeneas").join(&REV[..12])),
    }
}

fn models() -> Result<PathBuf> {
    Ok(home()?.join("models"))
}

// @arch node: Fetch Aeneas and its Lean library once
// @arch external aeneas: Charon and Aeneas · github.com/AeneasVerif, built by Nix at a pinned commit
// @arch io aeneas: Nix builds the programs, and Lake builds the Lean library
// @arch io dot-endo: Creates aeneas/ with a Lake project that requires the library
async fn prepare() -> Result<PathBuf> {
    let dir = home()?;
    let ready = || dir.join(".ready").is_file();
    if ready() {
        return Ok(dir);
    }
    fs::create_dir_all(&dir)?;
    let _quiet = local::Quiet;
    let _lock = local::lock("aeneas.lock").await?;
    if ready() {
        return Ok(dir);
    }
    if !dir.join(".lake/packages/mathlib").is_dir() {
        local::room(&dir)?;
    }
    toolchain::say("Aeneas setup · building Charon and Aeneas with Nix");
    toolchain::build(
        &format!("github:AeneasVerif/aeneas/{REV}"),
        &dir.join("tools"),
    )
    .await?;
    fs::write(dir.join("lean-toolchain"), TOOLCHAIN)?;
    fs::write(dir.join("lake-manifest.json"), MANIFEST)?;
    fs::write(
        dir.join("lakefile.toml"),
        format!(
            "name = \"endo_aeneas\"\ndefaultTargets = []\n\n[[require]]\nname = \"aeneas\"\n\
             git = \"https://github.com/AeneasVerif/aeneas\"\nrev = \"{REV}\"\nsubDir = \"backends/lean\"\n"
        ),
    )?;
    toolchain::say("Aeneas setup · fetching Mathlib and building the Lean library");
    let mut cmd = local::lake(&dir).await?;
    cmd.env("MATHLIB_NO_CACHE_ON_UPDATE", "1")
        .args(["sh", "-c", SETUP]);
    let (out, err, status) =
        toolchain::finish(cmd, "", Duration::from_secs(3600), u64::MAX).await?;
    ensure!(
        status.success(),
        "Could not set up Aeneas on this machine. Trying again resumes it.\n{}\n{}",
        clean(out.trim()),
        clean(err.trim())
    );
    fs::write(dir.join(".ready"), "")?;
    Ok(dir)
}

const SETUP: &str = "set -e
[ -d .lake/packages/mathlib/.lake/build ] || lake exe cache get
lake build aeneas/Aeneas
echo 'import Aeneas' > Check.lean
lake env lean Check.lean
rm Check.lean";

async fn succeed(cmd: Command, what: &str) -> Result<()> {
    let (out, err, status) = toolchain::finish(cmd, "", TIMEOUT, u64::MAX).await?;
    ensure!(
        status.success(),
        "{what}\n{}",
        clean(format!("{}\n{}", out.trim(), err.trim()).trim())
    );
    Ok(())
}

// @arch node: Turn one dependency-free Rust file into a compiled Lean module, once per content
// @arch io worktree: Reads the Rust file
// @arch io aeneas: Charon compiles a private copy, and Aeneas writes Lean
// @arch io lean-tools: Compiles the translation to a module that proofs import
/// With `fresh`, translate again and fail if the result differs from the saved one.
pub async fn translate(path: &Path, fresh: bool) -> Result<String> {
    let name = namespace(path)?;
    let rust = fs::read(path).with_context(|| format!("Cannot read {}", path.display()))?;
    // Charon must see the code that a release build compiles.
    let text = String::from_utf8_lossy(&rust);
    ensure!(
        !text
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|w| w == "cfg" || w == "cfg_attr"),
        "{} uses conditional compilation, so a proof could be about other code than the program runs",
        path.display()
    );
    let source = Source {
        file: path.display().to_string(),
        sha256: format!("{:x}", Sha256::digest(&rust)),
    };
    let dest = source.model()?;
    let known = dest.join("Model.olean").is_file();
    if known && !fresh {
        return Ok(source.sha256);
    }
    let home = prepare().await?;
    let models = models()?;
    fs::create_dir_all(&models)?;
    let work = tempfile::tempdir_in(&models)?;
    let dir = work.path();
    // A copy, so that the file cannot change between hashing and translation.
    let krate = dir.join("crate");
    fs::create_dir(&krate)?;
    fs::write(krate.join("lib.rs"), &rust)?;
    fs::write(
        krate.join("Cargo.toml"),
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
             [lib]\npath = \"lib.rs\"\n\n[workspace]\n"
        ),
    )?;
    let bin = home.join("tools/bin");
    let mut charon = Command::new(bin.join("charon"));
    charon
        .args(["cargo", "--preset=aeneas", "--dest-file"])
        .arg(dir.join("crate.llbc"))
        .current_dir(&krate)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .env("CARGO_TERM_COLOR", "never");
    let failed = |tool: &str| format!("{tool} cannot translate {}", path.display());
    succeed(charon, &failed("Charon")).await?;
    let mut aeneas = Command::new(bin.join("aeneas"));
    aeneas
        .args(["-backend", "lean", "-no-progress-bar", "crate.llbc"])
        .current_dir(dir);
    succeed(aeneas, &failed("Aeneas")).await?;
    let written = fs::read_dir(dir)?
        .filter_map(|e| Some(e.ok()?.path()))
        .find(|p| p.extension().is_some_and(|e| e == "lean"))
        .context("Aeneas wrote no Lean file")?;
    let model = fs::read(&written)?;
    if known {
        ensure!(
            fs::read(dest.join("Model.lean"))? == model,
            "The saved translation of {} differs from a new one. Delete {}",
            path.display(),
            dest.display()
        );
        return Ok(source.sha256);
    }
    let out = dir.join("out");
    fs::create_dir(&out)?;
    fs::write(out.join("Model.lean"), &model)?;
    fs::write(out.join("source.rs"), &rust)?;
    let mut lean = local::lake(&home).await?;
    lean.args(["lake", "env", "lean", "-R"])
        .arg(&out)
        .arg("-o")
        .arg(out.join("Model.olean"))
        .arg("-i")
        .arg(out.join("Model.ilean"))
        .arg(out.join("Model.lean"));
    succeed(lean, "Lean rejects the translation").await?;
    if let Err(e) = fs::rename(&out, &dest) {
        // Another Endo may have finished first.
        ensure!(dest.join("Model.olean").is_file(), e);
    }
    Ok(source.sha256)
}

// @arch node: Start Lean on a file that imports a translation
/// The caller adds Lean's options and the file.
async fn command(source: &Source) -> Result<Command> {
    source.lean()?;
    let home = prepare().await?;
    let mut cmd = local::lake(&home).await?;
    cmd.args([
        "lake",
        "env",
        "sh",
        "-c",
        "LEAN_PATH=\"$LEAN_PATH:$1\" && export LEAN_PATH && shift && exec lean \"$@\"",
        "sh",
    ])
    .arg(source.model()?);
    Ok(cmd)
}

// @arch node: Lean's own JSON for a file about Rust, as the native build reads it
// @arch io lean-tools: Writes the file to a temporary folder and starts Lean there
pub async fn json(source: &Source, code: &str) -> Result<(String, String, bool)> {
    let scratch = tempfile::tempdir()?;
    let file = scratch.path().join("Main.lean");
    // One line, as in `lean::local`, so that positions are translated the same way.
    fs::write(&file, format!("import Aeneas\n{code}"))?;
    let mut cmd = command(source).await?;
    cmd.arg("--json").arg(&file);
    let (out, err, status) = local::finish(cmd, "", TIMEOUT).await?;
    Ok((out, err, status.success()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_line_names_the_file_and_its_content() {
        let source = Source {
            file: "src/a file.rs".into(),
            sha256: "0a".repeat(32),
        };
        let lean = format!("{}\nopen Aeneas", source.line());
        assert_eq!(Source::of(&lean).unwrap(), source);
        for bad in ["", "import Model", "\nimport Model -- @rust a.rs sha256:00"] {
            assert_eq!(Source::of(bad), None);
        }
        assert_eq!(namespace(Path::new("src/spec/read.rs")).unwrap(), "read");
        assert_eq!(namespace(Path::new("two-words.rs")).unwrap(), "two_words");
        for bad in ["read.lean", "9.rs", "../..", "é.rs"] {
            assert!(namespace(Path::new(bad)).is_err());
        }
    }

    #[test]
    fn the_library_is_the_one_that_proofs_check_uses() {
        let lakefile = include_str!("../../proofs/lakefile.toml");
        assert!(lakefile.contains(&format!("rev = \"{REV}\"")) && MANIFEST.contains(REV));
        assert_eq!(
            ENV,
            format!(
                "aeneas-{}-{}",
                &REV[..12],
                TOOLCHAIN.trim().split(':').nth(1).unwrap()
            )
        );
    }
}
