// @arch module core: Export an executable Lean snapshot after a fresh check of its linked theorems
use super::*;

pub(super) fn audit(doc: &Document, executable: bool) -> Result<(String, Vec<String>)> {
    // The program of a spec about Rust has its main in the Rust.
    let executable = executable && doc.rust().is_none();
    progress::validate_source(&doc.lean)?;
    ensure!(
        doc.progress.matches(&doc.spec),
        "Intent needs current properties · Ctrl+R to revisit the program and links"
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
        "No linked theorem yet · {}",
        doc.next_step()
    );
    ensure!(
        !executable
            || doc
                .declarations()
                .iter()
                .any(|d| d.kind == "def" && d.name == "main"),
        "Add an executable def main to run this program"
    );
    let mut code = format!("{}\n\n", doc.lean);
    if executable {
        code.push_str("#check main\n");
    }
    for name in &names {
        code.push_str(&format!("#print axioms {name}\n"));
    }
    Ok((code, names))
}

pub(super) fn allowed(report: &str, name: &str) -> bool {
    let prefix = format!("'{name}' ");
    // Lean breaks a long report into lines that start with a space.
    report.replace("\n ", " ").lines().any(|line| {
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
    let bytes = read_file(input)?;
    let doc = Document::parse(&bytes)?;
    ensure!(
        doc.rust().is_none(),
        "This spec is about Rust. Use --build, which compiles the Rust it proves"
    );
    let (code, names) = audit(&doc, true)?;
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
        read_file(input)? == bytes,
        "Spec changed during verification"
    );
    tmp.persist_noclobber(path)
        .with_context(|| format!("Cannot create {}", path.display()))?;
    eprintln!(
        "Lean checked {} · {} · {} proposals still open",
        lean::environment(&doc.lean),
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
        let (_, names) = audit(&doc, true).unwrap();
        assert_eq!(names.len(), 2);
        assert!(allowed(
            "'double' depends on axioms: [propext, Quot.sound, Classical.choice]",
            "double"
        ));
        assert!(allowed(
            "info: 'read.double' depends on axioms: [propext,\n Classical.choice,\n Quot.sound]",
            "read.double"
        ));
        assert!(!allowed(
            "'double' depends on axioms: [propext,\n sorryAx]",
            "double"
        ));
        assert!(!allowed("'double' depends on axioms: [sorryAx]", "double"));
        assert!(!allowed("'other' does not depend on any axioms", "double"));
        doc.spec.push('!');
        assert!(audit(&doc, true).is_err());
        doc.spec.pop();
        doc.lean = doc.lean.replace("def main", "def demo");
        assert!(audit(&doc, true).is_err());
    }
}
