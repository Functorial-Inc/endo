# Following a Lean refinement

Ctrl+V opens a modal over the editor and follows the job on the selected revision.
Closing it leaves the job running. The diagram shows the
available paths. The recorded trace lists only the stages entered during
this round. A failure marks the stopped stage in red and highlights the
next prerequisite. Enter follows that suggestion. A requested output
remains pending while the author repairs a proof or link. Editing intent
clears the request and makes the previous proposals stale. Synthesis can
replace individual declarations before the inspection of an existing file.
Inspection also runs when an edit only adds words. The Bindings stage
applies links and new definitions before the file goes to Lean.
A clarification can end a round before any source exists. Local lowering
and native builds start only when requested.

<!-- arch:begin diagram -->
```mermaid
stateDiagram-v2
  direction LR
  [*] --> Prepare: start
  Review --> Prepare: edit intent
  Prepare --> Properties: new intent
  Prepare --> Translate: the spec is about a Rust file
  Translate --> Properties: new intent
  Translate --> Preflight: check the proofs again
  Translate --> Proof: next open property
  Translate --> Lean: check only
  Properties --> Inspect: compare existing Lean
  Prepare --> Inspect: revisit an older review without computed bindings
  Inspect --> Bindings: inspect exact phrases and declarations
  Bindings --> Preflight: check existing program
  Audit --> Inspect: local compiler rejected source
  Audit --> Proof: missing theorem
  Audit --> Bindings: missing link
  Audit --> Prepare: stale proposals
  Review --> Audit: resume requested output
  Lean --> Inspect: repair program
  Review --> Proof: next open property
  Properties --> Synthesis: empty program
  Synthesis --> Inspect: review regenerated declarations
  Properties --> Review: clarify intent
  Prepare --> Synthesis: existing goals
  Synthesis --> Preflight: check program
  Prepare --> Preflight: edited program
  Properties --> Preflight: reuse program
  Properties --> Proof: program already checked
  Prepare --> Proof: reuse checked program
  Preflight --> Proof: program compiles
  Preflight --> Lean: report first error
  Proof --> Lean: check file
  Properties --> Lean: no eligible goal
  Prepare --> Lean: check only
  Lean --> Proof: repair the new proof from its diagnostics
  Lean --> Isolate: try subsets
  Lean --> Review: inspect statements
  Prepare --> Audit: explicit native build
  Audit --> Lower: linked theorems passed
  Lower --> Review: inspect emitted C
  Lower --> Build: link executable
  Build --> Review: inspect binary and receipt
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Transition | In the code |
| --- | --- | --- |
| 1 | [*] → Prepare: start | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 2 | Review → Prepare: edit intent | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 3 | Prepare → Properties: new intent | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 4 | Prepare → Translate: the spec is about a Rust file | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 5 | Translate → Properties: new intent | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 6 | Translate → Preflight: check the proofs again | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 7 | Translate → Proof: next open property | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 8 | Translate → Lean: check only | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 9 | Properties → Inspect: compare existing Lean | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 10 | Prepare → Inspect: revisit an older review without computed bindings | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 11 | Inspect → Bindings: inspect exact phrases and declarations | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 12 | Bindings → Preflight: check existing program | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 13 | Audit → Inspect: local compiler rejected source | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 14 | Audit → Proof: missing theorem | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 15 | Audit → Bindings: missing link | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 16 | Audit → Prepare: stale proposals | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 17 | Review → Audit: resume requested output | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 18 | Lean → Inspect: repair program | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 19 | Review → Proof: next open property | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 20 | Properties → Synthesis: empty program | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 21 | Synthesis → Inspect: review regenerated declarations | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 22 | Properties → Review: clarify intent | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 23 | Prepare → Synthesis: existing goals | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 24 | Synthesis → Preflight: check program | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 25 | Prepare → Preflight: edited program | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 26 | Properties → Preflight: reuse program | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 27 | Properties → Proof: program already checked | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 28 | Prepare → Proof: reuse checked program | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 29 | Preflight → Proof: program compiles | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 30 | Preflight → Lean: report first error | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 31 | Proof → Lean: check file | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 32 | Properties → Lean: no eligible goal | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 33 | Prepare → Lean: check only | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 34 | Lean → Proof: repair the new proof from its diagnostics | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 35 | Lean → Isolate: try subsets | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 36 | Lean → Review: inspect statements | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 37 | Prepare → Audit: explicit native build | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 38 | Audit → Lower: linked theorems passed | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 39 | Lower → Review: inspect emitted C | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 40 | Lower → Build: link executable | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
| 41 | Build → Review: inspect binary and receipt | [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) |
<!-- arch:end steps -->
