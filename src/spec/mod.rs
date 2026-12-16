// @arch module core: The spec document, and the model and Lean calls that work on it
//! Portable co-specification document and harness. No terminal coordinates or events.
mod binding;
mod commit;
mod decision;
mod impact;
mod project;
mod rebind;
mod terms;
mod view;
pub mod viverra;
mod workspace;
use crate::{
    accounting,
    auth::{clean, Gateway},
    inference::{self, Model, Reply, MODEL},
    lean,
};
use anyhow::{ensure, Context, Result};
use binding::{Binding, Origin};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
};

/// The stored format. Raise it when an older Endo would misread a file.
const VERSION: u32 = 2;

// @arch node: Intent, Lean, links and the optional bounded C review
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
struct Document {
    /// Zero in files from before 0.16.9, which hold only the user's own links.
    #[serde(default)]
    version: u32,
    #[serde(default)]
    id: String,
    spec: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    viverra: Option<Value>,
    #[serde(default)]
    lean: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bindings: Vec<Binding>,
}

// @arch node: A top-level Lean declaration and the phrases it is linked to
#[derive(Serialize, Debug)]
struct Decl {
    line: usize,
    end: usize,
    name: String,
    kind: String,
    phrase: String,
    // Unicode scalar offsets, like Editor.
    links: Vec<std::ops::Range<usize>>,
}

impl Document {
    // @arch node: Index the Lean source and resolve links into the intent
    fn declarations(&self) -> Vec<Decl> {
        let mut ds: Vec<Decl> = vec![];
        let lines: Vec<_> = self.lean.split('\n').collect();
        for (line, s) in lines.iter().enumerate() {
            if s.starts_with(char::is_whitespace) || s.is_empty() || s.starts_with("--") {
                continue;
            }
            if let Some(d) = ds.last_mut() {
                d.end = d.end.min(line);
            }
            let (header, term) = s.split_once("-- @spec ").unwrap_or((s, ""));
            let mut words = header.split_whitespace().skip_while(|w| {
                matches!(
                    *w,
                    "private" | "protected" | "noncomputable" | "partial" | "unsafe" | "local"
                )
            });
            let Some(kind) = words.next() else { continue };
            if !matches!(
                kind,
                "def"
                    | "theorem"
                    | "lemma"
                    | "example"
                    | "structure"
                    | "class"
                    | "inductive"
                    | "instance"
                    | "abbrev"
                    | "opaque"
                    | "axiom"
            ) {
                continue;
            }
            let name = if kind == "example" {
                kind
            } else {
                words.next().unwrap_or(kind).trim_end_matches(':')
            };
            let phrase = if term.trim().is_empty() {
                name
            } else {
                term.trim()
            };
            if phrase.is_empty() {
                continue;
            }
            let links = self
                .spec
                .match_indices(phrase)
                .filter(|(i, _)| {
                    // A short Lean identifier like n should never cover every
                    // word containing that letter in the user's intent.
                    let ident = |c: char| c.is_alphanumeric() || c == '_';
                    !term.trim().is_empty()
                        || (!self.spec[..*i].chars().next_back().is_some_and(ident)
                            && !self.spec[*i + phrase.len()..]
                                .chars()
                                .next()
                                .is_some_and(ident))
                })
                .map(|(i, _)| {
                    let start = self.spec[..i].chars().count();
                    start..start + phrase.chars().count()
                })
                .collect();
            ds.push(Decl {
                line,
                end: lines.len(),
                kind: kind.into(),
                name: name.into(),
                phrase: phrase.into(),
                links,
            });
        }
        for link in self.user_bindings() {
            if let Some(i) = link.target(self, &ds) {
                if link.interpretation.is_some() {
                    for d in &mut ds {
                        d.links.retain(|span| *span != (link.start..link.end));
                    }
                }
                let d = &mut ds[i];
                if d.links.is_empty() {
                    d.phrase = link.exact.clone();
                }
                let span = link.start..link.end;
                if !d.links.contains(&span) {
                    d.links.push(span);
                }
            }
        }
        ds
    }

