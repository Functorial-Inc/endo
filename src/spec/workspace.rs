// @arch module core: Give the agent the editor’s refinement, proof, binding and output actions
//! The editor records a chat turn as one revision. Local outputs persist beside the spec.
use super::*;
use crate::tools;
use suggest::Proposal;

const ROUNDS: usize = 24;

struct Hooks<'a> {
    path: &'a Path,
    model: &'a Model,
    stage: &'a (dyn Fn(Stage) + Sync),
    context: &'a str,
}

// @arch node: A question with everything in the editor that bears on it
pub(super) struct Question {
    pub text: String,
    /// The transcript of this branch, whichever agents wrote it.
    pub history: String,
    pub checked: Option<bool>,
    /// The last failed check, if nothing has passed since.
    pub failure: Option<String>,
    pub proposals: Vec<Proposal>,
    /// Who signs the replies.
    pub agent: &'static str,
}

pub(super) struct Answer {
    /// Wordings offered to the author, old ones that still apply included.
    pub proposals: Vec<Proposal>,
    pub text: String,
    pub doc: Document,
    /// The compiler's verdict on `doc`, or None if it has none.
    pub checked: Option<bool>,
    /// Links the user should look at again.
    pub review: Option<String>,
}

// @arch node: The working copy, and the document the turn began with
struct Workspace {
    original: Document,
    doc: Document,
    checked: Option<bool>,
    /// The output of the last failed check of this working copy.
    failure: Option<String>,
    proposals: Vec<Proposal>,
}

fn definitions() -> Value {
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({"type":"function","function":{"name":name,"description":description,
            "parameters":{"type":"object","properties":properties,
                "required":required,"additionalProperties":false}}})
    };
    let s = json!({"type":"string"});
    let n = json!({"type":"integer","minimum":1});
    let edits = json!({"type":"array","minItems":1,"items":{"type":"object",
        "properties":{"old":s,"new":s},"required":["old","new"],"additionalProperties":false}});
    json!([
        tool("lean_edit", "Edit the Lean file, then check all of it. Each old text must occur exactly once. An empty old appends new to the file. Either every edit applies or none does. Returns diagnostics and the affected intent phrases.",
            json!({"edits":edits}), &["edits"]),
        tool("intent_edit", "Edit the natural-language intent so that it matches a change of meaning the user asked for. Each old text must occur exactly once. Use workflow_reinspect to replace stale declarations and check the new bindings.",
            json!({"edits":edits,"reason":s}), &["edits","reason"]),
        tool("intent_propose", "Offer the author new wording for the intent without changing it: a clarification, a missing requirement, a limit the Lean already assumes, or a contradiction. It appears in their Suggestions box to accept or ignore. Call it again with the same old to offer an alternative, up to three for one phrase. old occurs exactly once in the intent, or is empty to append. Keep new short and in the author's voice. Say why in one sentence.",
            json!({"old":s,"new":s,"reason":s}), &["old","new","reason"]),
        tool("intent_link", "Bind an exact intent phrase to the declaration starting at a 1-based line of the current Lean file. Replaces broken bindings of that phrase or declaration. Give occurrence when the phrase repeats.",
            json!({"phrase":s,"line":n,"occurrence":n}), &["phrase","line"]),
        tool("lean_check", "Check the current Lean file. Give code to try a separate standalone snippet instead, for example with #check or exact?.",
            json!({"code":s}), &[]),
        tool("workflow_status","Inspect the actual stages, blockers, current goals and links, and output readiness. Does not modify the draft.",json!({}),&[]),
        tool("workflow_refine","Run the editor's Refine round. Revisit changed intent, inspect the existing program and links, check it, and attempt one eligible proof. Optionally choose an open or blocked theorem by its proposed name.",json!({"theorem":s}),&[]),
        tool("workflow_reinspect","Refresh properties and review existing source and bindings against intent before checking the program.",json!({}),&[]),
        tool("workflow_link","Associate a proposed theorem name with an existing theorem or lemma at a 1-based declaration line, bind its exact phrase and check the file. Only use after comparing the statement with the property.",json!({"theorem":s,"line":n,"occurrence":n}),&["theorem","line"]),
        tool("workflow_output","Only when the user requests local compilation, audit the current draft and lower to C or build a native CLI. Never runs the program. Report open obligations.",json!({"target":{"type":"string","enum":["lower","build"]}}),&["target"]),
        crate::nix::definition()
    ])
}

fn edits(args: &Value) -> Result<Vec<(String, String)>> {
    let list = args["edits"].as_array().context("expected edits")?;
    ensure!(!list.is_empty(), "expected at least one edit");
    list.iter()
        .map(|e| {
            let (old, new) = e["old"]
                .as_str()
                .zip(e["new"].as_str())
                .context("each edit needs old and new strings")?;
            Ok((old.to_owned(), clean(new).replace('\t', "  ")))
        })
        .collect()
}

fn replace(text: &mut String, old: &str, new: &str) -> Result<()> {
    if old.is_empty() {
        let kept = text.trim_end().len();
        text.truncate(kept);
        if kept > 0 {
            text.push_str("\n\n");
        }
        text.push_str(new);
        return Ok(());
    }
    let start = text
        .find(old)
        .filter(|&i| text.rfind(old) == Some(i))
        .with_context(|| {
            let found = if text.contains(old) {
                "more than once"
            } else {
                "nowhere"
            };
            format!("No edit applied. This text occurs {found}, expected exactly once:\n{old}")
        })?;
    text.replace_range(start..start + old.len(), new);
    Ok(())
}

fn diff(old: &str, new: &str) -> String {
    let d = similar::TextDiff::from_lines(old, new);
    let body = d
        .unified_diff()
        .context_radius(1)
        .missing_newline_hint(false)
        .to_string();
    format!("```diff\n{}\n```", body.trim_end())
}

/// The file without link annotations, which the compiler never sees.
fn unlinked(lean: &str) -> Vec<&str> {
    lean.split('\n')
        .map(|l| l.split_once("-- @spec ").map_or(l, |(a, _)| a).trim_end())
        .collect()
}

impl Workspace {
    /// Returns whether the compiler has to look at the file again.
    fn edit_lean(&mut self, list: &[(String, String)]) -> Result<bool> {
        let mut lean = self.doc.lean.clone();
        for (old, new) in list {
            replace(&mut lean, old, new)?;
        }
        ensure!(lean != self.doc.lean, "The edits change nothing");
        let (was, now) = (impact::code(&self.doc.lean), impact::code(&lean));
        let count = |s: &str, word: &str| {
            s.split(|c: char| !c.is_alphanumeric() && c != '_')
                .filter(|w| *w == word)
                .count()
        };
        for word in ["sorry", "admit", "axiom", "unsafe"] {
            ensure!(
                count(&now, word) <= count(&was, word),
                "No edit applied. Edits cannot add {word}"
            );
        }
        let recheck = self.checked.is_none() || unlinked(&lean) != unlinked(&self.doc.lean);
        if recheck {
            self.checked = None;
        }
        let before = self.doc.clone();
        self.doc.lean = lean;
        self.doc.follow_renames(&before);
        self.doc.sync();
        Ok(recheck)
    }

