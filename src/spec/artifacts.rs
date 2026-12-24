// @arch module local: Publish immutable, revision-specific files beside a portable spec
use super::*;
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::DirBuilderExt};

pub(super) fn hash(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn root(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".artifacts");
    name.into()
}

// @arch node: Keep generated files inside a private directory beside the selected spec
// @arch io worktree: Creates a directory and refuses symbolic links
pub(super) fn directory(path: &Path) -> Result<()> {
    match fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            ensure!(
                path.symlink_metadata()?.is_dir(),
                "Expected a directory at {}",
                path.display()
            );
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

impl Document {
    pub(super) fn revision(&self) -> Result<String> {
        Ok(hash(serde_json::to_vec(&(
            self,
            lean::environment(&self.lean),
        ))?))
    }

    // @arch node: Publish source, obligations and evidence together before saving their spec
    // @arch io worktree: Renames a complete temporary directory beside the spec
    pub(super) fn publish(&self, path: &Path) -> Result<()> {
        let base = root(path);
        directory(&base)?;
        let dest = base.join(self.revision()?);
        let tmp = tempfile::tempdir_in(&base)?;
        let mut files = std::collections::BTreeMap::new();
        let mut put = |name: &str, bytes: &[u8]| -> Result<()> {
            fs::write(tmp.path().join(name), bytes)?;
            files.insert(name.to_owned(), hash(bytes));
            Ok(())
        };
        put("intent.md", self.spec.as_bytes())?;
        if !self.lean.is_empty() {
            put("Main.lean", self.lean.as_bytes())?;
        }
        put(
            "obligations.json",
            &serde_json::to_vec_pretty(&json!({
                "goals": self.rows(),"declarations":self.declarations(),"bindings":self.bindings,
                "progress":self.progress,"workflow":self.workflow,"workflow_current":self.workflow.as_ref().is_some_and(|w|w.snapshot==self.fingerprint()),
            }))?,
        )?;
        let manifest = json!({"revision":self.revision()?,"files":files,"environment":lean::environment(&self.lean)});
        fs::write(
            tmp.path().join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        if dest.try_exists()? {
            ensure!(
                dest.symlink_metadata()?.is_dir(),
                "Invalid artifact directory"
            );
            for file in fs::read_dir(tmp.path())? {
                let file = file?;
                let existing = dest.join(file.file_name());
                ensure!(
                    existing.symlink_metadata()?.is_file()
                        && fs::read(&existing)? == fs::read(file.path())?,
                    "Generated artifact changed at {}. Move it aside before saving.",
                    existing.display()
                );
            }
        } else {
            fs::rename(tmp.path(), dest)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn revision_files_preserve_old_source_and_review_state() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("double.spec.json");
        let mut doc = Document::parse(include_bytes!("../../examples/partial.spec.json"))?;
        let mut flow = Workflow::begin();
        flow.enter(Stage::Lean);
        flow.attach(&mut doc);
        doc.save(&path)?;
        doc.save(&path)?;
        let first = root(&path).join(doc.revision()?);
        let original = fs::read_to_string(first.join("Main.lean"))?;
        assert_eq!(original, doc.lean);
        let obligations: Value =
            serde_json::from_slice(&fs::read(first.join("obligations.json"))?)?;
        assert_eq!(obligations["goals"].as_array().unwrap().len(), 3);
        assert_eq!(
            obligations["workflow"]["stages"],
            json!(["Prepare", "Lean", "Review"])
        );
        assert!(Document::read(&path)? == doc);
        doc.lean.push_str("\n-- edit");
        doc.sync();
        doc.save(&path)?;
        assert_ne!(doc.workflow.as_ref().unwrap().snapshot, doc.fingerprint());
        assert_eq!(fs::read_to_string(first.join("Main.lean"))?, original);
        assert_eq!(
            fs::read_to_string(root(&path).join(doc.revision()?).join("Main.lean"))?,
            doc.lean
        );
        Ok(())
    }

    #[test]
    fn linked_artifact_directory_cannot_redirect_writes() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("sample.json");
        std::os::unix::fs::symlink(tmp.path(), root(&path))?;
        assert!(Document::default().save(&path).is_err());
        assert!(!path.exists());
        Ok(())
    }
}