    /// What a prompt should treat as the user's own choices.
    fn retain_active_bindings(&mut self) {
        let ds = self.declarations();
        self.bindings = self
            .user_bindings()
            .filter(|b| b.target(self, &ds).is_some())
            .cloned()
            .collect();
    }

    /// Read a file as written. Call `sync` before relying on its links.
    fn parse(data: &[u8]) -> Result<Self> {
        let doc: Self = serde_json::from_slice(data)?;
        ensure!(
            doc.version <= VERSION,
            "This file uses spec format {}. This Endo reads up to {VERSION}. Run endo update",
            doc.version
        );
        Ok(doc)
    }

    // @arch node: Replace the spec JSON atomically
    // @arch io worktree: Writes endo.spec.json
    fn save(&self, path: &Path) -> Result<()> {
        let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("invalid path")?)?;
        serde_json::to_writer_pretty(&mut tmp, self)?;
        tmp.flush()?;
        if let Ok(old) = path.metadata() {
            tmp.as_file().set_permissions(old.permissions())?;
        }
        // The content has to be on disk before the name points at it.
        tmp.as_file().sync_all()?;
        // @arch step history 110: spec -> worktree: replace the JSON file
        tmp.persist(path)?;
        #[cfg(unix)]
        if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            // The rename has happened. Failing to flush it is not a failed save.
            let _ = std::fs::File::open(dir).and_then(|d| d.sync_all());
        }
        Ok(())
    }
}

// @arch node: One model request, with auxiliary verifier calls
async fn ask(
    g: &Gateway,
    m: &Model,
    system: &str,
    data: Value,
    log: &impl Fn(String),
    delta: &impl Fn(&str),
) -> Result<Reply> {
    let mut messages = vec![
        json!({"role":"system","content":format!("{system}\n{}",crate::nix::PROMPT)}),
        json!({"role":"user","content":data.to_string()}),
    ];
    for round in 0..=2 {
        let mut body = json!({"model":m.id,"max_tokens":m.max_output,"stream":true,
            "stream_options":{"include_usage":true},"messages":messages});
        if round < 2 {
            body["tools"] = json!([crate::nix::definition()]);
        }
        let mut usage = None;
        let result = m.complete(g, &body, delta, &mut usage).await;
        if let Some(u) = usage {
            accounting::append(&m.id, u)?
        }
        let r = result?;
        if r.calls.is_empty() {
            ensure!(!r.text.trim().is_empty(), "expected a text response");
            return Ok(r);
        }
        ensure!(
            round < 2 && r.calls.len() == 1 && r.calls[0].name == "nix_check",
            "expected a single auxiliary verification request"
        );
        let call = &r.calls[0];
        let args: Value = serde_json::from_str(&call.arguments)?;
        messages.push(json!({"role":"assistant","content":r.text,"tool_calls":[{"id":call.id,"type":"function","function":{"name":"nix_check","arguments":call.arguments}}]}));
        let tool = args["tool"].as_str().unwrap_or("verifier");
        log(format!(
            "Tool · {tool}\n{}",
            args["code"].as_str().unwrap_or_default()
        ));
        // @arch step generate 34: opt the model asks for an auxiliary check, in either stage
        // @arch step generate 35: spec -> nix: check(tool, code)
        // @arch step generate 36: end
        let result = crate::nix::check(g, &args).await;
        let output = match result {
            Ok(s) => format!("✓ {s}"),
            Err(e) => format!("× {e}"),
        };
        log(output.clone());
        messages.push(json!({"role":"tool","tool_call_id":call.id,"content":output}));
    }
    anyhow::bail!("auxiliary check limit reached")
}

fn source(s: &str) -> Result<String> {
    let s = s.trim();
    let code = if s.starts_with("```") {
        s.split_once('\n')
            .and_then(|(_, body)| body.strip_suffix("```"))
            .context("incomplete Lean fence")?
    } else {
        s
    };
    ensure!(
        !code.trim().is_empty() && !code.contains("```"),
        "expected one Lean file"
    );
    Ok(clean(code.trim()).replace('\t', "  "))
}