    fn edit_intent(&mut self, list: &[(String, String)]) -> Result<()> {
        let mut doc = self.doc.clone();
        for (old, new) in list {
            let mut spec = doc.spec.clone();
            replace(&mut spec, old, new)?;
            doc.revise_intent(spec);
        }
        ensure!(doc.spec != self.doc.spec, "The edits change nothing");
        ensure!(!doc.spec.trim().is_empty(), "The intent cannot be empty");
        self.checked = None;
        self.doc = doc;
        Ok(())
    }

    // @arch node: Keep an offered wording for the author, who decides in the suggestions box
    fn propose(&mut self, args: &Value) -> Result<String> {
        let field = |name: &str| clean(args[name].as_str().unwrap_or_default()).replace('\t', "  ");
        let offer = Proposal {
            old: field("old"),
            new: field("new").trim_end().to_owned(),
            reason: field("reason").replace('\n', " ").trim().to_owned(),
        };
        ensure!(!offer.reason.is_empty(), "Give a reason");
        ensure!(
            !(offer.old.is_empty() && offer.new.trim().is_empty()),
            "Nothing is proposed"
        );
        ensure!(
            offer.range(&self.doc.spec).is_some(),
            "old must occur exactly once in the intent, and new must change it"
        );
        self.proposals
            .retain(|p| p.old != offer.old || p.new != offer.new);
        // Alternatives for one phrase stand side by side. The oldest gives way to a fourth.
        let alike = |p: &Proposal| !p.old.is_empty() && p.old == offer.old;
        if self.proposals.iter().filter(|p| alike(p)).count() >= 3 {
            let oldest = self.proposals.iter().position(alike);
            self.proposals.remove(oldest.unwrap_or_default());
        }
        ensure!(
            self.proposals.len() < 5,
            "Five proposals are already waiting for the author"
        );
        let what = match (offer.old.as_str(), offer.new.as_str()) {
            ("", new) => format!("add “{}”", new.trim()),
            (old, "") => format!("remove “{old}”"),
            (old, new) => format!("“{old}” → “{new}”"),
        };
        let done = format!("{what}\n{}", offer.reason);
        self.proposals.push(offer);
        Ok(done)
    }

    fn link(&mut self, args: &Value) -> Result<String> {
        let phrase = args["phrase"].as_str().unwrap_or_default();
        ensure!(!phrase.trim().is_empty(), "expected a phrase");
        let starts: Vec<_> = self
            .doc
            .spec
            .match_indices(phrase)
            .map(|(i, _)| self.doc.spec[..i].chars().count())
            .collect();
        let start = match args["occurrence"].as_u64() {
            Some(n) => starts.get((n as usize).wrapping_sub(1)),
            None if starts.len() > 1 => {
                anyhow::bail!("The phrase occurs {} times. Give occurrence", starts.len())
            }
            None => starts.first(),
        };
        let start = *start.context("The intent does not contain that phrase there")?;
        let ds = self.doc.declarations();
        let d = args["line"]
            .as_u64()
            .and_then(|n| ds.iter().find(|d| d.line as u64 + 1 == n))
            .context("No declaration starts at that line")?;
        let mut link = Binding::new(&self.doc, start..start + phrase.chars().count(), d);
        ensure!(
            link.target(&self.doc, &ds).is_some(),
            "Ambiguous declaration. Give it a unique name"
        );
        let mut bindings: Vec<_> = self.doc.user_bindings().cloned().collect();
        let count = bindings.len();
        bindings.retain(|b| {
            let replaced = b.target(&self.doc, &ds).is_none()
                && (b.exact == link.exact
                    || (b.declaration == link.declaration && b.kind == link.kind));
            // The user's reading of a phrase outlives a renamed declaration.
            if replaced && b.exact == link.exact && link.interpretation.is_none() {
                link.interpretation = b.interpretation.clone();
            }
            !replaced
        });
        if bindings.len() == count && d.links.contains(&(link.start..link.end)) {
            return Ok("Already linked".into());
        }
        let done = format!("{phrase} → {}", d.name);
        bindings.push(link);
        self.doc.bindings = bindings;
        self.doc.sync();
        Ok(done)
    }

    // @arch node: Connect a proposal to one existing theorem without changing its statement
    fn link_goal(&mut self, args: &Value) -> Result<()> {
        ensure!(
            self.doc.progress.matches(&self.doc.spec),
            "Refresh properties with workflow_refine first"
        );
        let name = args["theorem"]
            .as_str()
            .context("expected proposed theorem name")?;
        let index = self
            .doc
            .progress
            .goals
            .iter()
            .position(|g| !name.is_empty() && g.theorem == name)
            .context("unknown proposal")?;
        let line = args["line"].as_u64().context("expected declaration line")?;
        let ds = self.doc.declarations();
        let d = ds
            .iter()
            .find(|d| d.line as u64 + 1 == line && matches!(d.kind.as_str(), "theorem" | "lemma"))
            .context("select a named theorem or lemma")?;
        ensure!(
            !self
                .doc
                .progress
                .goals
                .iter()
                .enumerate()
                .any(|(i, g)| i != index && g.theorem == d.name),
            "theorem is linked to another goal"
        );
        let mut links = args.clone();
        links["phrase"] = json!(self.doc.progress.goals[index].phrase);
        let original = self.doc.clone();
        self.link(&links)?;
        self.doc.progress.goals[index].theorem = d.name.clone();
        self.doc.progress.unblock(name);
        if self.doc.rows()[index].state == progress::State::Review {
            self.doc = original;
            anyhow::bail!("Ambiguous theorem or unresolved phrase")
        }
        Ok(())
    }

    // @arch node: Record only a whole-file Lean check as evidence on this draft
    async fn check(
        &mut self,
        g: &Gateway,
        log: &impl Fn(String),
        hooks: &Hooks<'_>,
        mut flow: Workflow,
    ) -> String {
        (hooks.stage)(Stage::Lean);
        // @arch step spec-chat 62: spec::workspace -> lean: check the whole working copy
        let result = lean::check(g, &self.doc.lean).await;
        self.checked = self
            .doc
            .progress
            .record_result(&self.doc.lean, &result, vec![]);
        let output = match result {
            Ok(s) => format!("✓ Lean passed\n{s}"),
            Err(e) if self.checked.is_none() => format!("× Lean gave no verdict · {e:#}"),
            Err(e) => format!("× {e:#}"),
        };
        flow.enter(Stage::Lean);
        flow.diagnostics = output.clone();
        if self.checked != Some(true) {
            flow.error = Some("Check needs attention".into());
        }
        flow.attach(&mut self.doc);
        log(output.clone());
        let before = self.failure.take();
        if self.checked != Some(false) {
            return output;
        }
        let mut told = tools::clip(output.clone());
        if let Some(before) = before {
            let now = lean::failures(&output);
            let new = lean::new_failures(&before, &output).len();
            let fixed = lean::failures(&before).len() + new - now.len();
            told.push_str(&format!(
                "\n\nSince the last failed check: {fixed} fixed, {new} new, {} left.",
                now.len()
            ));
        }
        // @arch step spec-chat 63: note spec::workspace: Each failure comes with its declaration, source line and intent
        told.push_str(&format!(
            "\nFailures by declaration. Repair the first. One with after may disappear with it:\n{}",
            json!(impact::failures(&self.doc, &output))
        ));
        self.failure = Some(output);
        told
    }

