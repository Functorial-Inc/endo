// @arch module core: Tie a spec to the Rust file its intent names, and to that file's content
use super::*;
use lean::aeneas::{self, Source};

impl Document {
    pub fn rust(&self) -> Option<Source> {
        Source::of(&self.lean)
    }

    pub fn proof_task(&self) -> Task<'static> {
        if self.rust().is_some() {
            Task::RustProof
        } else {
            Task::Proof
        }
    }

    // @arch node: What the model needs to write about the Rust: its source and its translation
    /// Adds nothing when the spec is not about Rust.
    pub fn with_rust(&self, mut data: Value) -> Result<Value> {
        if let Some(source) = self.rust() {
            data["rust"] = json!(source.rust()?);
            data["model"] = json!(source.lean()?);
        }
        Ok(data)
    }

    /// A Rust file that the intent names and that exists beside the spec.
    fn rust_mention(&self, root: &Path) -> Option<String> {
        self.spec
            .split(|c: char| c.is_whitespace() || matches!(c, '`' | '"' | '\'' | '(' | ')' | ','))
            .map(|s| s.trim_end_matches(['.', ':', ';', '?', '!']))
            .find(|s| {
                let path = Path::new(s);
                s.ends_with(".rs")
                    && path
                        .components()
                        .all(|c| matches!(c, std::path::Component::Normal(_)))
                    && root.join(path).is_file()
            })
            .map(str::to_owned)
    }

    // @arch node: Translate the Rust a spec is about, and write its digest into the Lean
    // @arch io worktree: Reads the Rust file that the spec names
    /// Changed Rust changes the first line of the Lean, which makes every earlier verdict stale.
    pub async fn follow_rust(
        &mut self,
        root: &Path,
        log: &impl Fn(String),
        stage: &mut impl FnMut(Stage),
    ) -> Result<()> {
        let old = self.rust();
        let file = match &old {
            Some(source) => source.file.clone(),
            None if self.lean.trim().is_empty() => match self.rust_mention(root) {
                Some(file) => file,
                None => return Ok(()),
            },
            None => return Ok(()),
        };
        stage(Stage::Translate);
        log(format!("Translating {file} to Lean with Aeneas"));
        let sha256 = aeneas::translate(&root.join(&file), false).await?;
        let new = Source { file, sha256 };
        match old {
            Some(old) if old == new => {}
            Some(old) => {
                log(format!(
                    "{} changed. Its proofs need another check",
                    new.file
                ));
                self.lean = self.lean.replacen(&old.line(), &new.line(), 1);
            }
            None => {
                self.lean = format!(
                    "{}\nopen Aeneas Aeneas.Std Result\nnamespace {}",
                    new.line(),
                    new.namespace()?
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_intent_names_a_file_beside_the_spec() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/read.rs"), "").unwrap();
        let named = |spec: &str| {
            Document {
                spec: spec.into(),
                ..Default::default()
            }
            .rust_mention(dir.path())
        };
        for spec in [
            "The reader in src/read.rs never crashes.",
            "`src/read.rs` never crashes",
            "Look at other.rs, then src/read.rs.",
        ] {
            assert_eq!(named(spec).as_deref(), Some("src/read.rs"), "{spec}");
        }
        assert_eq!(named("../src/read.rs and /etc/x.rs and src/none.rs"), None);
    }

    #[tokio::test]
    #[ignore = "needs Nix and builds Aeneas once"]
    async fn changed_rust_makes_an_old_verdict_stale() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("half.rs");
        std::fs::write(&file, "pub fn half(n: u32) -> u32 {\n    n / 2\n}\n").unwrap();
        let mut doc = Document {
            spec: "half.rs never fails".into(),
            ..Default::default()
        };
        let mut stages = vec![];
        doc.follow_rust(dir.path(), &|_| {}, &mut |s| stages.push(s))
            .await
            .unwrap();
        assert_eq!(stages, [Stage::Translate]);
        doc.lean.push_str("\n\ntheorem total (n : U32) : half n ⦃ _ => True ⦄ := by -- @spec never fails\n  unfold half\n  step*");
        let g = Gateway::open(false).unwrap();
        lean::check(&g, &doc.lean).await.unwrap();
        doc.progress = progress::Progress::propose(
            &doc.spec,
            r#"[{"phrase":"never fails","property":"returns","theorem":"total"}]"#,
        )
        .unwrap();
        doc.progress.record(&doc.lean, Some(true), vec![]);
        assert_eq!(doc.rows()[0].state, progress::State::Checked);

        std::fs::write(&file, "pub fn half(n: u32) -> u32 {\n    n / (n - n)\n}\n").unwrap();
        doc.follow_rust(dir.path(), &|_| {}, &mut |_| {})
            .await
            .unwrap();
        assert_eq!(doc.rows()[0].state, progress::State::Unchecked);
        let error = lean::check(&g, &doc.lean).await.unwrap_err();
        assert!(error.to_string().starts_with("Lean failed"), "{error}");
    }
}