// Keep all definitions and previously accepted contracts. Blank rejected and
// future claims to preserve source positions without introducing assumptions.
fn subset(code: &str, claims: &[&Decl], keep: &[usize]) -> String {
    let mut lines: Vec<_> = code.split('\n').collect();
    for d in claims {
        if !keep.contains(&d.line) {
            lines[d.line..d.end].fill("");
        }
    }
    lines.join("\n")
}

#[derive(Clone, Serialize, Deserialize)]
struct Check {
    line: usize,
    name: String,
    phrase: String,
    status: String,
}

// @arch node: A checked candidate and what each claim came to
#[derive(Clone, Serialize, Deserialize)]
struct Outcome {
    claims: Vec<Check>,
    lean: String,
    compiled: bool,
    diagnostics: String,
    request_id: Option<String>,
    properties: String,
    env: String,
}

// @arch node: Generate Lean if asked, check it, and isolate failing claims
// @arch sequence generate: Ctrl+R, from intent to checked Lean
async fn evaluate(
    mut doc: Document,
    generate: bool,
    context: String,
    log: impl Fn(String),
    delta: impl Fn(&str),
) -> Result<Outcome> {
    let g = Gateway::open(false)?;
    ensure!(g.signed_in()?, "Run endo auth login first");
    let mut request_id = None;
    let mut properties = String::new();
    if generate {
        ensure!(!doc.spec.trim().is_empty(), "Enter a specification first");
        log(format!("01  Properties · {MODEL}"));
        let m = inference::models(&g)
            .await?
            .into_iter()
            .find(|m| m.id == MODEL)
            .context("ergo-1.0 unavailable")?;
        doc.retain_active_bindings();
        // @arch step generate 30: spec -> inference: elicit properties of the intent
        let plan = ask(
            &g,
            &m,
            include_str!("properties.txt"),
            json!({"history":context,"spec":doc.spec,"bindings":doc.bindings}),
            &log,
            &delta,
        )
        .await?;
        // @arch step generate 40: inference --> spec: properties
        properties = clean(&plan.text);
        log(properties.clone());
        log("02  Synthesis + contracts".into());
        // @arch step generate 50: spec -> inference: synthesize Lean from the intent and properties
        let r = ask(
            &g,
            &m,
            include_str!("synthesis.txt"),
            json!({"history":context,"spec":doc.spec,"existing":doc.lean,"bindings":doc.bindings,"properties":properties}),
            &log,
            &delta,
        )
        .await?;
        // @arch step generate 60: inference --> spec: a candidate file
        request_id = r.request_id;
        log(format!("Candidate\n{}", clean(&r.text)));
        doc.lean = source(&r.text)?;
        ensure!(
            !doc.declarations().is_empty(),
            "no Lean declarations returned"
        );
    }
    log("03  Lean · whole file".into());
    // @arch step generate 70: spec -> lean: check the whole file
    let result = lean::check(&g, &doc.lean).await;
    let ds = doc.declarations();
    let contracts: Vec<_> = ds
        .iter()
        .filter(|d| matches!(d.kind.as_str(), "example" | "theorem" | "lemma"))
        .collect();
    let mut keep = vec![];
    let mut claims = vec![];
    let mut retry =
        matches!(&result,Err(e) if e.to_string().starts_with("Lean failed")) && contracts.len() > 1;
    // @arch step generate 80: opt it failed and holds several claims
    // @arch step generate 90: loop the first six claims
    for (i, d) in contracts.iter().enumerate() {
        let mut status = "unknown";
        if result.is_ok() {
            status = "compiled";
        } else if retry && i < 6 {
            log(format!("04  Isolating L{} · {}", d.line + 1, d.name));
            keep.push(d.line);
            // @arch step generate 100: spec -> lean: check the definitions, accepted claims and this one
            match lean::check(&g, &subset(&doc.lean, &contracts, &keep)).await {
                Ok(_) => status = "compiled in subset",
                Err(e) => {
                    keep.pop();
                    retry = e.to_string().starts_with("Lean failed");
                }
            }
        }
        log(format!(
            "L{} · {} → {} · {}",
            d.line + 1,
            d.phrase,
            d.name,
            status
        ));
        claims.push(Check {
            line: d.line,
            name: d.name.clone(),
            phrase: d.phrase.clone(),
            status: status.into(),
        });
    }
    // @arch step generate 110: end
    // @arch step generate 120: end
    Ok(Outcome {
        claims,
        lean: doc.lean,
        compiled: result.is_ok(),
        diagnostics: result.unwrap_or_else(|e| clean(&format!("{e:#}"))),
        request_id,
        properties,
        env: lean::env_key(None),
    })
}

