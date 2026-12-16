// @arch module local: Lower audited Lean definitions to runtime C and optionally link a host executable
use super::*;
use std::{fs, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) enum Target {
    C,
    Binary,
}

// @arch node: Connect a build directory to the declarations Lean audited
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Receipt {
    pub directory: String,
    pub linked_theorems: Vec<String>,
    pub binary: bool,
    pub manifest_sha256: String,
}
impl Receipt {
    // @arch node: Check the saved manifest and executable against the selected revision before launch
    // @arch io worktree: Reads the manifest and hashes the linked app in its build directory
    pub fn verified_directory(&self, path: &Path, snapshot: &str) -> Result<PathBuf> {
        ensure!(
            self.binary && Path::new(&self.directory).file_name() == Some(self.directory.as_ref()),
            "Invalid binary receipt"
        );
        let app = self.product(path);
        let dir = app.parent().unwrap();
        let bytes = fs::read(dir.join("manifest.json")).context("Cannot read build manifest")?;
        ensure!(
            artifacts::hash(&bytes) == self.manifest_sha256,
            "Build manifest changed"
        );
        let manifest: Value = serde_json::from_slice(&bytes)?;
        ensure!(
            manifest["snapshot"] == snapshot,
            "Build belongs to another revision"
        );
        ensure!(
            app.symlink_metadata()?.is_file()
                && manifest["binary_sha256"] == artifacts::hash(fs::read(&app)?),
            "Built executable changed"
        );
        Ok(dir.to_owned())
    }

    pub fn product(&self, path: &Path) -> PathBuf {
        artifacts::root(path)
            .join("builds")
            .join(&self.directory)
            .join(if self.binary { "app" } else { "Main.c" })
    }
}

// Older saved workflows contain the entire Lean JSON stream, including axiom reports.
pub(super) fn diagnostic(report: &str) -> Option<String> {
    let mut errors = Vec::new();
    for line in report.lines().filter(|s| s.trim_start().starts_with('{')) {
        let Ok(msg) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if msg["severity"] == "error" {
            errors.push(format!(
                "L{}:{} · {}",
                msg["pos"]["line"],
                msg["pos"]["column"],
                clean(msg["data"].as_str()?)
            ));
        }
    }
    (!errors.is_empty()).then(|| format!("Local Lean failed\n{}", errors.join("\n")))
}

// @arch node: Bound the local compiler job and keep failures visible
// @arch external lean-tools: Lean toolchain · Local Lean compiler and leanc
// @arch io lean-tools: Invokes Lean or leanc in a fresh directory and reads diagnostics
async fn invoke(dir: &Path, tool: &str, args: &[&str]) -> Result<String> {
    let output = tokio::time::timeout(
        Duration::from_secs(180),
        tokio::process::Command::new(tool)
            .current_dir(dir)
            .args(args)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .context("Local Lean build timed out")?
    .with_context(|| format!("Cannot start {tool}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() && args.contains(&"--json") {
        if let Some(message) = diagnostic(&stdout) {
            anyhow::bail!("{message}")
        }
    }
    ensure!(
        output.status.success(),
        "{tool} failed\n{}\n{}",
        clean(&stdout),
        clean(&String::from_utf8_lossy(&output.stderr))
    );
    Ok(stdout.into_owned())
}

fn audit_report(report: &str, names: &[String]) -> Result<()> {
    let mut reports = Vec::new();
    for line in report.lines().filter(|l| !l.is_empty()) {
        let msg: Value = serde_json::from_str(line).context("Invalid Lean diagnostic")?;
        let body = msg["data"].as_str().unwrap_or_default();
        ensure!(
            msg["severity"] != "error" && !body.contains("declaration uses `sorry`"),
            "{}",
            clean(body)
        );
        if msg["severity"] == "information" {
            reports.push(body.to_owned());
        }
    }
    for name in names {
        ensure!(
            reports.iter().any(|s| export::allowed(s, name)),
            "Missing or nonstandard axioms for {name}"
        );
    }
    Ok(())
}

// @arch node: Check a reviewed snapshot, lower it to C and record the source and output digests
// @arch io worktree: Writes only in a private build directory beside the spec and temporary compiler scratch space
// @arch io lean-tools: Checks linked theorems before compiling the executable without running it
pub(super) async fn build(
    path: &Path,
    doc: &Document,
    target: Target,
    mut stage: impl FnMut(Stage),
) -> Result<Receipt> {
    stage(Stage::Audit);
    let (audit, names) = export::audit(doc, target == Target::Binary)?;
    let scratch = tempfile::tempdir()?;
    let dir = scratch.path();
    let version = invoke(dir, "lean", &["--version"]).await?;
    fs::write(dir.join("Main.lean"), audit)?;
    let report = invoke(dir, "lean", &["--json", "Main.lean"]).await?;
    audit_report(&report, &names)?;
    stage(Stage::Lower);
    fs::write(dir.join("Main.lean"), &doc.lean)?;
    invoke(dir, "lean", &["-c", "Main.c", "Main.lean"]).await?;
    let c = fs::read(dir.join("Main.c"))?;
    let binary = if target == Target::Binary {
        stage(Stage::Build);
        invoke(dir, "leanc", &["-O2", "-o", "app", "Main.c"]).await?;
        Some(artifacts::hash(fs::read(dir.join("app"))?))
    } else {
        None
    };
    let base = artifacts::root(path);
    artifacts::directory(&base)?;
    let builds = base.join("builds");
    artifacts::directory(&builds)?;
    let tmp = tempfile::Builder::new()
        .prefix("native-")
        .tempdir_in(&builds)?;
    let out = tmp.path();
    if binary.is_some() {
        fs::copy(dir.join("app"), out.join("app"))?;
    }
    fs::write(out.join("Main.lean"), &doc.lean)?;
    fs::write(out.join("Main.c"), &c)?;
    fs::write(out.join("audit.jsonl"), report)?;
    let open: Vec<_> = doc
        .progress
        .goals
        .iter()
        .filter(|g| !names.contains(&g.theorem))
        .collect();
    let receipt = json!({"lean":version.trim(),"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "source_sha256":artifacts::hash(&doc.lean),"c_sha256":artifacts::hash(&c),"binary_sha256":binary,"snapshot":doc.fingerprint(),
        "intent":doc.spec,"linked_theorems":names,"open":open,"obligations":doc.progress.goals});
    let manifest = serde_json::to_vec_pretty(&receipt)?;
    fs::write(out.join("manifest.json"), &manifest)?;
    doc.publish(path)?;
    let directory = tmp
        .keep()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    Ok(Receipt {
        directory,
        linked_theorems: names,
        binary: binary.is_some(),
        manifest_sha256: artifacts::hash(manifest),
    })
}

// @arch node: Compile the saved revision and report any concurrent edits
// @arch io worktree: Checks that the saved spec still matches the build input
pub(super) async fn run(path: &Path, target: Target) -> Result<()> {
    let bytes = fs::read(path)?;
    let mut doc = Document::parse(&bytes)?;
    doc.sync();
    let receipt = build(path, &doc, target, |stage| {
        eprintln!("{stage:?} · local Lean")
    })
    .await?;
    let app = receipt.product(path);
    eprintln!(
        "{} linked theorems audited · {} proposals open",
        receipt.linked_theorems.len(),
        doc.progress.goals.len() - receipt.linked_theorems.len()
    );
    ensure!(
        fs::read(path)? == bytes,
        "Spec changed during build. Previous snapshot at {}",
        app.display()
    );
    println!("{}", app.display());
    Ok(())
}
