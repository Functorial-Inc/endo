// @arch module core: The spec document, and the model and Lean calls that work on it
//! Portable co-specification document and harness. No terminal coordinates or events.
mod artifacts;
mod binding;
mod commit;
mod decision;
mod export;
mod impact;
mod native;
mod progress;
mod project;
mod rebind;
mod terms;
mod view;
mod workflow;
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
use workflow::{Action, Stage, Workflow};

/// The stored format. Raise it when an older Endo would misread a file.
const VERSION: u32 = 3;

// @arch node: Intent, Lean, workflow and the evidence for this revision
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
struct Document {
    /// Zero in files from before 0.16.9, which hold only the user's own links.
    #[serde(default)]
    version: u32,
    #[serde(default)]
    id: String,
    spec: String,
    #[serde(default)]
    lean: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bindings: Vec<Binding>,
    #[serde(default, skip_serializing_if = "progress::Progress::empty")]
    progress: progress::Progress,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    workflow: Option<Workflow>,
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

    // @arch node: Load the saved file or the starting state of an unexported draft
    // @arch io worktree: Reads the selected project's spec JSON
    fn read(path: &Path) -> Result<Self> {
        if path.try_exists()? {
            Self::parse(&std::fs::read(path)?)
        } else {
            let mut d = Self::default();
            d.sync();
            Ok(d)
        }
    }