// @arch node: Write current links into a spec file without opening the editor
// @arch io worktree: Reads and replaces the spec JSON
fn sync_file(path: &Path) -> Result<String> {
    let old = Document::parse(&std::fs::read(path)?)?;
    let mut doc = old.clone();
    doc.sync();
    if doc != old {
        doc.save(path)?;
    }
    let count = |o| doc.bindings.iter().filter(|b| b.origin == o).count();
    Ok(format!(
        "{} {}: {} links ({} from comments, {} from names, {} by hand), {} to review",
        if doc == old { "Current" } else { "Updated" },
        path.display(),
        doc.bindings.len(),
        count(Origin::Comment),
        count(Origin::Name),
        count(Origin::User),
        doc.bindings.iter().filter(|b| b.line.is_none()).count()
    ))
}

// @arch node: Open the editor, evaluate one document with --batch, or refresh links with --sync
// @arch io worktree: Reads the spec JSON
// @arch io user: With --batch, a document on stdin and a report on stdout
pub async fn run(file: Option<PathBuf>, batch: bool, sync: bool) -> Result<()> {
    if sync {
        let path = file.unwrap_or_else(|| "endo.spec.json".into());
        println!("{}", clean(&sync_file(&path)?));
        return Ok(());
    }
    if batch {
        let mut d = Document::parse(io::read_to_string(io::stdin())?.as_bytes())?;
        let result = evaluate(d.clone(), true, String::new(), |s| eprintln!("{s}"), |_| {}).await?;
        d.lean = result.lean.clone();
        d.sync();
        let mut report = serde_json::to_value(result)?;
        report["declarations"] = json!(d.declarations());
        report["bindings"] = json!(d.bindings);
        report["model"] = json!(MODEL);
        println!("{report}");
        return Ok(());
    }
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "spec requires a terminal or --batch"
    );
    let path = file.unwrap_or_else(|| "endo.spec.json".into());
    let d = if path.try_exists()? {
        Document::parse(&std::fs::read(&path)?)?
    } else {
        let mut d = Document::default();
        d.sync();
        d
    };
    view::run(path, d).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subset_preserves_coordinates_and_removes_unchecked_proofs() {
        let doc=Document{spec:"∀ x double x and double y".into(),lean:"def twice (x : Nat) := 2*x -- @spec double\nexample : False := by\n  sorry\ntheorem zero : twice 0 = 0 := by\n  rfl\nend Ns".into(),..Default::default()};
        let ds = doc.declarations();
        assert_eq!(ds[0].links, [4..10, 17..23]);
        let s = subset(&doc.lean, &[&ds[1], &ds[2]], &[3]);
        assert!(!s.contains("sorry"));
        assert!(s.lines().nth(3).unwrap().starts_with("theorem"));
        assert!(s.ends_with("end Ns"));
    }
    #[test]
    fn identifier_fallback_respects_word_boundaries() {
        let doc = Document {
            spec: "an integer n".into(),
            lean: "def n := 1".into(),
            ..Default::default()
        };
        assert_eq!(doc.declarations()[0].links.first(), Some(&(11..12)));
    }
    #[test]
    fn malformed_reply_does_not_replace_draft() {
        assert!(source("```lean\nexample : False := by").is_err());
        assert_eq!(source("```lean\ndef n := 1\n```").unwrap(), "def n := 1");
    }
}
