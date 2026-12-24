// @arch module core: Keep the actual path through a Lean refinement with its revision
use super::*;
use sha2::{Digest, Sha256};

// @arch node: Operations reported by the worker independently of transcript wording
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Stage {
    Prepare,
    Translate,
    Properties,
    Synthesis,
    Inspect,
    Bindings,
    Preflight,
    Proof,
    Lean,
    Isolate,
    Audit,
    Lower,
    Build,
    Review,
}

impl Stage {
    pub fn title(self) -> &'static str {
        match self {
            Self::Prepare => "Intent",
            Self::Translate => "Translate Rust",
            Self::Properties => "Properties",
            Self::Synthesis => "Lean source",
            Self::Inspect => "Inspect source",
            Self::Bindings => "Bindings",
            Self::Preflight => "Check program",
            Self::Proof => "Proof",
            Self::Lean => "Check file",
            Self::Isolate => "Isolate claims",
            Self::Audit => "Audit",
            Self::Lower => "Lower to C",
            Self::Build => "Build binary",
            Self::Review => "Developer review",
        }
    }
}

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Workflow {
    pub stages: Vec<Stage>,
    pub snapshot: String,
    pub error: Option<String>,
    pub diagnostics: String,
    pub claims: Vec<Check>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<native::Receipt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending: Option<native::Target>,
}

impl Document {
    pub(super) fn fingerprint(&self) -> String {
        format!(
            "{:x}",
            Sha256::digest(
                json!([
                    self.spec,
                    self.lean,
                    self.bindings,
                    self.progress,
                    lean::environment(&self.lean)
                ])
                .to_string()
            )
        )
    }
}

impl Workflow {
    pub fn resume(doc: &Document) -> Self {
        let mut flow = Self::begin();
        flow.pending = doc.workflow.as_ref().and_then(|w| w.pending);
        flow
    }
    pub fn begin() -> Self {
        let mut w = Self::default();
        w.enter(Stage::Prepare);
        w
    }
    // @arch states workflow: Following a Lean refinement
    // @arch node: Record stages as the worker enters them and collapse repeated subset checks
    pub fn enter(&mut self, next: Stage) {
        if self.stages.last() != Some(&next) {
            // @arch state workflow: [*] -> Prepare: start
            // @arch state workflow: Review -> Prepare: edit intent
            // @arch state workflow: Prepare -> Properties: new intent
            // @arch state workflow: Prepare -> Translate: the spec is about a Rust file
            // @arch state workflow: Translate -> Properties: new intent
            // @arch state workflow: Translate -> Preflight: check the proofs again
            // @arch state workflow: Translate -> Proof: next open property
            // @arch state workflow: Translate -> Lean: check only
            // @arch state workflow: Properties -> Inspect: compare existing Lean
            // @arch state workflow: Prepare -> Inspect: revisit an older review without computed bindings
            // @arch state workflow: Inspect -> Bindings: inspect exact phrases and declarations
            // @arch state workflow: Bindings -> Preflight: check existing program
            // @arch state workflow: Audit -> Inspect: local compiler rejected source
            // @arch state workflow: Audit -> Proof: missing theorem
            // @arch state workflow: Audit -> Bindings: missing link
            // @arch state workflow: Audit -> Prepare: stale proposals
            // @arch state workflow: Review -> Audit: resume requested output
            // @arch state workflow: Lean -> Inspect: repair program
            // @arch state workflow: Review -> Proof: next open property
            // @arch state workflow: Properties -> Synthesis: empty program
            // @arch state workflow: Synthesis -> Inspect: review regenerated declarations
            // @arch state workflow: Properties -> Review: clarify intent
            // @arch state workflow: Prepare -> Synthesis: existing goals
            // @arch state workflow: Synthesis -> Preflight: check program
            // @arch state workflow: Prepare -> Preflight: edited program
            // @arch state workflow: Properties -> Preflight: reuse program
            // @arch state workflow: Properties -> Proof: program already checked
            // @arch state workflow: Prepare -> Proof: reuse checked program
            // @arch state workflow: Preflight -> Proof: program compiles
            // @arch state workflow: Preflight -> Lean: report first error
            // @arch state workflow: Proof -> Lean: check file
            // @arch state workflow: Properties -> Lean: no eligible goal
            // @arch state workflow: Prepare -> Lean: check only
            // @arch state workflow: Lean -> Proof: repair the new proof from its diagnostics
            // @arch state workflow: Lean -> Isolate: try subsets
            // @arch state workflow: Lean -> Review: inspect statements
            // @arch state workflow: Prepare -> Audit: explicit native build
            // @arch state workflow: Audit -> Lower: linked theorems passed
            // @arch state workflow: Lower -> Review: inspect emitted C
            // @arch state workflow: Lower -> Build: link executable
            // @arch state workflow: Build -> Review: inspect binary and receipt
            self.stages.push(next)
        }
    }
    pub fn result(&mut self, out: &Outcome) {
        self.diagnostics = out.diagnostics.clone();
        self.claims = out.claims.clone();
        if !out.compiled && !out.lean.is_empty() {
            self.error = Some("Whole file did not pass Lean".into());
        }
    }
    pub fn attach(mut self, doc: &mut Document) {
        doc.sync();
        self.snapshot = doc.fingerprint();
        if self.output.is_some() {
            self.pending = None;
        }
        if self.error.is_none() {
            self.enter(Stage::Review);
        }
        doc.workflow = Some(self);
        doc.sync();
    }
}

