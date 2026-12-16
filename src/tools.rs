// @arch module local: The tools the model may call, confined to the working directory
//! Tools run in call order so an edit is visible to the next Lean check.
use crate::{auth::Gateway, lean, shell};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

const FILE_LIMIT: usize = 2 * 1024 * 1024;
const RESULT_LIMIT: usize = 16 * 1024;

// @arch node: The tool schemas sent with every request
pub fn definitions() -> Value {
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({"type":"function","function":{
            "name":name, "description":description,
            "parameters":{"type":"object","properties":properties,
                "required":required,"additionalProperties":false}
        }})
    };
    let s = json!({"type":"string"});
    let n = json!({"type":"integer","minimum":1});
    json!([
        tool("list_dir", "List a directory. Use . for the working directory.",
             json!({"path":s}), &["path"]),
        tool("read_file", "Read a UTF-8 file, starting at line offset (default 1), up to limit lines (default 300).",
             json!({"path":s,"offset":n,"limit":n}), &["path"]),
        tool("write_file", "Create a new text file. Use edit_file to change an existing file.",
             json!({"path":s,"content":s}), &["path","content"]),
        tool("edit_file", "Replace one exact, unique occurrence of old with new.",
             json!({"path":s,"old":s,"new":s}), &["path","old","new"]),
        tool("shell", "Run a shell command in the working directory. Use lean_check for Lean.", json!({"command":s}), &["command"]),
        crate::nix::definition(),
        tool("lean_check", "Compile Lean 4. Give either path to a file or code including its imports. Returns diagnostics and #check output. A reported sorry fails the check.",
             json!({"path":s,"code":s}), &[])
    ])
}

// @arch node: Accept only relative paths with no symbolic links
pub fn path(root: &Path, name: &str) -> Result<PathBuf> {
    let mut path = root.to_owned();
    for component in Path::new(name).components() {
        match component {
            Component::CurDir => continue,
            Component::Normal(name) => path.push(name),
            _ => bail!("use a relative path inside the working directory"),
        }
        ensure!(
            !path.is_symlink(),
            "symbolic links are not allowed in tool paths"
        );
    }
    Ok(path)
}

// @arch node: Read a regular file of at most 2 MiB
// @arch external worktree: Working directory · The project Endo was started in
// @arch io worktree: Reads a file
pub fn read(path: &Path) -> Result<String> {
    ensure!(
        path.is_file(),
        "expected a regular file at {}",
        path.display()
    );
    let mut s = String::new();
    fs::File::open(path)?
        .take(FILE_LIMIT as u64 + 1)
        .read_to_string(&mut s)?;
    ensure!(s.len() <= FILE_LIMIT, "file exceeds 2 MiB");
    Ok(s)
}

// @arch node: Create or replace a file atomically
// @arch io worktree: Writes through a temporary file
fn save(path: &Path, content: &str, create: bool) -> Result<String> {
    ensure!(!path.is_dir(), "expected a file path, got a directory");
    ensure!(content.len() <= FILE_LIMIT, "file exceeds 2 MiB");
    let dir = path.parent().context("missing file name")?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(content.as_bytes())?;
    if create {
        tmp.persist_noclobber(path)
            .context("cannot create file (use edit_file if it exists)")?;
    } else {
        tmp.as_file()
            .set_permissions(path.metadata()?.permissions())?;
        tmp.persist(path)?;
    }
    Ok(format!("Wrote {} bytes.", content.len()))
}

pub fn clip(mut s: String) -> String {
    if s.len() > RESULT_LIMIT {
        s.truncate(s.floor_char_boundary(RESULT_LIMIT));
        s.push_str("\n[output truncated]");
    }
    s
}

