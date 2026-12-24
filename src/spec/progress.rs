// @arch module core: Keep proposed readings of intent separate from the evidence Lean returned
use super::*;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

// @arch node: One exact phrase and either a proposed theorem or a question for the author
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Goal {
    pub phrase: String,
    pub property: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub theorem: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub question: String,
}

// @arch node: What would unblock a property: wordings that can be proved, and the Lean line that shows why
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub(super) struct Remedy {
    /// Each can replace the goal's phrase in the intent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wordings: Vec<String>,
    /// Text that occurs once in the Lean source, and what it shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<(String, String)>,
}

// @arch node: A phrase that needs the author: a question to answer or a property that cannot be proved
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Issue {
    /// Where the phrase is in the intent, in characters.
    pub span: std::ops::Range<usize>,
    pub phrase: String,
    /// The blocker or the question.
    pub reason: String,
    pub blocked: bool,
    pub wordings: Vec<String>,
    /// A zero-based Lean line and what it shows.
    pub note: Option<(usize, String)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub(super) struct Progress {
    #[serde(default)]
    intent_hash: String,
    #[serde(default)]
    pub goals: Vec<Goal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evidence: Option<Evidence>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub blockers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub remedies: BTreeMap<String, Remedy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    inspection: Option<(String, String)>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    bindings_reviewed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Evidence {
    lean_hash: String,
    env: String,
    compiled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end: Option<String>,
    subset: Vec<usize>,
}

#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub(super) enum State {
    Clarify,
    Open,
    Blocked,
    Review,
    Unchecked,
    Subset,
    Checked,
    Stale,
}

#[derive(Serialize)]
pub(super) struct Row<'a> {
    #[serde(flatten)]
    pub goal: &'a Goal,
    pub state: State,
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocker: Option<&'a str>,
}

impl Row<'_> {
    pub fn label(&self) -> String {
        let label = match self.state {
            State::Clarify => "Question",
            State::Open => "Open",
            State::Blocked => "Blocked",
            State::Review => "Review link",
            State::Unchecked => "Unchecked",
            State::Subset => "Subset only",
            State::Checked => "Lean checked",
            State::Stale => "Stale",
        };
        self.line
            .map_or_else(|| label.to_owned(), |l| format!("L{l} {label}"))
    }
    pub fn detail(&self) -> &str {
        self.blocker.unwrap_or(if self.goal.theorem.is_empty() {
            &self.goal.question
        } else {
            &self.goal.theorem
        })
    }
}

fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s))
}
pub(super) fn name_ok(s: &str) -> bool {
    s.starts_with(|c: char| c.is_alphabetic())
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '\'')
}

