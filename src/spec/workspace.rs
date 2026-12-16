// @arch module core: Let Ergo edit Lean, intent and links in one chat turn
//! Ergo's working copy of a document during one chat turn. Tools change only the
//! copy. The editor records the result as a single revision.
use super::*;
use crate::tools;

const ROUNDS: usize = 24;

pub(super) struct Answer {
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
        tool("intent_edit", "Edit the natural-language intent so that it matches a change of meaning the user asked for. Each old text must occur exactly once. The -- @spec comments of a reworded phrase follow it. Returns links that still need repair.",
            json!({"edits":edits,"reason":s}), &["edits","reason"]),
        tool("intent_link", "Bind an exact intent phrase to the declaration starting at a 1-based line of the current Lean file. Replaces broken bindings of that phrase or declaration. Give occurrence when the phrase repeats.",
            json!({"phrase":s,"line":n,"occurrence":n}), &["phrase","line"]),
        tool("lean_check", "Check the current Lean file. Give code to try a separate standalone snippet instead, for example with #check or exact?.",
            json!({"code":s}), &[]),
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
        self.doc.lean = lean;
        self.doc.sync();
        Ok(recheck)
    }

    fn edit_intent(&mut self, list: &[(String, String)]) -> Result<()> {
        let mut doc = self.doc.clone();
        for (old, new) in list {
            let mut spec = doc.spec.clone();
            replace(&mut spec, old, new)?;
            if let Some(lean) = binding::follow(&mut None, &doc, &spec) {
                doc.lean = lean;
            }
            binding::rebase(&mut doc.bindings, &doc.spec, &spec);
            doc.spec = spec;
        }
        ensure!(doc.spec != self.doc.spec, "The edits change nothing");
        ensure!(!doc.spec.trim().is_empty(), "The intent cannot be empty");
        self.doc = doc;
        self.doc.sync();
        Ok(())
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

    // @arch node: Record only a whole-file Lean check as evidence on this draft
    async fn check(&mut self, g: &Gateway, log: &impl Fn(String)) -> String {
        // @arch step spec-chat 62: spec::workspace -> lean: check the whole working copy
        let (checked, output) = match lean::check(g, &self.doc.lean).await {
            Ok(s) => (Some(true), format!("✓ Lean passed\n{s}")),
            Err(e) => {
                let e = format!("{e:#}");
                let verdict = e.starts_with("Lean failed").then_some(false);
                let unavailable = if verdict.is_none() {
                    "Lean gave no verdict · "
                } else {
                    ""
                };
                (verdict, format!("× {unavailable}{e}"))
            }
        };
        self.checked = checked;
        self.doc.progress.record(&self.doc.lean, checked, vec![]);
        log(output.clone());
        output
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
    ) -> Result<String> {
        match name {
            // @arch step spec-chat 60: alt lean_edit or lean_check
            "lean_edit" => {
                let before = self.doc.lean.clone();
                log("Lean edit".into());
                let recheck = self.edit_lean(&edits(args)?)?;
                log(format!("Change\n{}", diff(&before, &self.doc.lean)));
                let result = if recheck {
                    self.check(g, log).await
                } else {
                    let s = "✓ Links updated · the previous check still applies";
                    log(s.into());
                    s.into()
                };
                Ok(format!("{}\n\n{}", tools::clip(result), self.report()))
            }
            // @arch step spec-chat 64: else intent_edit or intent_link
            // @arch step spec-chat 65: spec::workspace -> spec::workspace: change the copy, and list links to review
            "intent_edit" => {
                let before = self.doc.spec.clone();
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
            "intent_link" => {
                log("Intent link".into());
                let done = self.link(args)?;
                log(format!("✓ {done}"));
                Ok(format!("{done}\n\n{}", self.report()))
            }
            "lean_check" => match args["code"].as_str() {
                None => {
                    log("03  Lean · whole file".into());
                    Ok(tools::clip(self.check(g, log).await))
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
// @arch sequence spec-chat: Asking Ergo to change the spec
pub(super) async fn chat(
    doc: Document,
    checked: Option<bool>,
    context: String,
    question: String,
    log: impl Fn(String),
    delta: impl Fn(&str),
) -> Result<Answer> {
    let g = Gateway::open(false)?;
    let m = inference::models(&g)
        .await?
        .into_iter()
        .find(|m| m.id == MODEL)
        .context("ergo-1.0 unavailable")?;
    converse(&g, &m, doc, checked, context, question, log, delta).await
}

// @arch node: The tool loop: up to 24 rounds that change only the working copy
#[allow(clippy::too_many_arguments)]
async fn converse(
    g: &Gateway,
    m: &Model,
    mut doc: Document,
    checked: Option<bool>,
    context: String,
    question: String,
    log: impl Fn(String),
    delta: impl Fn(&str),
) -> Result<Answer> {
    doc.sync();
    let mut active = doc.clone();
    active.retain_active_bindings();
    let status = match checked {
        Some(true) => "passed",
        Some(false) => "failed",
        None => "unchecked",
    };
    let data = json!({"intent":doc.spec,"lean":doc.lean,"lean_status":status,
        "declarations":impact::outline(&doc),"bindings":active.bindings,
        "goals":doc.rows(),"next":doc.next_step(),"history":context,"question":question});
    let mut messages = vec![
        json!({"role":"system","content":format!("{}\n{}",include_str!("chat.txt"),crate::nix::PROMPT)}),
        json!({"role":"user","content":data.to_string()}),
    ];
    let mut w = Workspace {
        original: doc.clone(),
        doc,
        checked,
    };
    // @arch step spec-chat 30: loop until Ergo answers without tools, at most 24 tool rounds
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
            Ok(r) if !r.calls.is_empty() && round < ROUNDS => {
                if !r.text.trim().is_empty() {
                    log(format!("Ergo\n{}", r.text));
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
                        Ok(args) => w.call(g, &c.name, &args, &log).await,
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
        return Ok(Answer {
            text,
            review: w.review(),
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
        let w = workspace();
        let answer = converse(
            &g,
            &m,
            w.doc,
            w.checked,
            String::new(),
            "fix it".into(),
            |s| logs.lock().unwrap().push(s),
            |_| {},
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
        assert_eq!(a.checked, Some(true));
        assert!(a.review.unwrap().contains("`0 status` is now `1 status`"));
        let told = seen[2]["messages"][5]["content"].as_str().unwrap();
        assert!(told.contains("`0 status` is now `1 status`"), "{told}");
        assert!(a.doc.lean.contains("-- @spec 1 status"));
        Ok(())
    }
}
