// @arch module local: Compile the Rust that a spec proves, and refuse to if it is not the same Rust
use super::*;
use lean::aeneas::{self, Source};
use std::{fs, time::Duration};
use tokio::process::Command;

/// The nearest package that could contain the file.
fn package(file: &Path) -> Result<PathBuf> {
    file.ancestors()
        .skip(1)
        .find(|d| d.join("Cargo.toml").is_file())
        .map(Path::to_owned)
        .with_context(|| format!("No Cargo.toml above {}", file.display()))
}

/// Does Cargo's dep-info say that this file went into the program?
fn compiled_from(info: &str, file: &Path) -> bool {
    // One rule: the program, a colon, then its sources with spaces escaped.
    let name = file.to_string_lossy().replace(' ', "\\ ");
    info.lines().any(|line| {
        line.split_once(": ").is_some_and(|(_, sources)| {
            sources.match_indices(&name).any(|(at, _)| {
                let end = at + name.len();
                (at == 0 || sources[..at].ends_with(' '))
                    && (end == sources.len() || sources[end..].starts_with(' '))
            })
        })
    })
}

/// The programs in Cargo's JSON messages.
fn programs(messages: &str) -> Vec<PathBuf> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|m| m["reason"] == "compiler-artifact")
        .filter_map(|m| m["executable"].as_str().map(PathBuf::from))
        .collect()
}

// @arch node: Build the package in release mode and find the program that contains the file
// @arch external cargo: Cargo · The Rust toolchain on the PATH, which builds the package that a proof is about
// @arch io cargo: Runs `cargo build --release --locked` and reads which sources went into the program
async fn compile(file: &Path) -> Result<PathBuf> {
    let package = package(file)?;
    let mut cmd = Command::new("cargo");
    cmd.args([
        "build",
        "--release",
        "--locked",
        "--message-format=json-render-diagnostics",
    ])
    .env("CARGO_TERM_COLOR", "never")
    .current_dir(&package);
    let (out, err, status) =
        crate::toolchain::finish(cmd, "", Duration::from_secs(3600), u64::MAX).await?;
    ensure!(status.success(), "Cargo failed\n{}", clean(err.trim()));
    let mut found = programs(&out).into_iter().filter(|program| {
        fs::read_to_string(program.with_extension("d")).is_ok_and(|info| compiled_from(&info, file))
    });
    let program = found.next().with_context(|| {
        format!(
            "{} is not part of a program in {}",
            file.display(),
            package.display()
        )
    })?;
    ensure!(
        found.next().is_none(),
        "{} is part of more than one program",
        file.display()
    );
    Ok(program)
}