impl Progress {
    pub fn reinspect(&mut self) {
        self.invalidate();
        self.intent_hash.clear();
    }
    pub fn invalidate(&mut self) {
        self.evidence = None;
        self.inspection = None;
        self.bindings_reviewed = false;
        self.blockers.clear();
        self.remedies.clear();
    }
    // @arch node: Keep the reason a property is blocked, and only the wordings and evidence that fit this draft
    /// `reply` is what the model wrote after OPEN. Returns the reason.
    pub fn block(&mut self, goal: &Goal, lean: &str, reply: &str) -> String {
        let mut reason = vec![];
        let mut remedy = Remedy::default();
        let (mut quote, mut shows) = (String::new(), String::new());
        let mut tagged = false;
        for line in clean(reply).lines() {
            let line = line.trim();
            let tag = |name: &str| {
                line.strip_prefix(name)
                    .filter(|s| s.starts_with([' ', ':']))
                    .map(|s| s.trim_start_matches(':').trim().to_owned())
            };
            if let Some(s) = tag("REWORD") {
                let s = s.trim_matches(['"', '“', '”']).trim().to_owned();
                if !s.is_empty() && s != goal.phrase && !remedy.wordings.contains(&s) {
                    remedy.wordings.push(s);
                }
            } else if let Some(s) = tag("SEE") {
                quote = s.trim_matches('`').trim().to_owned();
            } else if let Some(s) = tag("SHOWS") {
                shows = s;
            } else {
                if !tagged {
                    reason.push(line.to_owned());
                }
                continue;
            }
            tagged = true;
        }
        remedy.wordings.truncate(3);
        if !quote.is_empty() && !shows.is_empty() && lean.matches(&quote).count() == 1 {
            remedy.evidence = Some((quote, shows));
        }
        let mut reason = reason.join("\n").trim().to_owned();
        if reason.is_empty() {
            reason = "No reason was given".into();
        }
        self.blockers.insert(goal.theorem.clone(), reason.clone());
        self.remedies.remove(&goal.theorem);
        if remedy != Remedy::default() {
            self.remedies.insert(goal.theorem.clone(), remedy);
        }
        reason
    }
    pub fn unblock(&mut self, theorem: &str) {
        self.blockers.remove(theorem);
        self.remedies.remove(theorem);
    }
    /// Forget the wordings for which `drop` holds. True if there were any.
    pub fn drop_wordings(&mut self, drop: impl Fn(&str) -> bool) -> bool {
        let mut changed = false;
        for r in self.remedies.values_mut() {
            let n = r.wordings.len();
            r.wordings.retain(|w| !drop(w));
            changed |= r.wordings.len() != n;
        }
        self.remedies.retain(|_, r| *r != Remedy::default());
        changed
    }
    pub fn inspect(&mut self, lean: &str, notes: String) {
        self.bindings_reviewed = true;
        self.inspection = Some((digest(lean), notes));
    }
    // Older saved inspections only described missing bindings.
    pub fn needs_binding_review(&self) -> bool {
        self.inspection.is_some() && !self.bindings_reviewed
    }
    pub fn inspection(&self, lean: &str) -> Option<&str> {
        self.inspection
            .as_ref()
            .filter(|(h, _)| *h == digest(lean))
            .map(|(_, s)| s.as_str())
    }
    pub fn empty(&self) -> bool {
        self.goals.is_empty() && self.evidence.is_none()
    }
    pub fn matches(&self, spec: &str) -> bool {
        !self.goals.is_empty() && self.intent_hash == digest(spec)
    }
    pub fn propose(spec: &str, raw: &str) -> Result<Self> {
        let raw = raw.trim();
        let body = raw
            .strip_prefix("```json")
            .and_then(|s| s.strip_suffix("```"))
            .unwrap_or(raw);
        let goals: Vec<Goal> =
            serde_json::from_str(body).context("Expected a list of proposed properties")?;
        ensure!(!goals.is_empty(), "No properties proposed");
        let mut names = BTreeSet::new();
        for g in &goals {
            ensure!(
                !g.property.trim().is_empty()
                    && !g.phrase.trim().is_empty()
                    && !g.phrase.contains('\n')
                    && spec.contains(&g.phrase),
                "Expected an exact quote from one line, got {:?}",
                g.phrase
            );
            ensure!(
                if g.theorem.is_empty() {
                    !g.question.trim().is_empty()
                } else {
                    g.question.is_empty() && name_ok(&g.theorem) && names.insert(&g.theorem)
                },
                "Give each property a unique theorem name or one clarification question"
            );
        }
        Ok(Self {
            intent_hash: digest(spec),
            goals,
            ..Default::default()
        })
    }
    pub fn record(&mut self, lean: &str, compiled: Option<bool>, subset: Vec<usize>) {
        if self.goals.is_empty() {
            return;
        }
        self.evidence = compiled.map(|compiled| Evidence {
            lean_hash: digest(lean),
            env: lean::environment(lean),
            compiled: Some(compiled),
            end: None,
            subset,
        });
    }
    // @arch node: A worker memory stop belongs to this source and environment and carries no verdict
    pub fn record_result(
        &mut self,
        lean: &str,
        result: &Result<String>,
        subset: Vec<usize>,
    ) -> Option<bool> {
        let verdict = match result {
            Ok(_) => Some(true),
            Err(e) if e.to_string().starts_with("Lean failed") => Some(false),
            Err(e) if e.is::<lean::MemoryStop>() && !self.goals.is_empty() => {
                self.evidence = Some(Evidence {
                    lean_hash: digest(lean),
                    env: lean::environment(lean),
                    compiled: None,
                    end: Some("memory".into()),
                    subset: vec![],
                });
                return None;
            }
            Err(_) => None,
        };
        self.record(lean, verdict, subset);
        verdict
    }
    pub fn memory_stop(&self, lean: &str) -> bool {
        self.current(lean)
            .is_some_and(|e| e.end.as_deref() == Some("memory"))
    }
    fn current(&self, lean: &str) -> Option<&Evidence> {
        self.evidence
            .as_ref()
            .filter(|e| e.env == lean::environment(lean) && e.lean_hash == digest(lean))
    }
    pub fn checked(&self, lean: &str) -> Option<bool> {
        self.current(lean).and_then(|e| e.compiled)
    }
}