// @arch node: Run one tool call and clip its output to 16 KiB
// @arch io worktree: Lists a directory
pub async fn call(root: &Path, id: &Gateway, name: &str, args: &Value) -> Result<String> {
    let arg = |key: &str| {
        args[key]
            .as_str()
            .with_context(|| format!("expected a string for {key}"))
    };
    let file = || path(root, arg("path")?);
    let result = match name {
        // @arch step turn 130: alt nix_check
        // @arch step turn 132: tools -> nix: check(tool, code)
        "nix_check" => crate::nix::check(id, args).await?,
        // @arch step turn 134: else list, read, write or edit a file
        // @arch step turn 136: tools -> worktree: relative paths only
        "list_dir" => {
            let mut names = Vec::new();
            for item in fs::read_dir(file()?)? {
                let item = item?;
                let mut name = item.file_name().to_string_lossy().into_owned();
                if item.file_type()?.is_dir() {
                    name.push('/');
                }
                names.push(name);
            }
            names.sort();
            names.join("\n")
        }
        "read_file" => {
            let text = read(&file()?)?;
            let start = args["offset"].as_u64().unwrap_or(1).saturating_sub(1) as usize;
            let limit = args["limit"].as_u64().unwrap_or(300) as usize;
            let mut lines = text.split_inclusive('\n').skip(start);
            let mut out: String = lines.by_ref().take(limit).collect();
            if lines.next().is_some() {
                out.push_str(&format!("\n[continue at line {}]", start + limit + 1));
            }
            out
        }
        "write_file" => save(&file()?, arg("content")?, true)?,
        "edit_file" => {
            let path = file()?;
            let mut source = read(&path)?;
            let old = arg("old")?;
            let start = source
                .find(old)
                .filter(|&i| !old.is_empty() && source.rfind(old) == Some(i))
                .context(
                    "old must occur exactly once. Read the file and include enough context.",
                )?;
            source.replace_range(start..start + old.len(), arg("new")?);
            save(&path, &source, false)?
        }
        // @arch step turn 138: else shell
        // @arch step turn 140: tools -> shell: run(command)
        "shell" => shell::run(root, arg("command")?).await?,
        // @arch step turn 142: else lean_check
        // @arch step turn 144: tools -> lean: check(code)
        // @arch step turn 146: end
        "lean_check" => {
            let code = match (args.get("code"), args.get("path")) {
                (Some(_), None) => arg("code")?.to_owned(),
                (None, Some(_)) => read(&file()?)?,
                _ => bail!("give exactly one of code or path"),
            };
            lean::check(id, &code).await?
        }
        _ => bail!("unknown tool {name}"),
    };
    // @arch step turn 180: tools --> agent: output, at most 16 KiB
    Ok(clip(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn edits_are_scoped_and_unambiguous() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = "A/Test.lean";
        let id = &Gateway::open(false).unwrap();
        let run = |name, args: Value| async move { call(root, id, name, &args).await };
        let create = json!({"path":file, "content":"α\nα\n"});
        run("write_file", create.clone()).await.unwrap();
        assert!(run("write_file", create).await.is_err());
        assert!(run("edit_file", json!({"path":file,"old":"α","new":"β"}))
            .await
            .is_err());
        run("edit_file", json!({"path":file,"old":"α\nα","new":"α\nβ"}))
            .await
            .unwrap();
        assert_eq!(
            run("read_file", json!({"path":file,"offset":2}))
                .await
                .unwrap(),
            "β\n"
        );
        assert_eq!(run("list_dir", json!({"path":"."})).await.unwrap(), "A/");
        assert!(run("lean_check", json!({"path":file,"code":"ignored"}))
            .await
            .is_err());
        assert!(run("write_file", json!({"path":".","content":"x"}))
            .await
            .is_err());
        assert!(run("unknown", json!({})).await.is_err());
        std::os::unix::fs::symlink(root.join("missing"), root.join("link")).unwrap();
        for name in ["../elsewhere", "/tmp/a", "link", "link/Test.lean", "A/../a"] {
            assert!(path(root, name).is_err(), "{name}");
        }
    }
}