    fn review(&self) -> Option<String> {
        impact::review(&self.original, &self.doc, None)
    }

    /// The affected phrases since the turn began, as the model should read them.
    fn report(&self) -> String {
        let review = self.review().unwrap_or_else(|| {
            "Intent links: no linked statement, definition or phrase has changed.".into()
        });
        format!(
            "{review}\nCurrent obligations: {}\n{}",
            json!(self.doc.rows()),
            self.doc.next_step()
        )
    }

    // @arch node: Run one tool call on the working copy
    async fn call(
        &mut self,
        g: &Gateway,
        name: &str,
        args: &Value,
        log: &impl Fn(String),
        hooks: &Hooks<'_>,
    ) -> Result<String> {
        match name {
            // @arch step spec-chat 51: alt inspect or advance the workflow
            // @arch step spec-chat 52: spec::workspace -> spec: inspect, refine or revisit the working copy
            "workflow_status" => Ok(self.doc.workflow_status().to_string()),
            "workflow_refine" | "workflow_reinspect" => {
                log(format!("Workflow · {name}"));
                let mut input = self.doc.clone();
                if name == "workflow_reinspect" {
                    input.progress.reinspect();
                }
                if let Some(name) = args["theorem"].as_str() {
                    ensure!(
                        input.progress.matches(&input.spec),
                        "Refresh the changed intent first"
                    );
                    ensure!(
                        input.rows().iter().any(|r| r.goal.theorem == name
                            && matches!(r.state, progress::State::Open | progress::State::Blocked)),
                        "Select an open or blocked goal"
                    );
                    input.progress.unblock(name);
                    ensure!(input.next_goal().is_some(), "{}", input.next_step());
                    input.progress.goals.sort_by_key(|g| g.theorem != name);
                }
                let order = self.doc.progress.goals.clone();
                let mut flow = Workflow::resume(&self.doc);
                let result = evaluate_with(
                    hooks.path.parent().unwrap_or(Path::new(".")),
                    g,
                    Some(hooks.model),
                    input,
                    hooks.context.to_owned(),
                    log,
                    |_| {},
                    |s| {
                        flow.enter(s);
                        (hooks.stage)(s)
                    },
                )
                .await;
                let out = match result {
                    Ok(out) => out,
                    Err(e) => {
                        flow.error = Some(format!("{e:#}"));
                        flow.attach(&mut self.doc);
                        return Err(e);
                    }
                };
                self.doc.apply_outcome(&out);
                if args["theorem"].is_string() {
                    self.doc.progress.goals = order;
                }
                self.checked = self.doc.progress.checked(&self.doc.lean);
                flow.result(&out);
                flow.attach(&mut self.doc);
                Ok(json!({"workflow":self.doc.workflow_status(),"lean":self.doc.lean,"diagnostics":out.diagnostics}).to_string())
            }
            "workflow_link" => {
                log("Workflow · link theorem".into());
                (hooks.stage)(Stage::Bindings);
                self.link_goal(args)?;
                let mut flow = Workflow::resume(&self.doc);
                flow.enter(Stage::Bindings);
                let result = self.check(g, log, hooks, flow).await;
                Ok(format!("{result}\n{}", self.doc.workflow_status()))
            }
            // @arch step spec-chat 54: else local output requested
            // @arch step spec-chat 55: spec::workspace -> spec::native: audit and lower or build
            "workflow_output" => {
                log("Workflow · local audit".into());
                let target = match args["target"].as_str() {
                    Some("lower") => native::Target::C,
                    Some("build") => native::Target::Binary,
                    _ => anyhow::bail!("expected lower or build"),
                };
                let mut flow = Workflow::begin();
                flow.pending = Some(target);

                let result = native::build(hooks.path, &self.doc, target, |s| {
                    flow.enter(s);
                    (hooks.stage)(s)
                })
                .await;

                match result {
                    Ok(receipt) => {
                        log(format!(
                            "Local output · {}",
                            receipt.product(hooks.path).display()
                        ));
                        flow.output = Some(receipt);
                    }
                    Err(e) => {
                        log(format!("× Local output · {e:#}"));
                        flow.error = Some(format!("{e:#}"));
                    }
                }
                flow.attach(&mut self.doc);
                let mut status = self.doc.workflow_status();
                if let Some(output) = self.doc.current_flow().and_then(|w| w.output.as_ref()) {
                    status["product"] = json!(output.product(hooks.path));
                }
                Ok(status.to_string())
            }
            // @arch step spec-chat 60: else lean_edit, lean_check or workflow_link
            "lean_edit" => {
                let before = self.doc.lean.clone();
                (hooks.stage)(Stage::Inspect);
                log("Lean edit".into());
                let recheck = self.edit_lean(&edits(args)?)?;
                log(format!("Change\n{}", diff(&before, &self.doc.lean)));
                let result = if recheck {
                    self.check(g, log, hooks, Workflow::resume(&self.doc)).await
                } else {
                    let s = "✓ Links updated · the previous check still applies";
                    log(s.into());
                    s.into()
                };
                Ok(format!("{result}\n\n{}", self.report()))
            }
            // @arch step spec-chat 64: else intent_edit or intent_link
            // @arch step spec-chat 65: spec::workspace -> spec::workspace: change the copy, and list links to review
            "intent_edit" => {
                let before = self.doc.spec.clone();
                (hooks.stage)(Stage::Prepare);
                log("Intent edit".into());
                self.edit_intent(&edits(args)?)?;
                log(format!(
                    "{}\n{}",
                    clean(args["reason"].as_str().unwrap_or("Change")),
                    diff(&before, &self.doc.spec)
                ));
                log("✓ Intent updated".into());
                let broken: Vec<_> = self
                    .doc
                    .bindings
                    .iter()
                    .filter(|b| b.line.is_none())
                    .map(|b| {
                        let comment = if b.origin == Origin::Comment {
                            " (its -- @spec comment)"
                        } else {
                            ""
                        };
                        format!("`{}` → {}{comment}", b.exact, b.declaration)
                    })
                    .collect();
                let broken = if broken.is_empty() {
                    String::new()
                } else {
                    format!("\nBroken links: {}", broken.join(", "))
                };
                Ok(format!("Intent updated.{broken}\n\n{}", self.report()))
            }
            "intent_propose" => {
                log("Intent proposal".into());
                let done = self.propose(args)?;
                log(format!("✓ Offered · {done}"));
                Ok("The author sees this in Suggestions. The intent has not changed.".into())
            }
            "intent_link" => {
                (hooks.stage)(Stage::Bindings);
                log("Intent link".into());
                let done = self.link(args)?;
                log(format!("✓ {done}"));
                Ok(format!("{done}\n\n{}", self.report()))
            }
            "lean_check" => match args["code"].as_str() {
                None => {
                    log("03  Lean · whole file".into());
                    Ok(self.check(g, log, hooks, Workflow::resume(&self.doc)).await)
                }
                Some(code) => {
                    // Positions here do not refer to the open file.
                    log(format!(
                        "Tool · Lean snippet\n```lean\n{}\n```",
                        clean(code)
                    ));
                    let output = lean::check(g, code).await?;
                    log(format!("✓ Snippet passed\n{output}"));
                    Ok(tools::clip(output))
                }
            },
            "nix_check" => {
                log(format!(
                    "Tool · {}\n{}",
                    args["tool"].as_str().unwrap_or("verifier"),
                    args["code"].as_str().unwrap_or_default()
                ));
                // @arch step spec-chat 66: else nix_check
                // @arch step spec-chat 67: spec::workspace -> nix: check(tool, code)
                // @arch step spec-chat 68: end
                let output = crate::nix::check(g, args).await?;
                log(format!("✓ {output}"));
                Ok(output)
            }
            _ => anyhow::bail!("unknown tool {name}"),
        }
    }
}

