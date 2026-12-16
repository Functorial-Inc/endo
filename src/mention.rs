// @arch module local: Complete @paths and attach their contents
//! Complete @paths and attach their contents to a prompt once per file.
use crate::tools;
use anyhow::{ensure, Result};
use std::{path::Path, process::Command};

// @arch node: Files a mention can complete to
// @arch io git: git ls-files
/// Files under `cwd` that a mention can complete to, as relative paths. In a git checkout
/// this is what git tracks plus what it does not ignore. Elsewhere it is a bounded walk.
pub fn list(cwd: &Path) -> Vec<String> {
    let git = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output();
    let mut files: Vec<String> = match git {
        Ok(o) if o.status.success() => o
            .stdout
            .split(|&b| b == 0)
            .filter_map(|p| std::str::from_utf8(p).ok().map(str::to_string))
            .take(20_000)
            .collect(),
        _ => {
            let mut out = Vec::new();
            walk(cwd, "", 0, &mut out);
            out
        }
    };
    files.retain(|f| {
        !f.is_empty()
            && !f.contains('"')
            && !f.contains(char::is_control)
            && f == &crate::auth::clean(f)
    });
    files.sort();
    files.dedup();
    files
}

// @arch node: List files where there is no git checkout
// @arch io worktree: Walks directories, with limits
fn walk(dir: &Path, rel: &str, depth: usize, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if out.len() >= 20_000 {
            return;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || matches!(name.as_str(), "target" | "node_modules") {
            continue;
        }
        let path = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        match e.file_type() {
            Ok(t) if t.is_dir() && depth < 6 => walk(&e.path(), &path, depth + 1, out),
            Ok(t) if t.is_file() => out.push(path),
            _ => {}
        }
    }
}

/// The best `max` completions of `query`. A path that starts with the query comes first,
/// then a file whose name starts with it, then any path that contains it. Case is ignored.
pub fn rank(files: &[String], query: &str, max: usize) -> Vec<String> {
    let q = query.to_lowercase();
    let mut hits: Vec<(u8, usize, &String)> = files
        .iter()
        .filter_map(|f| {
            let l = f.to_lowercase();
            let name = l.rsplit('/').next().unwrap_or(&l);
            let class = if l.starts_with(&q) {
                0
            } else if name.starts_with(&q) {
                1
            } else if l.contains(&q) {
                2
            } else {
                return None;
            };
            Some((class, f.len(), f))
        })
        .collect();
    hits.sort();
    hits.into_iter()
        .take(max)
        .map(|(_, _, f)| f.clone())
        .collect()
}

// @arch node: Append the contents of each @path once
// @arch io worktree: Reads the mentioned files and directories
/// Whitespace delimits a mention. Quotes allow spaces in a filename.
pub fn expand(text: &str, root: &Path) -> Result<String> {
    let mut prompt = text.to_owned();
    let mut seen = std::collections::HashSet::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('@') {
        let at_start = rest.len() == text.len() && before.is_empty();
        rest = after;
        if !at_start && !before.ends_with(char::is_whitespace) {
            continue;
        }
        let name = if let Some(quoted) = after.strip_prefix('"') {
            let Some((name, tail)) = quoted.split_once('"') else {
                continue;
            };
            rest = tail;
            name
        } else {
            let name = after.split(char::is_whitespace).next().unwrap_or("");
            name.trim_end_matches(|c: char| ",.;:!?)]}\"'".contains(c))
        };
        if name.is_empty() || !seen.insert(name) {
            continue;
        }
        let file = tools::path(root, name)?;
        if !file.exists() {
            continue;
        }
        // @arch step turn 35: mention -> worktree: read each @path
        let content = if file.is_dir() {
            let mut names = std::fs::read_dir(&file)?
                .take(1000)
                .filter_map(|d| d.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            names.sort();
            names.join("\n")
        } else {
            tools::read(&file)?
        };
        let end = content.floor_char_boundary(100_000.min(content.len()));
        let note = if end < content.len() {
            "\n[truncated]"
        } else {
            ""
        };
        prompt.push_str(&format!(
            "\n\n<file path={}>\n{}{note}\n</file>",
            serde_json::to_string(name)?,
            &content[..end]
        ));
        ensure!(prompt.len() <= 512 * 1024, "attachments exceed 512 KiB");
    }
    Ok(prompt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_relative_unique_and_support_unicode_and_spaces() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        std::fs::write(root.join("α.lean"), "import Mathlib").unwrap();
        std::fs::write(root.join("space here.txt"), "two").unwrap();
        std::os::unix::fs::symlink(root.join("α.lean"), root.join("link")).unwrap();
        let files = list(root);
        assert_eq!(rank(&files, ".lean", 9), ["α.lean"]);
        let text = expand("@α.lean, @α.lean and @\"space here.txt\".", root).unwrap();
        assert_eq!(text.matches("import Mathlib").count(), 1);
        assert!(text.contains("two"));
        for m in ["a@α.lean", "@nobody", "foo"] {
            assert_eq!(expand(m, root).unwrap(), m);
        }
        for m in ["@link", "@/etc/passwd", "@../bad"] {
            assert!(expand(m, root).is_err());
        }
    }
}