    /// Read a file as written. Call `sync` before relying on its links.
    fn parse(data: &[u8]) -> Result<Self> {
        let doc: Self = serde_json::from_slice(data)?;
        if doc.version == 2 && doc.progress.empty() {
            anyhow::bail!("Unrecognized version 2 spec. Keep the original document and export its intent separately")
        }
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
        self.publish(path)?;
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
        // @arch step generate 34: opt the model asks for an auxiliary check, during refinement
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

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Check {
    line: usize,
    name: String,
    phrase: String,
    status: String,
}

// @arch node: A checked candidate and what each claim came to
#[derive(Clone, Serialize, Deserialize)]
struct Outcome {
    #[serde(skip)]
    refreshed_bindings: Option<Vec<Binding>>,
    #[serde(default)]
    progress: progress::Progress,
    claims: Vec<Check>,
    lean: String,
    compiled: bool,
    diagnostics: String,
    request_id: Option<String>,
    properties: String,
    env: String,
}

// @arch node: Advance one open property or check the current Lean without generation
// @arch sequence generate: Ctrl+R, from intent to checked Lean
async fn evaluate(
    doc: Document,
    generate: bool,
    context: String,
    log: impl Fn(String),
    delta: impl Fn(&str),
    stage: impl FnMut(Stage),
) -> Result<Outcome> {
    if generate && doc.progress.matches(&doc.spec) && doc.progress.memory_stop(&doc.lean) {
        anyhow::bail!("{}", doc.next_step());
    }
    let g = Gateway::open(false)?;
    ensure!(g.signed_in()?, "Run endo auth login first");
    let model = if generate {
        Some(
            inference::models(&g)
                .await?
                .into_iter()
                .find(|m| m.id == MODEL)
                .context("ergo-1.0 unavailable")?,
        )
    } else {
        None
    };
    evaluate_with(&g, model.as_ref(), doc, context, log, delta, stage).await
}

// @arch node: Share the refinement and checking pipeline between agent tools and the editor
async fn evaluate_with(
    g: &Gateway,
    model: Option<&Model>,
    mut doc: Document,
    context: String,
    log: impl Fn(String),
    delta: impl Fn(&str),
    mut stage: impl FnMut(Stage),
) -> Result<Outcome> {
    let mut request_id = None;
    let mut properties = String::new();
    let mut preflight = None;
    let mut refreshed_bindings = None;
    if let Some(m) = model {
        ensure!(!doc.spec.trim().is_empty(), "Enter a specification first");
        ensure!(
            !doc.progress.matches(&doc.spec) || !doc.progress.memory_stop(&doc.lean),
            "{}",
            doc.next_step()
        );
        doc.sync();
        let revisit = !doc.progress.matches(&doc.spec) && !doc.lean.trim().is_empty();
        if !doc.progress.matches(&doc.spec) {
            stage(Stage::Properties);
            log(format!("01  Properties · {MODEL}"));
            // @arch step generate 30: spec -> inference: propose properties and questions from intent
            let mut plan = ask(
                g,
                m,
                include_str!("properties.txt"),
                json!({"spec":doc.spec,"previous":doc.progress.goals,"bindings":doc.bindings}),
                &log,
                &delta,
            )
            .await?;
            // @arch step generate 40: inference --> spec: exact phrases and candidate claims
            doc.progress = match progress::Progress::propose(&doc.spec, &plan.text) {
                Ok(progress) => progress,
                Err(e) => {
                    log(format!("Revising proposed properties · {e}"));
                    // @arch step generate 41: opt the proposed list failed validation
                    // @arch step generate 42: spec -> inference: return one corrected list using the source lines
                    plan=ask(g,m,include_str!("properties.txt"),
                        json!({"spec":doc.spec,"lines":doc.spec.lines().collect::<Vec<_>>(),"rejected":plan.text,"error":e.to_string()}),&log,&delta).await?;
                    // @arch step generate 43: end
                    progress::Progress::propose(&doc.spec, &plan.text)?
                }
            };
            request_id = plan.request_id;
        }
        if revisit {
            let stale = doc.stale_declarations();
            if !stale.is_empty() {
                let lines: Vec<_> = stale
                    .iter()
                    .filter(|d| d.links.is_empty())
                    .map(|d| d.line + 1)
                    .collect();
                let mut replacements = "{}".to_owned();
                if !lines.is_empty() {
                    stage(Stage::Synthesis);
                    log(format!("Regenerating stale Lean at lines {lines:?}"));
                    // @arch step generate 44: opt declarations lost their last intent link
                    // @arch step generate 45: spec -> inference: request replacements only for stale declaration lines
                    let reply = ask(g,m,include_str!("refresh.txt"),
                        json!({"intent":doc.spec,"properties":doc.progress.goals,"lean":doc.lean,
                            "declarations":impact::outline(&doc),"stale_lines":lines,"bindings":doc.bindings}),&log,&delta).await?;
                    // @arch step generate 46: inference --> spec: replacement declarations or deletions by line
                    // @arch step generate 47: end
                    request_id = reply.request_id;
                    replacements = reply.text;
                }
                doc.refresh_links(&stale, &replacements)?;
                refreshed_bindings = Some(doc.bindings.clone());
            }
        }
        properties = serde_json::to_string(&doc.progress.goals)?;
        for goal in &doc.progress.goals {
            log(format!(
                "“{}” · {}",
                goal.phrase,
                if goal.question.is_empty() {
                    &goal.property
                } else {
                    &goal.question
                }
            ));
        }
        if doc.lean.trim().is_empty() && doc.next_goal().is_none() {
            return Ok(Outcome {
                refreshed_bindings,
                progress: doc.progress,
                claims: vec![],
                lean: doc.lean,
                compiled: false,
                diagnostics: String::new(),
                request_id,
                properties,
                env: lean::env_key(None),
            });
        }
        if doc.lean.trim().is_empty() {
            stage(Stage::Synthesis);
            log(format!("02  Synthesis · {MODEL}"));
            // @arch step generate 50: spec -> inference: implement the original intent independently
            let r = ask(
                g,
                m,
                include_str!("synthesis.txt"),
                json!({"spec":doc.spec}),
                &log,
                &delta,
            )
            .await?;
            // @arch step generate 51: inference --> spec: executable Lean definitions
            request_id = r.request_id;
            doc.lean = source(&r.text)?;
            progress::validate_source(&doc.lean)?;
            ensure!(
                doc.declarations()
                    .iter()
                    .any(|d| d.kind == "def" && d.name == "main"),
                "Expected executable def main"
            );
            log(format!("Candidate\n{}", doc.lean));
        }
        if revisit {
            stage(Stage::Inspect);
            log("Inspecting existing Lean against the revised intent".into());
            doc.sync();
            // @arch step generate 52: opt existing Lean after intent changed
            // @arch step generate 53: spec -> inference: compare intent, proposed properties, source and bindings
            let review=ask(g,m,include_str!("inspect.txt"),json!({"intent":doc.spec,"properties":doc.progress.goals,"lean":doc.lean,"bindings":doc.bindings,"declarations":impact::outline(&doc)}),&log,&delta).await;
            let notes = match review {
                Ok(reply) => clean(reply.text.trim()),
                Err(e) => format!("Inspection unavailable · {e:#}"),
            };
            stage(Stage::Bindings);
            log(format!("Inspect bindings · {notes}"));
            doc.progress.inspect(&doc.lean, notes);
            // @arch step generate 55: end
        }
        // Review a changed interpretation before attempting a theorem about it.
        let mut goal = if revisit {
            None
        } else {
            doc.next_goal().cloned()
        };
        if revisit || (goal.is_some() && doc.progress.checked(&doc.lean).is_none()) {
            stage(Stage::Preflight);
            log("Checking the program and its current declarations".into());
            // @arch step generate 56: opt the program has no current verdict
            // @arch step generate 57: spec -> lean: check the program before attempting a proof
            let check = lean::check(g, &doc.lean).await;
            if check.is_err() {
                goal = None
            }
            preflight = Some(check);
            // @arch step generate 58: end
        }
        if let Some(goal) = goal {
            stage(Stage::Proof);
            log(format!("Proof · {}", goal.theorem));
            // @arch step generate 60: spec -> inference: attempt one open property about this implementation
            let r = ask(
                g,
                m,
                include_str!("proof.txt"),
                json!({"history":context,"spec":doc.spec,
                "lean":doc.lean,"goal":goal,"bindings":doc.bindings}),
                &log,
                &delta,
            )
            .await;
            // @arch step generate 65: inference --> spec: one theorem or a blocker
            match r {
                Ok(r) => {
                    request_id = r.request_id;
                    if let Some(reason) = r.text.trim().strip_prefix("OPEN ") {
                        let reason = clean(reason.trim());
                        log(format!("Open · {reason}"));
                        doc.progress.blockers.insert(goal.theorem, reason);
                    } else {
                        match doc.with_proof(&goal, &r.text) {
                            Ok(code) => {
                                doc.lean = code;
                                preflight = None;
                            }
                            Err(e) => log(format!("Open · {e}")),
                        }
                    }
                }
                Err(e) => log(format!("Proof still open · {e:#}")),
            }
        }
    }
    stage(Stage::Lean);
    log("03  Lean · whole file".into());
    // @arch step generate 70: spec -> lean: check the whole file
    let result = match preflight {
        Some(check) => check,
        None => lean::check(g, &doc.lean).await,
    };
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
            stage(Stage::Isolate);
            log(format!("04  Isolating L{} · {}", d.line + 1, d.name));
            keep.push(d.line);
            // @arch step generate 100: spec -> lean: check the definitions, accepted claims and this one
            match lean::check(g, &subset(&doc.lean, &contracts, &keep)).await {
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
    doc.progress
        .record_result(&doc.lean, &result, keep.iter().map(|l| l + 1).collect());
    Ok(Outcome {
        refreshed_bindings,
        progress: doc.progress,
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
    } else {
        doc.publish(path)?;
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

// @arch node: Open, refine, synchronize, build or export the same revisioned document
// @arch io worktree: Reads the spec JSON
// @arch io user: With --batch, a document on stdin and a report on stdout
pub async fn run(
    file: Option<PathBuf>,
    batch: bool,
    sync: bool,
    export: Option<PathBuf>,
    build: bool,
    lower: bool,
) -> Result<()> {
    if build || lower {
        return native::run(
            &file.unwrap_or_else(|| "endo.spec.json".into()),
            if build {
                native::Target::Binary
            } else {
                native::Target::C
            },
        )
        .await;
    }
    if let Some(path) = export {
        return export::run(&file.unwrap_or_else(|| "endo.spec.json".into()), &path).await;
    }
    if sync {
        let path = file.unwrap_or_else(|| "endo.spec.json".into());
        println!("{}", clean(&sync_file(&path)?));
        return Ok(());
    }
    if batch {
        let mut d = Document::parse(io::read_to_string(io::stdin())?.as_bytes())?;
        let mut flow = Workflow::resume(&d);
        let result = evaluate(
            d.clone(),
            true,
            String::new(),
            |s| eprintln!("{s}"),
            |_| {},
            |s| flow.enter(s),
        )
        .await?;
        d.apply_outcome(&result);
        flow.result(&result);
        flow.attach(&mut d);
        let mut report = serde_json::to_value(result)?;
        report["document"] = json!(d);
        report["goals"] = json!(d.rows());
        report["next"] = json!(d.next_step());
        report["workflow"] = d.workflow_status();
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
    let d = Document::read(&path)?;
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