impl Document {
    // @arch node: Place every blocker and open question on its phrase, blockers first
    pub fn issues(&self) -> Vec<Issue> {
        let mut issues: Vec<_> = self
            .rows()
            .into_iter()
            .filter_map(|r| {
                let blocked = match r.state {
                    State::Blocked => true,
                    State::Clarify => false,
                    _ => return None,
                };
                let at = self.spec.find(&r.goal.phrase)?;
                let start = self.spec[..at].chars().count();
                let remedy = blocked
                    .then(|| self.progress.remedies.get(&r.goal.theorem))
                    .flatten();
                // The source may have changed since. Show evidence only where it still is.
                let note = remedy
                    .and_then(|r| r.evidence.as_ref())
                    .and_then(|(quote, shows)| {
                        let at = self.lean.find(quote)?;
                        (self.lean.rfind(quote) == Some(at))
                            .then(|| (self.lean[..at].matches('\n').count(), shows.clone()))
                    });
                Some(Issue {
                    span: start..start + r.goal.phrase.chars().count(),
                    phrase: r.goal.phrase.clone(),
                    reason: r.detail().to_owned(),
                    blocked,
                    wordings: remedy.map(|r| r.wordings.clone()).unwrap_or_default(),
                    note,
                })
            })
            .collect();
        issues.sort_by_key(|i| !i.blocked);
        issues
    }
    // @arch node: Match an obligation to one named theorem and its exact intent link
    pub fn rows(&self) -> Vec<Row<'_>> {
        if self.progress.goals.is_empty() {
            return vec![];
        }
        let ds = self.declarations();
        let current = self.progress.matches(&self.spec);
        let evidence = self.progress.current(&self.lean);
        self.progress
            .goals
            .iter()
            .map(|goal| {
                let mut found = ds.iter().filter(|d| d.name == goal.theorem);
                let decl = found.next();
                let line = decl.map(|d| d.line + 1);
                let blocker = self
                    .progress
                    .blockers
                    .get(&goal.theorem)
                    .map(String::as_str)
                    .filter(|_| current && decl.is_none());
                let state = if !current {
                    State::Stale
                } else if goal.theorem.is_empty() {
                    State::Clarify
                } else if let Some(d) = decl {
                    let linked = d.links.iter().any(|r| {
                        self.spec
                            .chars()
                            .skip(r.start)
                            .take(r.len())
                            .eq(goal.phrase.chars())
                    });
                    if !name_ok(&goal.theorem)
                        || found.next().is_some()
                        || !linked
                        || !matches!(d.kind.as_str(), "theorem" | "lemma")
                    {
                        State::Review
                    } else if let Some(e) = evidence {
                        if e.compiled == Some(true) {
                            State::Checked
                        } else if e.subset.contains(&(d.line + 1)) {
                            State::Subset
                        } else {
                            State::Unchecked
                        }
                    } else {
                        State::Unchecked
                    }
                } else if blocker.is_some() {
                    State::Blocked
                } else {
                    State::Open
                };
                Row {
                    goal,
                    state,
                    line,
                    blocker,
                }
            })
            .collect()
    }
    pub fn next_goal(&self) -> Option<&Goal> {
        let rows = self.rows();
        if self.progress.memory_stop(&self.lean)
            || self.progress.checked(&self.lean) == Some(false)
            || rows
                .iter()
                .any(|r| matches!(r.state, State::Review | State::Unchecked))
        {
            return None;
        }
        rows.into_iter()
            .find(|r| r.state == State::Open)
            .map(|r| r.goal)
    }
    pub fn next_step(&self) -> String {
        let rows = self.rows();
        if rows.is_empty() {
            return if self.spec.trim().is_empty() {
                "Write the intent first".into()
            } else {
                "^R propose properties".into()
            };
        }
        if !self.progress.matches(&self.spec) {
            return "Intent changed · ^R revisit properties".into();
        }
        if self.progress.memory_stop(&self.lean) {
            return "Lean ran out of memory · ^J simplify the proof before checking again".into();
        }
        if self.progress.checked(&self.lean) == Some(false) {
            return "Lean failed · /fix repairs the first error".into();
        }
        if let Some(row) = rows.iter().find(|r| r.state == State::Review) {
            return format!("Review link · {}", row.goal.theorem);
        }
        if let Some(row) = rows.iter().find(|r| r.state == State::Unchecked) {
            return format!("^D check {}", row.goal.theorem);
        }
        if let Some(row) = rows.iter().find(|r| r.state == State::Open) {
            return format!("^R next · {}", row.goal.property);
        }
        if let Some(row) = rows.iter().find(|r| r.state == State::Clarify) {
            return format!("Clarify · {}", row.goal.question);
        }
        if let Some(reason) = rows.iter().find_map(|r| r.blocker) {
            return format!("^U reword or ^J discuss · {reason}");
        }
        "Review theorem statements against the intent".into()
    }
    pub fn check_rows(&self) -> Vec<String> {
        let mut lines = vec![];
        for r in self.rows() {
            lines.push(clean(&format!(
                "{} · {}\n“{}” → {}",
                r.label(),
                r.detail(),
                r.goal.phrase,
                r.goal.property
            )));
        }
        if !lines.is_empty() {
            lines.push(clean(&self.next_step()));
        }
        lines
    }

    pub fn apply_outcome(&mut self, out: &Outcome) {
        if let Some(bindings) = &out.refreshed_bindings {
            self.bindings.clone_from(bindings);
        }
        self.lean = out.lean.clone();
        self.progress = out.progress.clone();
        self.sync();
    }
}

