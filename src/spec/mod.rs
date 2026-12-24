// @arch module core: The spec document, and the model and Lean calls that work on it
//! Portable co-specification document and harness. No terminal coordinates or events.
mod artifacts;
mod binding;
mod commands;
mod commit;
mod decision;
mod export;
mod impact;
mod native;
mod progress;
mod project;
mod proved;
mod read;
mod rebind;
mod recovery;
mod rust;
use recovery::Task;
mod suggest;
mod terms;
mod view;
mod workflow;
mod workspace;
use crate::{
    accounting,
    auth::{clean, Gateway},
    inference::{self, Model, Reply},
    lean,
};
use anyhow::{ensure, Context, Result};
use binding::{Binding, Origin};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
};
use workflow::{Action, Stage, Workflow};

/// Proofs that Refine repairs by itself before it leaves the failure to the author.
const REPAIRS: usize = 2;
/// Proofs about translated Rust take several lemmas, and their failures say what is missing.
const RUST_REPAIRS: usize = 8;

// @arch node: Sign a reply in the transcript, so that a mixed conversation stays readable
fn signed(agent: &str, text: &str) -> String {
    format!("◆ {agent}\n{text}")
}

/// Who replied and what they said, if this is a reply. Until 0.18 every reply was Ergo's.
fn reply(msg: &str) -> Option<(&str, &str)> {
    msg.strip_prefix("Ergo\n")
        .map(|text| ("Endo", text))
        .or_else(|| msg.strip_prefix("◆ ")?.split_once('\n'))
}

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

// @arch node: Read no more of a spec file than the reader will accept
// @arch io worktree: Reads the spec JSON
fn read_file(path: &Path) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(read::LIMIT as u64).read_to_end(&mut data))
        .with_context(|| format!("Cannot read {}", path.display()))?;
    Ok(data)
}

