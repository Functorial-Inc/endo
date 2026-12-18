//! Keep docs/architecture and docs/architecture.html in step with the code.
//!
//! `// @arch` comments → docs/architecture/**/*.md → docs/architecture.html.
//! AGENTS.md describes the annotations and when to run this.
mod code;
mod html;
mod notes;
mod pages;
mod site;
mod source;
mod tui;

use anyhow::{bail, Context, Result};
use clap::Parser;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DOCS: &str = "docs/architecture";
const OUTPUT: &str = "docs/architecture.html";

#[derive(Parser)]
#[command(about = "Compile the // @arch annotations into docs/architecture")]
struct Args {
    /// Change nothing. Fail if the annotations, pages or HTML disagree with the code
    #[arg(long)]
    check: bool,
    /// Also write this version's documentation for endo.sh into a folder
    #[arg(long, value_name = "DIR")]
    site: Option<PathBuf>,
}

/// Files under `dir` with this extension, relative to `root` and sorted.
fn walk(root: &Path, dir: &str, ext: &str, out: &mut Vec<String>) -> Result<()> {
    let Ok(read) = std::fs::read_dir(root.join(dir)) else {
        return Ok(());
    };
    for entry in read {
        let entry = entry?;
        let path = format!("{dir}/{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            walk(root, &path, ext, out)?;
        } else if path.ends_with(ext) {
            out.push(path);
        }
    }
    out.sort();
    Ok(())
}

fn fail(errors: &[String]) -> Result<()> {
    if errors.is_empty() {
        return Ok(());
    }
    for e in errors {
        eprintln!("{e}");
    }
    bail!(
        "{} problems. AGENTS.md describes the annotations.",
        errors.len()
    );
}

fn main() -> Result<()> {
    let args = Args::parse();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    walk(&root, "src", ".rs", &mut paths)?;
    let src = source::Source::load(&root, &paths)?;
    let notes = notes::Notes::read(&src);
    fail(&notes.errors)?;

    let mut found = Vec::new();
    walk(&root, DOCS, ".md", &mut found)?;
    let mut old: BTreeMap<String, String> = BTreeMap::new();
    for path in found {
        let text = std::fs::read_to_string(root.join(&path))?;
        old.insert(path[DOCS.len() + 1..].to_owned(), text);
    }
    let mut errors = Vec::new();
    let mut pages = Vec::new();
    for page in pages::all(&src, &notes) {
        match pages::merge(&page, old.remove(&page.path).as_deref()) {
            Ok(text) => pages.push((page.path, text)),
            Err(e) => errors.push(e),
        }
    }
    for (path, text) in old {
        if text.contains("<!-- arch:begin") {
            errors.push(format!(
                "{DOCS}/{path}: no annotation produces this page. Delete it, or restore its annotations"
            ));
        } else {
            pages.push((path, text));
        }
    }
    let mut html = html::Html::new(&src, &notes, &pages);
    let built = html.build();
    errors.append(&mut html.errors);
    // Built every time, so a broken link is found before a release needs the site.
    let (site, mut broken) = site::build(&root, &src, &notes, &pages)?;
    errors.append(&mut broken);
    fail(&errors)?;

    let mut stale = Vec::new();
    let outputs = pages
        .iter()
        .map(|(path, text)| (format!("{DOCS}/{path}"), text))
        .chain([(OUTPUT.to_owned(), &built)]);
    for (path, text) in outputs {
        let file = root.join(&path);
        if std::fs::read_to_string(&file).is_ok_and(|s| s == *text) {
            continue;
        }
        if !args.check {
            std::fs::create_dir_all(file.parent().context("missing folder")?)?;
            std::fs::write(&file, text)?;
        }
        stale.push(path);
    }
    if args.check && !stale.is_empty() {
        for path in &stale {
            eprintln!("{path} is out of date");
        }
        bail!("run `cargo run --example architecture`");
    }
    if let Some(dir) = &args.site {
        std::fs::create_dir_all(dir)?;
        for (name, html) in &site {
            std::fs::write(dir.join(name), html)?;
        }
    }
    println!(
        "{} files, {} annotated items, {} sequences, {} state machines, {} calls. {}",
        src.files.len(),
        notes.nodes.len(),
        notes.sequences.len(),
        notes.states.len(),
        src.calls.len() + notes.calls.len(),
        if stale.is_empty() {
            "Up to date.".to_owned()
        } else {
            format!("Wrote {}.", stale.join(", "))
        }
    );
    Ok(())
}