pub(super) fn validate_source(code: &str) -> Result<()> {
    let stripped = impact::code(code);
    let words = impact::words(&stripped);
    for word in [
        "sorry",
        "admit",
        "axiom",
        "unsafe",
        "extern",
        "implemented_by",
        "partial",
        "run_cmd",
        "native_decide",
        "macro",
        "elab",
        "initialize",
    ] {
        ensure!(!words.contains(word), "Unexpected {word} in generated Lean");
    }
    ensure!(
        !stripped.lines().any(|l| l.trim_start().starts_with('#')),
        "Unexpected command in generated Lean"
    );
    Ok(())
}
// A helper must not claim a phrase or change how the theorem's names and tactics are read.
fn helpers_only(helpers: &str) -> Result<()> {
    ensure!(
        !helpers.contains("-- @spec"),
        "Only the last theorem can be linked to the intent"
    );
    let code = impact::code(helpers);
    for attribute in code.split("@[").skip(1) {
        let name = attribute.split(']').next().unwrap_or_default().trim();
        ensure!(
            matches!(
                name,
                "step" | "simp" | "reducible" | "simp, step" | "step, simp"
            ),
            "Unexpected attribute @[{name}] in generated Lean"
        );
    }
    Ok(())
}
impl Document {
    pub fn with_proof(&self, goal: &Goal, reply: &str) -> Result<String> {
        let proof = source(reply)?;
        ensure!(!proof.starts_with("OPEN"), "{proof}");
        validate_source(&proof)?;
        let (helpers, proof) = if self.rust().is_some() {
            // Lemmas may come first. The theorem that is linked comes last.
            let at = proof
                .find(&format!("theorem {} ", goal.theorem))
                .filter(|at| *at == 0 || proof[..*at].ends_with('\n'))
                .with_context(|| format!("Expected theorem {} at column zero", goal.theorem))?;
            let (helpers, theorem) = proof.split_at(at);
            for line in impact::code(helpers).lines() {
                ensure!(
                    line.is_empty()
                        || line.starts_with(char::is_whitespace)
                        || ["theorem ", "def ", "@["]
                            .iter()
                            .any(|s| line.starts_with(s)),
                    "Expected only lemmas and definitions before the theorem, got {line}"
                );
            }
            helpers_only(helpers)?;
            (helpers.to_owned(), theorem.to_owned())
        } else {
            (String::new(), proof)
        };
        ensure!(
            proof
                .lines()
                .next()
                .and_then(|l| l.split_once("-- @spec "))
                .is_some_and(|(header, phrase)| header.starts_with("theorem ")
                    && phrase.trim() == goal.phrase),
            "Expected a theorem linked to the exact phrase"
        );
        ensure!(
            proof
                .lines()
                .skip(1)
                .all(|s| s.is_empty() || s.starts_with(char::is_whitespace)),
            "Expected one declaration with indented continuation lines"
        );
        let mut trial = self.clone();
        trial.lean.push_str("\n\n");
        trial.lean.push_str(&helpers);
        trial.lean.push_str(&proof);
        let ds = trial.declarations();
        let d = ds.last().context("Expected one theorem")?;
        ensure!(
            d.kind == "theorem"
                && d.name == goal.theorem
                && d.phrase == goal.phrase
                && !d.links.is_empty(),
            "Expected theorem {} linked to “{}”",
            goal.theorem,
            goal.phrase
        );
        Ok(trial.lean)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PLAN: &str = r#"[{"phrase":"zero","property":"returns zero","theorem":"zero_eq"},{"phrase":"print","property":"prints zero","theorem":"printed"},{"phrase":"print","property":"format","question":"Add a newline?"}]"#;
    fn draft() -> Document {
        let spec = "print zero";
        Document {
            spec: spec.into(),
            progress: Progress::propose(spec, PLAN).unwrap(),
            lean: "def zero : Nat := 0".into(),
            ..Default::default()
        }
    }
    #[test]
    fn a_proof_about_rust_may_bring_lemmas_but_no_other_commands() {
        let mut d = draft();
        d.lean = format!(
            "import Model -- @rust a.rs sha256:{}\nopen Aeneas\nnamespace a",
            "0".repeat(64)
        );
        let goal = d.next_goal().unwrap();
        let theorem = "theorem zero_eq : p := by -- @spec zero\n  exact h";
        let good = format!(
            "/-- Why. -/\ndef p : Prop := True\n\n@[step] theorem h : p := by\n  trivial\n\n{theorem}"
        );
        let code = d.with_proof(goal, &good).unwrap();
        assert!(code.starts_with(&d.lean) && code.ends_with(theorem));
        for bad in [
            format!("theorem h : True := trivial -- @spec zero\n{theorem}"),
            format!("@[implicit_reducible] theorem h : True := trivial\n{theorem}"),
            format!("@[simp, instance] def h := 1\n{theorem}"),
            format!("instance : Inhabited Nat := ⟨1⟩\n{theorem}"),
            format!("notation \"p\" => True\n{theorem}"),
            format!("end a\n{theorem}"),
            format!("{theorem}\ntheorem h : True := trivial"),
            "theorem other : True := by -- @spec zero\n  trivial".into(),
        ] {
            assert!(d.with_proof(goal, &bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn only_exactly_linked_named_theorems_advance() {
        let mut d = draft();
        let goal = d.next_goal().unwrap();
        for bad in [
            "example : zero = 0 := rfl -- @spec zero",
            "theorem zero_eq : True := by sorry -- @spec zero",
            "theorem zero_eq : True := by trivial -- @spec print",
            "theorem zero_eq : True := by trivial -- @spec zero\ndef extra := 1",
        ] {
            assert!(d.with_proof(goal, bad).is_err());
        }
        let code = d
            .with_proof(
                goal,
                "theorem zero_eq : zero = 0 := by -- @spec zero\n  rfl",
            )
            .unwrap();
        assert!(code.starts_with(&d.lean));
        d.lean = code;
        assert!(d.next_goal().is_none());
        d.progress.record(&d.lean, Some(false), vec![3]);
        assert_eq!(d.rows()[0].state, State::Subset);
        assert!(d.next_goal().is_none());
        d.progress.record(&d.lean, Some(true), vec![]);
        d.sync();
        let mut d = Document::parse(&serde_json::to_vec(&d).unwrap()).unwrap();
        assert_eq!(d.rows()[0].state, State::Checked);
        assert_eq!(d.next_goal().unwrap().theorem, "printed");
        d.progress
            .blockers
            .insert("printed".into(), "Requires an IO model".into());
        assert!(d.next_goal().is_none());
        assert_eq!(d.rows()[1].state, State::Blocked);
        assert!(d.next_step().contains("newline"));
        d.lean.push(' ');
        assert_eq!(d.rows()[0].state, State::Unchecked);
        d.spec.push('.');
        assert!(d.rows().iter().all(|r| r.state == State::Stale));
    }
    #[test]
    fn a_blocker_keeps_only_wordings_and_evidence_that_fit() {
        let mut d = draft();
        let goal = d.progress.goals[1].clone();
        let reply = "No IO model.\nOutput is an effect.\nREWORD print\nREWORD: “return”\n\
            REWORD return\nREWORD a\nREWORD b\nREWORD c\nSEE `zero : Nat`\nSHOWS only a number\nBye";
        let reason = d.progress.block(&goal, &d.lean, reply);
        assert_eq!(reason, "No IO model.\nOutput is an effect.");
        d.lean.insert_str(0, "-- moved\n");
        let v = d.issues();
        assert_eq!((v.len(), v[0].blocked, v[1].blocked), (2, true, false));
        assert_eq!((v[0].span.clone(), &v[0].reason), (0..5, &reason));
        assert_eq!(v[0].wordings, ["return", "a", "b"]);
        assert_eq!(v[0].note, Some((1, "only a number".into())));
        // It survives a save, and goes when its line or the intent does.
        d.sync();
        let mut d = Document::parse(&serde_json::to_vec(&d).unwrap()).unwrap();
        assert_eq!(d.issues(), v);
        d.lean = "def one := 1".into();
        assert_eq!(d.issues()[0].note, None);
        d.revise_intent("return zero".into());
        assert!(d.issues().is_empty() && d.progress.remedies.is_empty());
        // A plain reason still works, and replaces what was there.
        let mut d = draft();
        d.progress.block(&goal, "", "REWORD x");
        d.progress.block(&goal, "", "Why");
        assert_eq!(d.progress.blockers["printed"], "Why");
        assert!(d.progress.remedies.is_empty());
    }
    #[test]
    fn memory_stop_guides_repair_only_for_the_exact_source() {
        let mut d = draft();
        let err = Err(lean::MemoryStop("worker limit".into()).into());
        assert_eq!(d.progress.record_result(&d.lean, &err, vec![]), None);
        assert_eq!(d.progress.checked(&d.lean), None);
        assert!(d.next_step().contains("^J"));
        assert!(d.next_goal().is_none());
        d.lean.push(' ');
        assert!(!d.progress.memory_stop(&d.lean));
        assert!(d.next_goal().is_some());
        d.lean.pop();
        d.progress.record_result(&d.lean, &Ok("ok".into()), vec![]);
        assert_eq!(d.progress.checked(&d.lean), Some(true));
    }
    #[test]
    fn reject_guesswork_and_ambiguous_names() {
        for plan in [
            PLAN.replace("zero", "missing"),
            PLAN.replace("printed", "zero_eq"),
            PLAN.replace("printed", "a\" ,\"checked\":\"true"),
        ] {
            assert!(Progress::propose("print zero", &plan).is_err());
        }
        let mut d = draft();
        d.lean = "def zero_eq := 0 -- @spec zero".into();
        d.progress.record(&d.lean, Some(true), vec![]);
        assert_eq!(d.rows()[0].state, State::Review);
    }
}
