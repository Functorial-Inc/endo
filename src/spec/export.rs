// @arch module core: Export an executable Lean snapshot after a fresh check of its linked theorems
use super::*;

fn audit(doc: &Document) -> Result<(String, Vec<String>)> {
    progress::validate_source(&doc.lean)?;
    ensure!(
        doc.progress.matches(&doc.spec),
        "Refine the current intent with Ctrl+R before exporting"
    );
    let names: Vec<_> = doc
        .rows()
        .into_iter()
        .filter(|r| {
            matches!(
                r.state,
                progress::State::Checked | progress::State::Unchecked | progress::State::Subset
            )
        })
        .map(|r| r.goal.theorem.clone())
        .collect();
    ensure!(
        !names.is_empty(),
        "Link a named theorem to a proposed property before exporting"
    );
    ensure!(
        doc.declarations()
            .iter()
            .any(|d| d.kind == "def" && d.name == "main"),
        "Add def main : IO Unit to run this program"
    );
    let mut code = format!("{}\n\n#check (main : IO Unit)\n", doc.lean);
    for name in &names {
        code.push_str(&format!("#print axioms {name}\n"));
    }
    Ok((code, names))
}

fn allowed(report: &str, name: &str) -> bool {
    let prefix = format!("'{name}' ");
    report.lines().any(|line| {
        let Some((_, body)) = line.split_once(&prefix) else {
            return false;
        };
        if body.trim() == "does not depend on any axioms" {
            return true;
        }
        let Some(list) = body
            .trim()
            .strip_prefix("depends on axioms: [")
            .and_then(|s| s.strip_suffix(']'))
        else {
            return false;
        };
        list.split(',')
            .all(|s| matches!(s.trim(), "propext" | "Quot.sound" | "Classical.choice"))
    })
}

// @arch node: Recheck the exact source and audit assumptions before creating a new Lean file
// @arch io worktree: Reads one saved spec and writes its Lean bytes without overwriting an existing file
pub(super) async fn run(input: &Path, path: &Path) -> Result<()> {
    let bytes = std::fs::read(input)?;
    let doc = Document::parse(&bytes)?;
    let (code, names) = audit(&doc)?;
    let gateway = Gateway::open(false)?;
    lean::check(&gateway, &doc.lean).await?;
    let report = lean::check(&gateway, &code).await?;
    for name in &names {
        ensure!(
            allowed(&report, name),
            "Missing or nonstandard axioms report for {name}: {report}"
        );
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("invalid output path")?)?;
    tmp.write_all(doc.lean.as_bytes())?;
    tmp.as_file().sync_all()?;
    ensure!(
        std::fs::read(input)? == bytes,
        "Spec changed during verification"
    );
    tmp.persist_noclobber(path)
        .with_context(|| format!("Cannot create {}", path.display()))?;
    eprintln!(
        "Lean checked {} · {} · {} proposals still open",
        lean::env_key(None),
        names.join(", "),
        doc.progress.goals.len() - names.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audit_requires_current_intent_main_and_standard_axioms() {
        let mut doc = Document::parse(include_bytes!("../../examples/partial.spec.json")).unwrap();
        let (_, names) = audit(&doc).unwrap();
        assert_eq!(names.len(), 2);
        assert!(allowed(
            "'double' depends on axioms: [propext, Quot.sound, Classical.choice]",
            "double"
        ));
        assert!(!allowed("'double' depends on axioms: [sorryAx]", "double"));
        assert!(!allowed("'other' does not depend on any axioms", "double"));
        doc.spec.push('!');
        assert!(audit(&doc).is_err());
        doc.spec.pop();
        doc.lean = doc.lean.replace("def main", "def demo");
        assert!(audit(&doc).is_err());
    }
}