// @arch node: Refuse bytes that are not one JSON value of bounded size and depth
fn admit(data: &[u8]) -> Result<()> {
    use read::Verdict;
    let line = |at: usize| data[..at].iter().filter(|b| **b == b'\n').count() + 1;
    match read::check(data) {
        Verdict::Accept => Ok(()),
        Verdict::TooLarge => anyhow::bail!(
            "This file is too large. A spec has to be smaller than {} MiB",
            read::LIMIT >> 20
        ),
        Verdict::TooDeep(at) => anyhow::bail!(
            "Line {} nests more than {} lists and objects",
            line(at),
            read::DEPTH
        ),
        Verdict::Malformed(at) => anyhow::bail!("Line {} is not valid JSON", line(at)),
        Verdict::Unfinished => anyhow::bail!("The file is empty or ends in the middle"),
    }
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
            Self::parse(&read_file(path)?)
        } else {
            Ok(Self::blank())
        }
    }

    fn blank() -> Self {
        let mut d = Self::default();
        d.sync();
        d
    }

    /// Read a file as written. Call `sync` before relying on its links.
    fn parse(data: &[u8]) -> Result<Self> {
        admit(data)?;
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
    // @arch io worktree: Writes the spec JSON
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

// @arch node: Split only requests that ended at the model output limit
async fn ask(
    g: &Gateway,
    m: &Model,
    task: Task<'_>,
    data: Value,
    log: &impl Fn(String),
    delta: &impl Fn(&str),
) -> Result<Reply> {
    match request(g, m, task.prompt(), &data, log, delta, 2).await {
        Err(e) if e.is::<inference::OutputLimit>() => {
            // @arch step generate 31: opt a generation hits the output limit
            // @arch step generate 32: spec -> spec::recovery: retry smaller independent tasks from complete inputs
            recovery::recover(g, m, task, data, log, delta).await
            // @arch step generate 33: end
        }
        other => other,
    }
}

// @arch node: Account for every model call and restrict auxiliary checks to the original request
async fn request(
    g: &Gateway,
    m: &Model,
    system: &str,
    data: &Value,
    log: &impl Fn(String),
    delta: &impl Fn(&str),
    checks: usize,
) -> Result<Reply> {
    let system = if checks == 0 {
        system.to_owned()
    } else {
        format!("{system}\n{}", crate::nix::PROMPT)
    };
    let mut messages = vec![
        json!({"role":"system","content":system}),
        json!({"role":"user","content":data.to_string()}),
    ];
    for round in 0..=checks {
        let mut body = json!({"model":m.id,"max_tokens":m.max_output,"stream":true,
            "stream_options":{"include_usage":true},"messages":messages});
        if round < checks {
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
            round < checks && r.calls.len() == 1 && r.calls[0].name == "nix_check",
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

// The model sometimes writes a doc comment and the declaration after it on one line, joined by
// the two characters `\n` instead of a line break: `/-- doc -/\nabbrev Entry …`. Lean stops at
// the backslash, and the line is no declaration to Endo, so its links are lost too. After a
// comment's `-/` a backslash is never Lean, and inside a string a real line break means what
// `\n` did, so this only turns broken text into what was meant.
fn repair_breaks(lean: &str) -> Option<String> {
    lean.contains("-/\\n")
        .then(|| lean.replace("-/\\n", "-/\n"))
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
    let code = clean(code.trim()).replace('\t', "  ");
    Ok(repair_breaks(&code).unwrap_or(code))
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
    root: &Path,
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
    crate::backend::ready(&g, generate)?;
    let model = if generate {
        Some(inference::preferred(&g).await?)
    } else {
        None
    };
    evaluate_with(root, &g, model.as_ref(), doc, context, log, delta, stage).await
}

// @arch node: Share the refinement and checking pipeline between agent tools and the editor
#[allow(clippy::too_many_arguments)]
async fn evaluate_with(
    root: &Path,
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
    // @arch step generate 25: opt the spec is about a Rust file
    // @arch step generate 26: spec -> lean::aeneas: translate the file, if its content is new
    // @arch step generate 27: end
    doc.follow_rust(root, &log, &mut stage).await?;
    if let Some(m) = model {
        ensure!(!doc.spec.trim().is_empty(), "Enter a specification first");
        ensure!(
            !doc.progress.matches(&doc.spec) || !doc.progress.memory_stop(&doc.lean),
            "{}",
            doc.next_step()
        );
        doc.sync();
        // The program of a spec about Rust is the Rust, so its Lean starts without declarations.
        let rust = doc.rust().is_some();
        let revisit = !doc.lean.trim().is_empty()
            && !(rust && doc.declarations().is_empty())
            && (!doc.progress.matches(&doc.spec) || doc.progress.needs_binding_review());
        if !doc.progress.matches(&doc.spec) {
            stage(Stage::Properties);
            log(format!("01  Properties · {}", m.id));
            // @arch step generate 30: spec -> inference: propose properties and questions from intent
            let mut plan = ask(
                g,
                m,
                Task::Properties,
                doc.with_rust(
                    json!({"spec":doc.spec,"previous":doc.progress.goals,"bindings":doc.bindings}),
                )?,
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
                    plan=ask(g,m,Task::Properties,
                        doc.with_rust(json!({"spec":doc.spec,"lines":doc.spec.lines().collect::<Vec<_>>(),"rejected":plan.text,"error":e.to_string()}))?,&log,&delta).await?;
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
                    let reply = ask(g,m,Task::Refresh,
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
                env: lean::environment(&doc.lean),
                refreshed_bindings,
                progress: doc.progress,
                claims: vec![],
                lean: doc.lean,
                compiled: false,
                diagnostics: String::new(),
                request_id,
                properties,
            });
        }
        if doc.lean.trim().is_empty() {
            stage(Stage::Synthesis);
            log(format!("02  Synthesis · {}", m.id));
            // @arch step generate 50: spec -> inference: implement the original intent independently
            let r = ask(
                g,
                m,
                Task::Synthesis,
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
        if revisit && !rust {
            stage(Stage::Inspect);
            log("Inspecting existing Lean against the revised intent".into());
            doc.sync();
            let phrases = doc.unbound_phrases();
            // @arch step generate 52: opt revised intent or a saved prose-only inspection
            // @arch step generate 53: spec -> inference: review uncovered properties and suggested terms against existing Lean
            let mut input = json!({"intent":doc.spec,"properties":doc.progress.goals,"lean":doc.lean,
                "bindings":doc.bindings,"declarations":impact::outline(&doc),"unbound":phrases});
            let mut review = ask(g, m, Task::Inspect, input.clone(), &log, &delta).await?;
            // @arch step generate 54: inference --> spec: review, links to existing definitions and new definitions
            stage(Stage::Bindings);
            let notes = match doc.apply_inspection(&phrases, &review.text) {
                Ok(notes) => notes,
                Err(error) => {
                    log(format!("Revising proposed bindings · {error}"));
                    input["rejected"] = json!(review.text);
                    input["error"] = json!(error.to_string());
                    // @arch step generate 55: opt invalid binding proposals
                    // @arch step generate 56: spec -> inference: request a corrected review with the original source
                    review = ask(g, m, Task::Inspect, input, &log, &delta).await?;
                    doc.apply_inspection(&phrases, &review.text)?
                    // @arch step generate 57: end
                }
            };
            refreshed_bindings = Some(doc.bindings.clone());
            request_id = review.request_id;
            log(format!("Inspect bindings · {notes}"));
            doc.progress.inspect(&doc.lean, notes);
            // @arch step generate 58: end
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
            // @arch step generate 59: opt the program has no current verdict
            // @arch step generate 60: spec -> lean: check the program before attempting a proof
            let check = lean::check(g, &doc.lean).await;
            if check.is_err() {
                goal = None
            }
            preflight = Some(check);
            // @arch step generate 61: end
        }
        if let Some(goal) = goal {
            let base = doc.clone();
            let passed = match &preflight {
                Some(Ok(output)) => output.clone(),
                _ => String::new(),
            };
            stage(Stage::Proof);
            log(format!("Proof · {}", goal.theorem));
            // @arch step generate 62: spec -> inference: attempt one open property about this implementation
            let r = ask(
                g,
                m,
                doc.proof_task(),
                doc.with_rust(json!({"history":context,"spec":doc.spec,
                "lean":doc.lean,"goal":goal,"bindings":doc.bindings}))?,
                &log,
                &delta,
            )
            .await;
            // @arch step generate 65: inference --> spec: one theorem or a blocker
            match r {
                Ok(r) => {
                    request_id = r.request_id;
                    if let Some(reason) = r.text.trim().strip_prefix("OPEN ") {
                        let reason = doc.progress.block(&goal, &doc.lean, reason);
                        log(format!("Open · {reason}"));
                    } else {
                        match doc.with_proof(&goal, &r.text) {
                            Ok(code) => {
                                doc.lean = code;
                                stage(Stage::Lean);
                                log("03  Lean · whole file".into());
                                preflight = Some(
                                    prove(
                                        g, m, &base, &goal, r.text, &mut doc, passed, &log, &delta,
                                        &mut stage,
                                    )
                                    .await,
                                );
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
    // @arch step generate 70: spec -> lean: check the whole file
    let result = match preflight {
        Some(check) => check,
        None => {
            log("03  Lean · whole file".into());
            lean::check(g, &doc.lean).await
        }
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
        env: lean::environment(&doc.lean),
        refreshed_bindings,
        progress: doc.progress,
        claims,
        lean: doc.lean,
        compiled: result.is_ok(),
        diagnostics: result.unwrap_or_else(|e| clean(&format!("{e:#}"))),
        request_id,
        properties,
    })
}

// @arch node: Check a new proof, and give its failures back to the model that wrote it
/// Leaves the last attempt in `doc`. If the model finds that the property cannot be proved, the
/// program that passed before comes back, and the reason is kept as a blocker.
#[allow(clippy::too_many_arguments)]
async fn prove(
    g: &Gateway,
    m: &Model,
    base: &Document,
    goal: &progress::Goal,
    mut attempt: String,
    doc: &mut Document,
    passed: String,
    log: &impl Fn(String),
    delta: &impl Fn(&str),
    stage: &mut impl FnMut(Stage),
) -> Result<String> {
    let mut result = lean::check(g, &doc.lean).await;
    let repairs = if base.rust().is_some() {
        RUST_REPAIRS
    } else {
        REPAIRS
    };
    for round in 1..=repairs {
        let Err(e) = &result else { break };
        let error = format!("{e:#}");
        if !error.starts_with("Lean failed") {
            break;
        }
        stage(Stage::Proof);
        log(format!("× {error}"));
        log(format!(
            "Proof · {} · repair {round}/{repairs}",
            goal.theorem
        ));
        let data = base.with_rust(
            json!({"spec":base.spec,"lean":base.lean,"goal":goal,"bindings":base.bindings,
            "attempt":attempt,"failures":impact::failures(doc, &error)}),
        )?;
        // @arch step generate 72: opt Lean rejects the new proof, at most twice, or eight times about Rust
        // @arch step generate 73: spec -> inference: repair the proof from its located failures
        // @arch step generate 74: end
        let next = match ask(g, m, base.proof_task(), data, log, delta).await {
            Ok(r) => r.text,
            Err(e) => {
                log(format!("Proof still open · {e:#}"));
                break;
            }
        };
        if let Some(reason) = next.trim().strip_prefix("OPEN ") {
            doc.lean.clone_from(&base.lean);
            let reason = doc.progress.block(goal, &base.lean, reason);
            log(format!("Open · {reason}"));
            return Ok(passed);
        }
        match base.with_proof(goal, &next) {
            Ok(code) => doc.lean = code,
            Err(e) => {
                log(format!("Open · {e}"));
                break;
            }
        }
        attempt = next;
        stage(Stage::Lean);
        log("03  Lean · whole file".into());
        result = lean::check(g, &doc.lean).await;
    }
    result
}

// @arch node: Write current links into a spec file without opening the editor
// @arch io worktree: Reads and replaces the spec JSON
fn sync_file(path: &Path) -> Result<String> {
    let old = Document::parse(&read_file(path)?)?;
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
        let mut d = {
            let mut data = Vec::new();
            io::stdin()
                .take(read::LIMIT as u64)
                .read_to_end(&mut data)?;
            Document::parse(&data)?
        };
        let mut flow = Workflow::resume(&d);
        let result = evaluate(
            Path::new("."),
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
        report["model"] = json!(inference::label());
        println!("{report}");
        return Ok(());
    }
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "spec requires a terminal or --batch"
    );
    view::run(file).await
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
    fn a_doc_comment_joined_by_an_escaped_break_is_split() {
        let broken = "/-- A side. -/\\ninductive Side where -- @spec sides\n  | heads\n  | tails\n\n/-- Count. -/\\ndef n : Nat := 1 -- @spec one";
        assert_eq!(
            source(broken).unwrap(),
            "/-- A side. -/\ninductive Side where -- @spec sides\n  | heads\n  | tails\n\n/-- Count. -/\ndef n : Nat := 1 -- @spec one"
        );
        // Every other backslash is left alone: string escapes, and \\n not after a comment.
        let fine = "def s := \"a\\nb\" -- @spec s\ndef t := '\\n'";
        assert_eq!(source(fine).unwrap(), fine);
        assert_eq!(repair_breaks(fine), None);
        // A saved spec with the damage is repaired by sync, and its declarations come back.
        let mut doc = Document {
            spec: "sides and one".into(),
            lean: broken.into(),
            ..Default::default()
        };
        assert!(doc
            .declarations()
            .iter()
            .all(|d| d.name != "Side" && d.name != "n"));
        doc.sync();
        assert!(!doc.lean.contains("-/\\n"));
        let names: Vec<_> = doc.declarations().into_iter().map(|d| d.name).collect();
        assert!(
            names.contains(&"Side".to_string()) && names.contains(&"n".to_string()),
            "{names:?}"
        );
    }
    #[test]
    fn malformed_reply_does_not_replace_draft() {
        assert!(source("```lean\nexample : False := by").is_err());
        assert_eq!(source("```lean\ndef n := 1\n```").unwrap(), "def n := 1");
    }
}

#[cfg(test)]
mod read_tests {
    use super::*;
    use read::Verdict;

    fn accepts(data: &[u8]) -> bool {
        matches!(read::check(data), Verdict::Accept)
    }

    #[test]
    fn the_reader_agrees_with_serde_on_small_changes_to_real_specs() {
        let seeds: [&[u8]; 4] = [
            include_bytes!("../../examples/partial.spec.json"),
            include_bytes!("../../examples/retry.spec.json"),
            br#"[0,-0.5e+10,1E3,true,false,null,"\u00e9\n\\",{},[],{"a":{"b":[[]]}}]"#,
            "[\"é∀\u{d7ff}\u{e000}😀\u{10ffff}\", 2.50]".as_bytes(),
        ];
        let bytes =
            b"{}[]\",:\\ue0123.+-tfnlx \n\x01\x80\x8f\x90\x9f\xa0\xbf\xc1\xc2\xe0\xed\xf0\xf4\xf5";
        // A fixed xorshift, so a failure repeats.
        let mut x = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as usize
        };
        let mut accepted = 0;
        for round in 0..40_000 {
            // The small seeds change shape more often, and run faster.
            let mut data = seeds[if round % 20 == 0 {
                round / 20 % 2
            } else {
                2 + round % 2
            }]
            .to_vec();
            for _ in 0..next(4) {
                if data.is_empty() {
                    break;
                }
                let at = next(data.len());
                match next(4) {
                    0 => data[at] = bytes[next(bytes.len())],
                    1 => data.insert(at, bytes[next(bytes.len())]),
                    2 => {
                        data.remove(at);
                    }
                    _ => data.truncate(at + 1),
                }
            }
            // serde also refuses lone surrogates and numbers too large for f64.
            let serde = serde_json::from_slice::<Value>(&data);
            let theirs = match &serde {
                Ok(_) => true,
                Err(e) if e.to_string().contains("out of range") => continue,
                Err(e) if e.to_string().contains("surrogate") => continue,
                Err(e) if e.to_string().contains("hex escape") => continue,
                Err(_) => false,
            };
            assert_eq!(
                accepts(&data),
                theirs,
                "{:?} {serde:?}",
                String::from_utf8_lossy(&data)
            );
            accepted += usize::from(theirs);
        }
        assert!(accepted > 5_000, "{accepted}");
    }

    #[test]
    fn size_and_depth_are_limited_before_parsing() {
        let nested = |n: usize| [vec![b'['; n], vec![b']'; n]].concat();
        assert!(accepts(&nested(64)));
        assert!(matches!(read::check(&nested(65)), Verdict::TooDeep(64)));
        assert!(matches!(
            read::check(&vec![b'['; 1 << 20]),
            Verdict::TooDeep(64)
        ));
        let mut full = vec![b' '; read::LIMIT - 1];
        full[0] = b'0';
        assert!(accepts(&full));
        full.push(b' ');
        assert!(matches!(read::check(&full), Verdict::TooLarge));
        let error = |data: &[u8]| Document::parse(data).err().unwrap().to_string();
        assert!(error(&full).contains("64 MiB"));
        assert_eq!(error(b"{\n \"spec\": x}"), "Line 2 is not valid JSON");
        assert_eq!(
            error(b"{\n \"spec\": \"\xff\"}"),
            "Line 2 is not valid JSON"
        );
        assert!(error(b"").contains("ends in the middle"));
        assert!(error(b"{\"spec\":").contains("ends in the middle"));
    }

    #[test]
    fn an_oversized_file_is_refused_without_reading_all_of_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.spec.json");
        std::fs::File::create(&path)
            .unwrap()
            .set_len(1 << 40)
            .unwrap();
        assert_eq!(read_file(&path).unwrap().len(), read::LIMIT);
        assert!(Document::read(&path).is_err());
    }

    /// What Endo does with a spec right after reading it, for files that no Endo wrote.
    #[test]
    fn damaged_documents_do_not_break_what_comes_after_the_reader() {
        let seeds: [Value; 2] = [
            serde_json::from_slice(include_bytes!("../../examples/partial.spec.json")).unwrap(),
            serde_json::from_slice(include_bytes!("../../examples/retry.spec.json")).unwrap(),
        ];
        let texts = [
            "",
            "∀ é",
            "\n",
            "-- @spec ",
            "theorem",
            "def x -- @spec x",
            "example",
            "-/\\n",
            "’",
        ];
        let mut x = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as usize
        };
        fn leaves(v: &Value, at: String, out: &mut Vec<String>) {
            match v {
                Value::Array(a) => {
                    for (i, v) in a.iter().enumerate() {
                        leaves(v, format!("{at}/{i}"), out);
                    }
                }
                Value::Object(o) => {
                    for (k, v) in o {
                        leaves(v, format!("{at}/{k}"), out);
                    }
                }
                _ => out.push(at),
            }
        }
        let mut parsed = 0;
        for round in 0..3_000 {
            let mut doc = seeds[round % 2].clone();
            let mut found = vec![];
            leaves(&doc, String::new(), &mut found);
            for _ in 0..=next(3) {
                let leaf = doc.pointer_mut(&found[next(found.len())]).unwrap();
                *leaf = match &*leaf {
                    Value::Number(_) => json!([0, 1, 7, 4_294_967_295, u64::MAX][next(5)]),
                    Value::String(s) if next(2) == 0 => {
                        let chars: Vec<char> = s.chars().collect();
                        let at = next(chars.len() + 1);
                        let mut s: String = chars[..at].iter().collect();
                        s.push_str(texts[next(texts.len())]);
                        s.extend(&chars[at..]);
                        json!(s)
                    }
                    Value::String(_) => json!(texts[next(texts.len())]),
                    Value::Bool(b) => json!(!b),
                    other => other.clone(),
                };
            }
            let Ok(mut doc) = Document::parse(&serde_json::to_vec(&doc).unwrap()) else {
                continue;
            };
            parsed += 1;
            doc.issues();
            doc.sync();
            doc.rows();
            doc.issues();
            doc.next_step();
            doc.unbound_phrases();
            doc.stale_declarations();
            doc.workflow_status();
            let _ = export::audit(&doc, true);
        }
        assert!(parsed > 1_000, "{parsed}");
    }
}