// @arch node: Answer a chat message, editing the document if asked
// @arch sequence spec-chat: Asking the agent to change the spec
pub(super) async fn chat(
    path: &Path,
    stage: impl Fn(Stage) + Sync,
    doc: Document,
    question: Question,
    log: impl Fn(String),
    delta: impl Fn(&str),
) -> Result<Answer> {
    let g = Gateway::open(false)?;
    crate::backend::ready(&g, true)?;
    let m = inference::preferred(&g).await?;
    converse(&g, &m, doc, question, log, delta, path, &stage).await
}

// @arch node: The tool loop: up to 24 rounds that change only the working copy
#[allow(clippy::too_many_arguments)]
async fn converse(
    g: &Gateway,
    m: &Model,
    mut doc: Document,
    question: Question,
    log: impl Fn(String),
    delta: impl Fn(&str),
    path: &Path,
    stage: &(dyn Fn(Stage) + Sync),
) -> Result<Answer> {
    let hooks = Hooks {
        path,
        model: m,
        stage,
        context: &question.history,
    };
    let checked = question.checked;
    doc.sync();
    let mut active = doc.clone();
    active.retain_active_bindings();
    let status = match checked {
        Some(true) => "passed",
        Some(false) => "failed",
        None => "unchecked",
    };
    let mut proposals = question.proposals;
    proposals.retain(|p| p.range(&doc.spec).is_some());
    // Positions only mean something in the text that was checked.
    let failure = question.failure.filter(|_| checked != Some(true));
    let failures = match (&failure, checked) {
        (Some(output), Some(false)) => json!(impact::failures(&doc, output)),
        (Some(output), _) => json!({"before_the_latest_edits":tools::clip(output.clone())}),
        _ => json!([]),
    };
    let data = json!({"intent":doc.spec,"lean":doc.lean,"lean_status":status,"failures":failures,
        "declarations":impact::outline(&doc),"bindings":active.bindings,
        "workflow":doc.workflow_status(),"goals":doc.rows(),"next":doc.guidance(),"offered":proposals,"history":question.history,"question":commands::expand(&question.text)});
    // Without a translation on this machine, the agent can still talk about the rest.
    let data = doc.with_rust(data.clone()).unwrap_or(data);
    let mut messages = vec![
        json!({"role":"system","content":format!("{}\n{}",include_str!("chat.txt"),crate::nix::PROMPT)}),
        json!({"role":"user","content":data.to_string()}),
    ];
    let mut w = Workspace {
        original: doc.clone(),
        doc,
        checked,
        failure: failure.filter(|_| checked == Some(false)),
        proposals,
    };
    let mut small_steps = false;
    // @arch step spec-chat 30: loop until the agent answers without tools, at most 24 tool rounds
    for round in 0..=ROUNDS {
        let mut body = json!({"model":m.id,"max_tokens":m.max_output,"stream":true,
            "stream_options":{"include_usage":true},"messages":messages});
        if round < ROUNDS {
            body["tools"] = definitions();
        }
        let mut usage = None;
        // @arch step spec-chat 40: spec::workspace -> inference: the document, its outline and the conversation
        let result = m.complete(g, &body, &delta, &mut usage).await;
        if let Some(u) = usage {
            accounting::append(&m.id, u)?
        }
        // @arch step spec-chat 50: inference --> spec::workspace: text, or tool calls
        let text = match result {
            Err(e) if e.is::<inference::OutputLimit>() && !small_steps && round < ROUNDS => {
                small_steps = true;
                log("Output limit · retrying in smaller steps".into());
                messages[0]["content"] = json!(format!(
                    "{}\n{}\n{}",
                    include_str!("chat.txt"),
                    crate::nix::PROMPT,
                    inference::SMALL_STEP
                ));
                continue;
            }
            Ok(r) if !r.calls.is_empty() && round < ROUNDS => {
                if !r.text.trim().is_empty() {
                    log(signed(question.agent, &r.text));
                }
                let calls: Vec<_> = r
                    .calls
                    .iter()
                    .map(|c| {
                        json!({"id":c.id,"type":"function",
                            "function":{"name":c.name,"arguments":c.arguments}})
                    })
                    .collect();
                messages.push(json!({"role":"assistant","content":r.text,"tool_calls":calls}));
                for c in r.calls {
                    let result = match serde_json::from_str::<Value>(&c.arguments) {
                        Ok(args) => w.call(g, &c.name, &args, &log, &hooks).await,
                        Err(_) => Err(anyhow::anyhow!("invalid tool arguments")),
                    };
                    let mut output = result.unwrap_or_else(|e| {
                        let e = tools::clip(format!("{e:#}"));
                        log(format!("× {} · {e}", c.name));
                        format!("Error: {e}")
                    });
                    if round + 1 == ROUNDS {
                        output.push_str("\n\nNo tool calls remain. Give your final answer.");
                    }
                    messages.push(json!({"role":"tool","tool_call_id":c.id,"content":output}));
                }
                continue;
            }
            Ok(r) if !r.text.trim().is_empty() => r.text,
            // Finished edits are worth keeping. One undo removes them.
            other if w.doc != w.original => {
                let why = other.map_or_else(
                    |e| format!("{e:#}"),
                    |_| "the model returned no answer".into(),
                );
                format!("Stopped before a final answer: {why}\n\nThe edits made so far are in the document. Undo with Ctrl+Z.")
            }
            Ok(_) => anyhow::bail!("expected a text response"),
            Err(e) => return Err(e),
        };
        // @arch step spec-chat 70: end
        // @arch step spec-chat 80: spec::workspace --> spec::view: Answer with text, document, verdict and links to review
        w.proposals.retain(|p| p.range(&w.doc.spec).is_some());
        return Ok(Answer {
            proposals: w.proposals,
            text,
            review: impact::review(&w.original, &w.doc, None),
            checked: w.checked,
            doc: w.doc,
        });
    }
    unreachable!("the last round always returns")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn workspace() -> Workspace {
        let doc = Document {
            spec: "∀ runs, exit with 0 status".into(),
            lean: "def code := 0\ntheorem ok : code = 0 := by -- @spec 0 status\n  decideq".into(),
            ..Default::default()
        };
        Workspace {
            original: doc.clone(),
            doc,
            checked: Some(false),
            failure: None,
            proposals: vec![],
        }
    }
    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(a, b)| ((*a).into(), (*b).into()))
            .collect()
    }

    #[test]
    fn lean_edits_are_exact_atomic_and_safe() -> Result<()> {
        let mut w = workspace();
        for bad in [
            vec![("decideq", "rfl"), ("missing", "x")],
            vec![("code", "c")],
            vec![("decideq", "sorry")],
            vec![("", "axiom cheat : False")],
            vec![("decideq", "decideq")],
        ] {
            assert!(w.edit_lean(&pairs(&bad)).is_err(), "{bad:?}");
            assert!(w.doc == w.original && w.checked == Some(false));
        }
        assert!(!w.edit_lean(&pairs(&[("-- @spec 0 status", "-- @spec exit")]))?);
        assert_eq!(w.checked, Some(false));
        assert!(w.edit_lean(&pairs(&[("decideq", "rfl -- no sorry")]))?);
        assert_eq!(w.checked, None);
        w.edit_lean(&pairs(&[("", "def more := 1")]))?;
        assert!(w.doc.lean.ends_with("no sorry\n\ndef more := 1"));
        Ok(())
    }

    fn mine(w: &mut Workspace) -> &mut Binding {
        let mut all = w.doc.bindings.iter_mut();
        all.find(|b| b.origin == Origin::User).unwrap()
    }

    #[test]
    fn reworded_intent_flags_bindings_until_they_are_relinked() -> Result<()> {
        let mut w = workspace();
        let ds = w.doc.declarations();
        let mut b = Binding::new(&w.doc, 8..12, &ds[0]);
        assert_eq!(b.exact, "exit");
        b.interpretation = Some("the status".into());
        w.doc.bindings.push(b);
        w.original = w.doc.clone();
        w.edit_intent(&pairs(&[("∀ runs", "∀ valid runs")]))?;
        assert_eq!((mine(&mut w).start, mine(&mut w).review), (14, false));
        w.edit_intent(&pairs(&[("exit", "halt")]))?;
        assert!(mine(&mut w).review);
        assert!(w.report().contains("`exit` is no longer linked"));
        assert!(w.link(&json!({"phrase":"halt","line":9})).is_err());
        w.link(&json!({"phrase":"halt","line":1}))?;
        assert_eq!(w.doc.user_bindings().count(), 1);
        assert_eq!(mine(&mut w).exact, "halt");
        assert_eq!(mine(&mut w).interpretation, None);
        assert!(w.report().contains("`exit` is now `halt`"));
        // A rename keeps the phrase and the user's interpretation of it.
        mine(&mut w).interpretation = Some("stop".into());
        w.doc.lean = w.doc.lean.replace("code", "status");
        w.link(&json!({"phrase":"halt","line":1}))?;
        assert_eq!(w.doc.user_bindings().count(), 1);
        assert_eq!(mine(&mut w).declaration, "status");
        assert_eq!(mine(&mut w).interpretation.as_deref(), Some("stop"));
        Ok(())
    }

    /// A scripted gateway: each model request consumes one reply.
    async fn run(replies: Vec<Value>) -> Result<(Answer, Vec<Value>, Vec<String>)> {
        scripted(workspace(), replies).await
    }
    async fn scripted(
        w: Workspace,
        replies: Vec<Value>,
    ) -> Result<(Answer, Vec<Value>, Vec<String>)> {
        use axum::{extract::State, routing::post, Router};
        type Shared = Arc<Mutex<(std::vec::IntoIter<Value>, Vec<Value>)>>;
        async fn infer(State(s): State<Shared>, body: String) -> impl axum::response::IntoResponse {
            let mut s = s.lock().unwrap();
            s.1.push(serde_json::from_str(&body).unwrap());
            let reply = match s.0.next() {
                Some(v) => format!("data: {v}\n\ndata: [DONE]\n\n"),
                None => "data: {\"error\":\"offline\"}\n\n".into(),
            };
            ([("content-type", "text/event-stream")], reply)
        }
        async fn lean(body: String) -> String {
            let body: Value = serde_json::from_str(&body).unwrap();
            let bad = body["code"].as_str().unwrap().contains("decideq");
            let messages = if bad {
                json!([{"line":3,"col":2,"severity":"error","text":"unknown tactic"}])
            } else {
                json!([])
            };
            json!({"failed":bad,"messages":messages}).to_string()
        }
        let shared: Shared = Arc::new(Mutex::new((replies.into_iter(), vec![])));
        let app = Router::new()
            .route("/infer/v1/messages", post(infer))
            .route("/lean/v1/eval", post(lean))
            .with_state(shared.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let dir = tempfile::tempdir()?;
        let g = crate::auth::test_gateway(&listener, &dir, i64::MAX / 2);
        let server = tokio::spawn(async move { axum::serve(listener, app).await });
        let m: Model =
            serde_json::from_value(json!({"id":"test","window":200000,"max_output":1000,
            "price":{"input":1,"output":1,"cache_read":1,"cache_write":1}}))?;
        let logs = Mutex::new(vec![]);
        let answer = converse(
            &g,
            &m,
            w.doc,
            Question {
                text: "fix it".into(),
                history: String::new(),
                checked: w.checked,
                failure: w.failure,
                proposals: w.proposals,
                agent: "Test",
            },
            |s| logs.lock().unwrap().push(s),
            |_| {},
            &dir.path().join("test.spec.json"),
            &|_| {},
        )
        .await;
        server.abort();
        let seen = shared.lock().unwrap().1.clone();
        Ok((answer?, seen, logs.into_inner()?))
    }
    fn call(name: &str, args: Value) -> Value {
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c","function":
            {"name":name,"arguments":args.to_string()}}]},"finish_reason":"tool_calls"}]})
    }
    fn say(text: &str) -> Value {
        json!({"choices":[{"delta":{"content":text},"finish_reason":"stop"}]})
    }

    fn limited() -> Value {
        json!({"choices":[{"delta":{"content":"truncated garbage"},"finish_reason":"length"}]})
    }

    fn input(request: &Value) -> Value {
        serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap()
    }

    #[tokio::test]
    async fn limited_property_list_keeps_unicode_and_original_order() -> Result<()> {
        let mut w = ready()?;
        w.doc.spec = "return π\nprint ε".into();
        let (answer, seen, _) = scripted(
            w,
            vec![
                call("workflow_refine", json!({})),
                limited(),
                say(r#"[{"phrase":"π","question":"Which precision?","property":"return π"}]"#),
                say(r#"[{"phrase":"ε","question":"What tolerance?","property":"print ε"}]"#),
                say(r#"{"review":"Open questions","bindings":[]}"#),
                say("Reviewed."),
            ],
        )
        .await?;
        assert_eq!(input(&seen[2])["focus"], "return π");
        assert_eq!(input(&seen[3])["focus"], "print ε");
        assert_eq!(input(&seen[3])["completed"][0]["phrase"], "π");
        assert_eq!(answer.doc.progress.goals[1].phrase, "ε");
        Ok(())
    }

    #[tokio::test]
    async fn repeated_truncation_stops_at_the_worker_budget() -> Result<()> {
        let mut w = ready()?;
        w.doc.spec = "bounded task\n".repeat(1024);
        let mut replies = vec![call("workflow_refine", json!({}))];
        replies.extend(vec![limited(); 9]);
        replies.push(say("Stopped."));
        let (a, seen, _) = scripted(w, replies).await?;
        assert_eq!(seen.len(), 11);
        assert!(a
            .doc
            .workflow
            .unwrap()
            .error
            .unwrap()
            .contains("after 8 requests"));
        Ok(())
    }

    #[tokio::test]
    async fn truncated_review_splits_only_the_unfinished_phrases() -> Result<()> {
        let mut w = ready()?;
        w.doc.spec = "zero one two".into();
        let plan = json!([
            {"phrase":"zero","theorem":"is_zero","property":"returns zero"},
            {"phrase":"one","theorem":"is_one","property":"returns one"},
            {"phrase":"two","theorem":"is_two","property":"returns two"}
        ]);
        let bind = |phrase: &str, n: usize| {
            say(&json!({"review":phrase,"bindings":[
                {"phrase":phrase,"lean":format!("def {phrase} := {n}")}
            ]})
            .to_string())
        };
        let (a, seen, _) = scripted(
            w,
            vec![
                call("workflow_refine", json!({})),
                say(&plan.to_string()),
                limited(),
                bind("zero", 0),
                limited(),
                bind("one", 1),
                bind("two", 2),
                say("Reviewed."),
            ],
        )
        .await?;
        for (idx, phrases) in [
            (3, json!(["zero"])),
            (4, json!(["one", "two"])),
            (5, json!(["one"])),
            (6, json!(["two"])),
        ] {
            assert_eq!(input(&seen[idx])["unbound"], phrases);
            assert_eq!(seen[idx]["messages"].as_array().unwrap().len(), 2);
            assert!(seen[idx].get("tools").is_none());
            assert!(!seen[idx].to_string().contains("truncated garbage"));
        }
        assert_eq!(a.doc.bindings.len(), 3);
        assert_eq!(a.doc.lean.matches("def zero").count(), 1);
        assert!(a.doc.lean.starts_with("def code := 0"));
        assert_eq!(a.checked, Some(true));
        Ok(())
    }

    #[tokio::test]
    async fn split_program_and_fresh_proof_workers_produce_one_checked_result() -> Result<()> {
        let mut w = ready()?;
        w.doc.lean.clear();
        let core = "def code := 0 -- @spec 0 status";
        let (a, seen, _) = scripted(
            w,
            vec![
                call("workflow_refine", json!({})),
                limited(),
                say(core),
                say("def main : IO Unit := IO.println code -- @spec exit"),
                limited(),
                say("Use reflexivity."),
                say("theorem zero_status : code = 0 := by -- @spec 0 status\n  rfl"),
                say("Checked."),
            ],
        )
        .await?;
        assert_eq!(input(&seen[3])["core"], core);
        assert_eq!(input(&seen[6])["strategy"], "Use reflexivity.");
        assert!(input(&seen[6]).get("history").is_none());
        assert_eq!(a.doc.rows()[0].state, progress::State::Checked);
        assert!(a.doc.lean.contains("def main"));
        assert!(!a.doc.lean.contains("garbage"));
        Ok(())
    }

    #[tokio::test]
    async fn failed_second_half_does_not_commit_the_first() -> Result<()> {
        let mut w = ready()?;
        w.doc.spec = "one two".into();
        w.doc.lean = "def a := 0 -- @spec zero\ndef b := 3 -- @spec three".into();
        let old = w.doc.lean.clone();
        let (a, seen, _) = scripted(
            w,
            vec![
                call("workflow_refine", json!({})),
                say(r#"[{"phrase":"one","property":"one","theorem":"first"}]"#),
                limited(),
                say(r#"{"1":"def a := 1 -- @spec one"}"#),
                limited(),
                say("Use a literal"),
                limited(),
                say("Stopped."),
            ],
        )
        .await?;
        assert_eq!(a.doc.lean, old);
        assert_eq!(input(&seen[3])["stale_lines"], json!([1]));
        assert_eq!(input(&seen[4])["stale_lines"], json!([2]));
        assert!(a
            .doc
            .workflow
            .unwrap()
            .error
            .unwrap()
            .contains("output limit"));
        assert_eq!(seen.len(), 8);
        Ok(())
    }

    #[tokio::test]
    async fn chat_keeps_finished_edits_and_never_executes_truncated_calls() -> Result<()> {
        let mut cut = call(
            "lean_edit",
            json!({"edits":[{"old":"code","new":"discard"}]}),
        );
        cut["choices"][0]["finish_reason"] = json!("length");
        let (a, seen, _) = run(vec![
            call(
                "lean_edit",
                json!({"edits":[{"old":"decideq","new":"rfl"}]}),
            ),
            cut,
            say("Done."),
        ])
        .await?;
        assert_eq!(seen.len(), 3);
        assert!(seen[2]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains(inference::SMALL_STEP));
        assert_eq!(seen[1]["messages"][1], seen[2]["messages"][1]);
        assert!(!seen[2]["messages"][2].to_string().contains("discard"));
        assert!(a.doc.lean.contains("rfl") && !a.doc.lean.contains("discard"));
        assert!(run(vec![limited(), limited(), say("unreachable")])
            .await
            .is_err());
        Ok(())
    }

    #[tokio::test]
    async fn a_proof_repair_is_applied_checked_and_quiet() -> Result<()> {
        let (a, seen, logs) = run(vec![
            call("lean_edit", json!({"edits":[{"old":"nope","new":"rfl"}]})),
            call(
                "lean_edit",
                json!({"edits":[{"old":"decideq","new":"rfl"}]}),
            ),
            say("Fixed."),
        ])
        .await?;
        assert_eq!((a.text.as_str(), a.checked), ("Fixed.", Some(true)));
        assert!(a.doc.lean.ends_with("\n  rfl") && a.review.is_none());
        let data: Value =
            serde_json::from_str(seen[0]["messages"][1]["content"].as_str().unwrap())?;
        assert_eq!(data["declarations"][1]["intent"], json!(["0 status"]));
        assert_eq!(data["lean_status"], "failed");
        let error = seen[1]["messages"][3]["content"].as_str().unwrap();
        assert!(error.contains("nowhere"), "{error}");
        let ok = seen[2]["messages"][5]["content"].as_str().unwrap();
        assert!(
            ok.contains("Lean passed") && ok.contains("no linked statement"),
            "{ok}"
        );
        assert!(
            logs.iter().any(|s| s.contains("-  decideq\n+  rfl")),
            "{logs:?}"
        );
        Ok(())
    }

    #[tokio::test]
    async fn changed_meaning_warns_even_if_the_model_says_nothing_or_fails() -> Result<()> {
        let edit = || {
            call(
                "lean_edit",
                json!({"edits":[
                {"old":"def code := 0","new":"def code := 1"},
                {"old":"code = 0 := by","new":"code = 1 := by"},
                {"old":"decideq","new":"rfl"}]}),
            )
        };
        for (replies, text) in [
            (vec![edit(), say("Done.")], "Done."),
            (vec![edit()], "Stopped before a final answer"),
        ] {
            let (a, _, _) = run(replies).await?;
            assert!(a.text.starts_with(text), "{}", a.text);
            let review = a.review.unwrap();
            assert!(review.contains("text did not change"), "{review}");
            assert!(
                review.contains("`0 status` still reads the same"),
                "{review}"
            );
        }
        let (a, seen, _) = run(vec![
            edit(),
            call(
                "intent_edit",
                json!({"edits":[{"old":"0 status","new":"1 status"}],"reason":"asked"}),
            ),
            say("Done."),
        ])
        .await?;
        assert_eq!(a.doc.spec, "∀ runs, exit with 1 status");
        assert_eq!(a.checked, None);
        assert!(a.review.unwrap().contains("`0 status` is no longer linked"));
        let told = seen[2]["messages"][5]["content"].as_str().unwrap();
        assert!(told.contains("Broken links: `0 status`"), "{told}");
        assert!(a.doc.lean.contains("-- @spec 0 status"));
        Ok(())
    }

    fn ready() -> Result<Workspace> {
        let mut w = workspace();
        w.doc.lean = "def code := 0".into();
        w.doc.progress = progress::Progress::propose(
            &w.doc.spec,
            r#"[{"phrase":"0 status","property":"returns zero","theorem":"zero_status"}]"#,
        )?;
        w.doc.progress.record(&w.doc.lean, Some(true), vec![]);
        w.doc.sync();
        w.checked = Some(true);
        w.original = w.doc.clone();
        Ok(w)
    }

    #[tokio::test]
    async fn agent_recovers_a_missing_theorem_and_offers_the_pending_output() -> Result<()> {
        let w = ready()?;
        let (a, seen, _) = scripted(
            w,
            vec![
                call("workflow_output", json!({"target":"lower"})),
                call("workflow_status", json!({})),
                call("workflow_refine", json!({"theorem":"zero_status"})),
                say("theorem zero_status : code = 0 := by -- @spec 0 status\n  rfl"),
                say("Checked."),
            ],
        )
        .await?;
        assert_eq!(a.doc.rows()[0].state, progress::State::Checked);
        assert_eq!(a.doc.action(), Action::Lower);
        assert_eq!(
            a.doc.current_flow().unwrap().stages,
            [Stage::Prepare, Stage::Proof, Stage::Lean, Stage::Review]
        );
        let state: Value =
            serde_json::from_str(seen[1]["messages"][3]["content"].as_str().unwrap())?;
        assert_eq!(state["next_stage"], "Proof");
        assert_eq!(state["pending"], "C");
        assert!(state["error"]
            .as_str()
            .unwrap()
            .contains("No linked theorem"));
        Ok(())
    }

    #[tokio::test]
    async fn refine_repairs_its_own_proof_from_the_located_failure() -> Result<()> {
        let bad = "theorem zero_status : code = 0 := by -- @spec 0 status\n  decideq";
        let refine = || call("workflow_refine", json!({"theorem":"zero_status"}));
        let (a, seen, _) = scripted(
            ready()?,
            vec![
                refine(),
                say(bad),
                say(&bad.replace("decideq", "rfl")),
                say("Checked."),
            ],
        )
        .await?;
        let repair = input(&seen[2]);
        assert_eq!(repair["attempt"], bad);
        assert_eq!(repair["failures"][0]["declaration"], "zero_status");
        assert_eq!(repair["failures"][0]["intent"], json!(["0 status"]));
        assert!(!repair["lean"].as_str().unwrap().contains("theorem"));
        assert_eq!(a.doc.rows()[0].state, progress::State::Checked);
        assert_eq!(
            (a.checked, a.doc.lean.matches("theorem").count()),
            (Some(true), 1)
        );

        // A property that turns out false gives the working program back, with the reason.
        let (a, _, _) = scripted(
            ready()?,
            vec![
                refine(),
                say(bad),
                say("OPEN fails for code = 1\nREWORD return the given code\nSEE def code\nSHOWS it is fixed"),
                say("Open."),
            ],
        )
        .await?;
        assert_eq!(
            (a.checked, a.doc.lean.as_str()),
            (Some(true), "def code := 0")
        );
        assert_eq!(a.doc.progress.blockers["zero_status"], "fails for code = 1");
        let issue = &a.doc.issues()[0];
        assert_eq!(issue.wordings, ["return the given code"]);
        assert_eq!(issue.note, Some((0, "it is fixed".into())));

        // It stops after two repairs and leaves the last attempt to the author.
        let (a, seen, _) = scripted(
            ready()?,
            vec![refine(), say(bad), say(bad), say(bad), say("Stuck.")],
        )
        .await?;
        assert_eq!((a.checked, seen.len()), (Some(false), 5));
        assert!(a.doc.lean.contains("decideq"));
        Ok(())
    }

    #[tokio::test]
    async fn the_agent_sees_failures_and_proposes_without_editing_the_intent() -> Result<()> {
        let mut w = workspace();
        w.failure = Some("Lean failed\n3:2: error: unknown tactic".into());
        let offer = |old: &str, new: &str| {
            let args = json!({"old":old,"new":new,"reason":"Some runs get bad input"});
            call("intent_propose", args)
        };
        let (a, seen, logs) = scripted(
            w,
            vec![
                offer("missing", "x"),
                offer("∀ runs", "∀ valid runs"),
                call(
                    "lean_edit",
                    json!({"edits":[{"old":"decideq","new":"decideq -- again"}]}),
                ),
                say("Please decide."),
            ],
        )
        .await?;
        let asked = input(&seen[0]);
        assert_eq!(asked["failures"][0]["declaration"], "ok");
        assert_eq!(asked["failures"][0]["source"], "  decideq");
        let told = |n: usize, m: usize| seen[n]["messages"][m]["content"].as_str().unwrap();
        assert!(told(1, 3).contains("exactly once"), "{}", told(1, 3));
        assert!(told(2, 5).contains("has not changed"), "{}", told(2, 5));
        assert!(
            told(3, 7).contains("0 fixed, 0 new, 1 left"),
            "{}",
            told(3, 7)
        );
        assert_eq!(a.doc.spec, "∀ runs, exit with 0 status");
        assert_eq!(a.proposals.len(), 1);
        assert_eq!(a.proposals[0].range(&a.doc.spec), Some(0..6));
        assert!(logs.iter().any(|s| s.contains("“∀ runs” → “∀ valid runs”")));

        // After an edit by hand the old positions are not presented as current.
        let mut w = workspace();
        w.checked = None;
        w.failure = Some("Lean failed\n9:9: error: gone".into());
        let (_, seen, _) = scripted(w, vec![say("Hm.")]).await?;
        let asked = input(&seen[0]);
        assert!(asked["failures"]["before_the_latest_edits"].is_string());
        Ok(())
    }

    #[tokio::test]
    async fn appended_intent_binds_new_terms_then_resumes_proofs() -> Result<()> {
        let mut w = ready()?;
        w.doc.spec = "Write a fair coin toss".into();
        w.doc.lean =
            "def toss (bit : Bool) := bit -- @spec fair coin toss\ndef sampleSize := 1000".into();
        w.doc.sync();
        let old = w.doc.clone();
        let plan = json!([
            {"phrase":"after 1000 flips","property":"sample size","question":"Are tosses independent?"},
            {"phrase":"50% of the flips are head","property":"expected proportion","theorem":"expected_half"},
            {"phrase":"± ε","property":"tolerance","question":"Which probability bound?"}
        ]);
        let review = json!({"review":"A sample need not be balanced.","bindings":[
            {"phrase":"after 1000 flips","line":2},
            {"phrase":"50% of the flips are head","lean":"def balanced (heads : Nat) : Prop := 2 * heads = sampleSize"},
            {"phrase":"± ε","lean":"def within (heads ε : Nat) : Prop :=\n  heads ≤ sampleSize / 2 + ε ∧ sampleSize / 2 ≤ heads + ε"}
        ]});
        let (answer, seen, _) = scripted(w, vec![
            call("intent_edit",json!({"edits":[{"old":"coin toss","new":"coin toss and prove that after 1000 flips, 50% of the flips are head ± ε"}]})),
            call("workflow_refine",json!({})),
            say(&plan.to_string()),
            say(&review.to_string()),
            call("workflow_refine",json!({})),
            say("OPEN Need a probability model."),
            say("Reviewed."),
        ]).await?;
        let request: Value =
            serde_json::from_str(seen[3]["messages"][1]["content"].as_str().unwrap())?;
        assert_eq!(
            request["unbound"],
            json!(["after 1000 flips", "50% of the flips are head", "± ε"])
        );
        assert!(answer.doc.lean.starts_with(&old.lean));
        assert!(answer.doc.bindings.contains(&old.bindings[0]));
        for (phrase, name) in [
            ("after 1000 flips", "sampleSize"),
            ("50% of the flips are head", "balanced"),
            ("± ε", "within"),
        ] {
            assert!(answer
                .doc
                .bindings
                .iter()
                .any(|b| b.exact == phrase && b.declaration == name && b.line.is_some()));
        }
        assert_eq!(answer.doc.lean.matches("def balanced").count(), 1);
        assert_eq!(answer.checked, Some(true));
        assert_eq!(answer.doc.rows()[1].state, progress::State::Blocked);
        assert_eq!(answer.doc.rows()[2].state, progress::State::Clarify);
        Ok(())
    }

    #[tokio::test]
    async fn saved_prose_review_gets_a_binding_pass_even_after_a_failed_check() -> Result<()> {
        let mut w = ready()?;
        let mut saved = json!(w.doc);
        saved["progress"]["inspection"] = json!(["older source", "No binding yet."]);
        w.doc = serde_json::from_value(saved)?;
        w.doc.progress.record(&w.doc.lean, Some(false), vec![]);
        w.checked = Some(false);
        let (a, _, _) = scripted(
            w,
            vec![
                call("workflow_refine", json!({})),
                say(r#"{"review":"Bad line","bindings":[{"phrase":"0 status","line":999}]}"#),
                say(r#"{"review":"Proof open.","bindings":[{"phrase":"0 status","line":1}]}"#),
                say("Reviewed."),
            ],
        )
        .await?;
        assert!(!a.doc.progress.needs_binding_review());
        assert!(a
            .doc
            .bindings
            .iter()
            .any(|b| b.exact == "0 status" && b.line == Some(1)));
        assert_eq!(a.doc.rows()[0].state, progress::State::Open);
        Ok(())
    }

    #[tokio::test]
    async fn changed_requirement_replaces_only_stale_lean_before_inspection() -> Result<()> {
        let mut w = ready()?;
        w.doc.lean = "def code := 0 -- @spec 0 status\ntheorem zero_status : code = 0 := by -- @spec 0 status\n  decideq\ndef main := IO.println code -- @spec exit".into();
        let mut manual = Binding::new(&w.doc, 0..6, &w.doc.declarations()[2]);
        manual.interpretation = Some("all invocations".into());
        w.doc.bindings.push(manual);
        w.doc.sync();
        let (a, seen, _) = scripted(
            w,
            vec![
                call(
                    "intent_edit",
                    json!({"edits":[{"old":"0 status","new":"1 status"}],"reason":"change status"}),
                ),
                call("workflow_refine", json!({})),
                say(r#"[{"phrase":"1 status","theorem":"one_status","property":"returns one"}]"#),
                say(r#"{"1":"def code := 1 -- @spec 1 status","2":""}"#),
                say(r#"{"review":"Returns one, proof open.","bindings":[]}"#),
                say("Reviewed."),
            ],
        )
        .await?;
        let request: Value =
            serde_json::from_str(seen[3]["messages"][1]["content"].as_str().unwrap())?;
        assert_eq!(request["stale_lines"], json!([1, 2]));
        assert_eq!(
            a.doc.lean,
            "def code := 1 -- @spec 1 status\ndef main := IO.println code -- @spec exit"
        );
        assert_eq!(a.doc.bindings.len(), 3);
        assert!(a.doc.bindings.iter().all(|b| b.line.is_some()));
        let manual = a.doc.user_bindings().next().unwrap();
        assert_eq!(manual.line, Some(2));
        assert_eq!(manual.interpretation.as_deref(), Some("all invocations"));
        assert_eq!(a.checked, Some(true));
        assert_eq!(a.doc.route(), Stage::Proof);
        Ok(())
    }

    #[tokio::test]
    async fn intent_edit_revisits_source_links_and_lean_before_proof() -> Result<()> {
        let mut w = ready()?;
        w.doc.lean = "def code := 0 -- @spec 0 status".into();
        w.doc.sync();
        w.original = w.doc.clone();
        let (a,seen,_) = scripted(w,vec![
            call("intent_edit",json!({"edits":[{"old":"∀ runs","new":"∀ valid runs"}],"reason":"scope"})),
            call("workflow_status",json!({})),
            call("workflow_reinspect",json!({})),
            say(r#"[{"phrase":"0 status","theorem":"zero_status","property":"zero on valid runs"}]"#),
            say(r#"{"review":"The definition always returns zero.","bindings":[]}"#),
            say("Reviewed.")
        ]).await?;
        let stale: Value =
            serde_json::from_str(seen[2]["messages"][5]["content"].as_str().unwrap())?;
        assert_eq!(stale["next_stage"], "Prepare");
        assert_eq!(stale["goals"][0]["state"], "stale");
        let review: Value =
            serde_json::from_str(seen[4]["messages"][1]["content"].as_str().unwrap())?;
        assert_eq!(review["lean"], a.doc.lean);
        assert_eq!(review["bindings"][0]["exact"], "0 status");
        assert_eq!(
            a.doc.current_flow().unwrap().stages,
            [
                Stage::Prepare,
                Stage::Properties,
                Stage::Inspect,
                Stage::Bindings,
                Stage::Preflight,
                Stage::Lean,
                Stage::Review
            ]
        );
        assert_eq!(a.doc.route(), Stage::Proof);
        assert_eq!(a.checked, Some(true));
        Ok(())
    }

    #[tokio::test]
    async fn link_an_existing_lemma_without_renaming_or_trusting_a_definition() -> Result<()> {
        let mut w = ready()?;
        w.doc.lean.push_str("\nlemma existing : code = 0 := rfl");
        w.original = w.doc.clone();
        let original = w.doc.lean.clone();
        let (a, seen, _) = scripted(
            w,
            vec![
                call("workflow_link", json!({"theorem":"zero_status","line":1})),
                call("workflow_link", json!({"theorem":"zero_status","line":2})),
                say("Linked."),
            ],
        )
        .await?;
        assert!(seen[1]["messages"][3]["content"]
            .as_str()
            .unwrap()
            .contains("named theorem"));
        assert_eq!(a.doc.lean, original);
        assert_eq!(a.doc.rows()[0].goal.theorem, "existing");
        assert_eq!(a.doc.rows()[0].state, progress::State::Checked);
        Ok(())
    }
}