// @arch node: Select the next action from current obligations independently of the last job
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(super) enum Action {
    Intent,
    Refine,
    Check,
    Bindings,
    Repair,
    Review,
    Lower,
    Build,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Intent => "Edit intent",
            Self::Refine => "Refine",
            Self::Check => "Check Lean",
            Self::Bindings => "Review links",
            Self::Repair => "Ask agent",
            Self::Review => "Review checks",
            Self::Lower => "Retry Lower",
            Self::Build => "Retry Build",
        }
    }
}

impl Document {
    pub fn current_flow(&self) -> Option<&Workflow> {
        self.workflow
            .as_ref()
            .filter(|w| w.snapshot == self.fingerprint())
    }
    // @arch node: Return to the first unmet prerequisite and offer a pending output only after recovery
    pub fn action(&self) -> Action {
        use progress::State;
        if self.spec.trim().is_empty() {
            return Action::Intent;
        }
        if !self.progress.matches(&self.spec) {
            return Action::Refine;
        }
        if self.progress.memory_stop(&self.lean) || self.progress.checked(&self.lean) == Some(false)
        {
            return Action::Repair;
        }
        let rows = self.rows();
        let flow = self.current_flow();
        if let Some(w) = flow.filter(|w| w.error.is_some()) {
            let at = w.stages.last();
            if matches!(at, Some(Stage::Lower | Stage::Build))
                || (at == Some(&Stage::Audit)
                    && rows.iter().any(|r| {
                        matches!(r.state, State::Checked | State::Unchecked | State::Subset)
                    }))
            {
                return Action::Repair;
            }
        }
        if rows.iter().any(|r| r.state == State::Review) {
            return Action::Bindings;
        }
        if rows.iter().any(|r| r.state == State::Unchecked) {
            return Action::Check;
        }
        if let Some(target) = flow.and_then(|w| w.pending) {
            if export::audit(self, target == native::Target::Binary).is_ok() {
                return if target == native::Target::C {
                    Action::Lower
                } else {
                    Action::Build
                };
            }
        }
        if rows.iter().any(|r| r.state == State::Open) {
            return Action::Refine;
        }
        if rows.iter().any(|r| r.state == State::Clarify) {
            return Action::Intent;
        }
        if rows.iter().any(|r| r.state == State::Blocked) {
            return Action::Repair;
        }
        Action::Review
    }
    pub fn route(&self) -> Stage {
        match self.action() {
            Action::Intent => Stage::Prepare,
            Action::Refine if !self.progress.matches(&self.spec) => Stage::Prepare,
            Action::Refine if self.lean.trim().is_empty() => Stage::Synthesis,
            Action::Refine => Stage::Proof,
            Action::Bindings => Stage::Bindings,
            Action::Repair => Stage::Inspect,
            Action::Check => Stage::Preflight,
            Action::Review => Stage::Review,
            Action::Lower | Action::Build => Stage::Audit,
        }
    }
    pub fn guidance(&self) -> String {
        match self.action() {
            Action::Repair => "Repair the first failure or blocker with the agent (/fix)".into(),
            action @ (Action::Lower | Action::Build) => action.label().into(),
            _ => self.next_step(),
        }
    }
    pub fn workflow_status(&self) -> Value {
        let flow = self.current_flow();
        json!({"next_action":self.action(),"next_stage":self.route(),"next":self.guidance(),
            "stages":flow.map(|w|&w.stages),"error":flow.and_then(|w|w.error.as_ref()).map(|s|native::diagnostic(s).unwrap_or_else(||s.clone())),
            "pending":flow.and_then(|w|w.pending),"output":flow.and_then(|w|w.output.as_ref()),
            "goals":self.rows(),"bindings":self.bindings,
            "review":self.progress.inspection(&self.lean),"diagnostics":flow.map(|w|&w.diagnostics),
            "lower_blocker":export::audit(self,false).err().map(|e|e.to_string()),
            "build_blocker":export::audit(self,true).err().map(|e|e.to_string())})
    }
}