// @arch node: Translate afresh, audit the theorems, then compile the same bytes and record every digest
// @arch io worktree: Reads the Rust file before and after, and copies the program beside the spec
pub(super) async fn build(
    path: &Path,
    doc: &Document,
    source: &Source,
    mut stage: impl FnMut(Stage),
) -> Result<native::Receipt> {
    let (audit, names) = export::audit(doc, false)?;
    let root = path.parent().unwrap_or(Path::new("."));
    let file = root
        .join(&source.file)
        .canonicalize()
        .with_context(|| format!("Cannot read {}", source.file))?;
    let unchanged = || -> Result<()> {
        ensure!(
            artifacts::hash(fs::read(&file)?) == source.sha256,
            "{} is not the Rust that was proved. Check the proofs again",
            source.file
        );
        Ok(())
    };
    unchanged()?;
    stage(Stage::Translate);
    aeneas::translate(&file, true).await?;
    stage(Stage::Audit);
    let report = lean::local::check(&audit).await?;
    for name in &names {
        ensure!(
            export::allowed(&report, &format!("{}.{name}", source.namespace()?)),
            "Missing or nonstandard axioms for {name}"
        );
    }
    stage(Stage::Build);
    let program = compile(&file).await?;
    let app = fs::read(&program)?;
    unchanged()?;
    let model = source.lean()?;
    native::keep(
        path,
        doc,
        names,
        &[
            ("app", &app),
            ("Main.lean", doc.lean.as_bytes()),
            ("Model.lean", model.as_bytes()),
            ("source.rs", source.rust()?.as_bytes()),
            ("audit.txt", report.as_bytes()),
        ],
        json!({"lean":aeneas::ENV,"binary_sha256":artifacts::hash(&app),
            "rust":{"file":source.file,"sha256":source.sha256,"model_sha256":artifacts::hash(&model)}}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `endo.spec.json` is Endo's spec about itself.
    #[test]
    fn endos_own_spec_is_about_the_reader_in_this_version() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let doc = Document::read(&root.join("endo.spec.json")).unwrap();
        let source = doc.rust().unwrap();
        assert_eq!(source.file, "src/spec/read.rs");
        assert_eq!(
            source.sha256,
            artifacts::hash(include_bytes!("read.rs")),
            "src/spec/read.rs changed. Open endo.spec.json, press Ctrl+D and save"
        );
        assert!(doc
            .rows()
            .iter()
            .all(|r| r.state == progress::State::Checked));
        export::audit(&doc, false).unwrap();
    }

    #[test]
    fn dep_info_has_to_name_the_whole_path() {
        let info = "/t/release/endo: /r/a\\ b/src/main.rs /r/a\\ b/src/spec/read.rs\n";
        let has = |s| compiled_from(info, Path::new(s));
        assert!(has("/r/a b/src/spec/read.rs") && has("/r/a b/src/main.rs"));
        assert!(
            !has("/src/spec/read.rs") && !has("/r/a b/src/spec/read") && !has("/t/release/endo")
        );
    }

    #[test]
    fn only_programs_are_taken_from_cargos_messages() {
        let out = r#"{"reason":"compiler-artifact","executable":null}
note
{"reason":"compiler-artifact","executable":"/t/endo"}
{"reason":"build-finished","success":true}"#;
        assert_eq!(programs(out), [PathBuf::from("/t/endo")]);
    }

    #[tokio::test]
    #[ignore = "needs Nix and builds Aeneas once"]
    async fn a_program_is_built_only_from_the_rust_that_was_proved() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::create_dir(root.join("src")).unwrap();
        let file = root.join("src/half.rs");
        let good = "pub fn half(n: u32) -> u32 {\n    n / 2\n}\n";
        fs::write(&file, good).unwrap();
        fs::write(
            root.join("src/main.rs"),
            "mod half;\nfn main() {\n    println!(\"{}\", half::half(42));\n}\n",
        )
        .unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"halve\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .unwrap();
        fs::write(
            root.join("Cargo.lock"),
            "version = 4\n\n[[package]]\nname = \"halve\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        let path = root.join("half.spec.json");
        let mut doc = Document {
            spec: "src/half.rs never fails".into(),
            ..Default::default()
        };
        doc.follow_rust(&root, &|_| {}, &mut |_| {}).await.unwrap();
        doc.progress = progress::Progress::propose(
            &doc.spec,
            r#"[{"phrase":"never fails","property":"returns","theorem":"total"}]"#,
        )
        .unwrap();
        doc.lean.push_str("\n\ntheorem total (n : U32) : half n ⦃ _ => True ⦄ := by -- @spec never fails\n  unfold half\n  step*");
        doc.sync();
        let mut stages = vec![];
        let receipt = native::build(&path, &doc, native::Target::Binary, |s| stages.push(s))
            .await
            .unwrap();
        assert_eq!(stages, [Stage::Translate, Stage::Audit, Stage::Build]);
        let out = std::process::Command::new(receipt.product(&path))
            .output()
            .unwrap();
        assert_eq!(out.stdout, b"21\n");
        receipt
            .verified_directory(&path, &doc.fingerprint())
            .unwrap();
        let build = |doc: Document| {
            let path = path.clone();
            async move {
                native::build(&path, &doc, native::Target::Binary, |_| {})
                    .await
                    .err()
                    .unwrap()
                    .to_string()
            }
        };
        assert!(native::build(&path, &doc, native::Target::C, |_| {})
            .await
            .is_err());
        fs::write(&file, format!("{good}\n")).unwrap();
        assert!(build(doc.clone())
            .await
            .contains("not the Rust that was proved"));
        fs::write(&file, good).unwrap();
        // The file is proved, but no longer part of the program.
        fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        assert!(build(doc.clone()).await.contains("not part of a program"));
    }
}
