# Ctrl+R, from intent to checked Lean

`endo --batch` runs the same round without the editor. Changed intent
triggers new proposals. With existing Lean, Endo requests replacements by
line for declarations that lost all their links. It applies the replacements
together and looks for new terms. Inspection can link them to existing
definitions or append definitions before the whole-file check. An invalid
response gets one retry against the same source. A later refinement can
attempt a proof. An empty Lean pane gets
a fresh program from the intent alone. A clarification can
end the round before any code is written. One proof attempt uses the actual
program. Endo checks a new program before requesting a proof so that a
compiler error goes straight to the editor. If Lean rejects the new proof, `spec::prove` returns
it to the model with the located failures, at most twice. If the model finds
that the property is false, the program that passed before comes back and the
counterexample becomes a blocker. If the whole file still fails, up to six subset checks can isolate claims
to keep while the author and agent repair the first error.

When generation reaches the model's output limit, `spec::recovery::recover`
starts fresh requests with the same model and no tools. Each interrupted
request has a budget of eight additional calls. The editor runs them
sequentially so cancellation stops the remaining work.

| Task | How the work is divided |
| --- | --- |
| Property proposals | Focus on one excerpt at a time with the full intent for context |
| Stale declarations | Split the original line numbers and merge replacements before splicing |
| Inspection | Split the uncovered phrases and collect links and review notes in order |
| New program | Generate the pure definitions first, then give them to the worker writing `main` |
| Single proof or declaration | Ask one worker for a short strategy and another for the complete answer |

Only a batch that runs out of output is divided again. The combined answer
goes through the usual validators and Lean check. Composite answers have
no single request ID for feedback. Usage is recorded for each call.

In the generated Lean, a `-- @spec` comment ties a declaration to the words of the intent it stands for. This is `examples/double.spec.json`:

```lean
def twice (n : Nat) : Nat := -- @spec Double
  n + n

example : twice 0 = 0 := by -- @spec zero stays zero
  rfl

theorem twice_even (n : Nat) : ∃ k, twice n = k + k := by -- @spec even
  exact ⟨n, rfl⟩
```

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant ext_user as Person
  participant spec__view as spec::view
  participant spec as spec
  participant lean__aeneas as lean::aeneas
  participant inference as inference
  participant spec__recovery as spec::recovery
  participant nix as nix
  participant lean as lean
  participant spec__project as spec::project
  participant ext_projects as Project database
  %% spec::view::session
  ext_user->>spec__view: Ctrl+R
  %% spec::view::Work::launch
  spec__view->>spec: evaluate in a task, on a snapshot
  opt the spec is about a Rust file
  %% spec::evaluate_with
  spec->>lean__aeneas: translate the file, if its content is new
  end
  %% spec::evaluate_with
  spec->>inference: propose properties and questions from intent
  opt a generation hits the output limit
  %% spec::ask
  spec->>spec__recovery: retry smaller independent tasks from complete inputs
  end
  opt the model asks for an auxiliary check, during refinement
  %% spec::request
  spec->>nix: check(tool, code)
  end
  %% spec::evaluate_with
  inference-->>spec: exact phrases and candidate claims
  opt the proposed list failed validation
  %% spec::evaluate_with
  spec->>inference: return one corrected list using the source lines
  end
  opt declarations lost their last intent link
  %% spec::evaluate_with
  spec->>inference: request replacements only for stale declaration lines
  %% spec::evaluate_with
  inference-->>spec: replacement declarations or deletions by line
  end
  %% spec::evaluate_with
  spec->>inference: implement the original intent independently
  %% spec::evaluate_with
  inference-->>spec: executable Lean definitions
  opt revised intent or a saved prose-only inspection
  %% spec::evaluate_with
  spec->>inference: review uncovered properties and suggested terms against existing Lean
  %% spec::evaluate_with
  inference-->>spec: review, links to existing definitions and new definitions
  opt invalid binding proposals
  %% spec::evaluate_with
  spec->>inference: request a corrected review with the original source
  end
  end
  opt the program has no current verdict
  %% spec::evaluate_with
  spec->>lean: check the program before attempting a proof
  end
  %% spec::evaluate_with
  spec->>inference: attempt one open property about this implementation
  %% spec::evaluate_with
  inference-->>spec: one theorem or a blocker
  %% spec::evaluate_with
  spec->>lean: check the whole file
  opt Lean rejects the new proof, at most twice, or eight times about Rust
  %% spec::prove
  spec->>inference: repair the proof from its located failures
  end
  opt it failed and holds several claims
  loop the first six claims
  %% spec::evaluate_with
  spec->>lean: check the definitions, accepted claims and this one
  end
  end
  %% spec::view::Work::launch
  spec-->>spec__view: Done(Outcome)
  %% spec::view::Work::commit
  spec__view->>spec__project: record
  Note over spec__view: If the head moved, the result becomes a side branch
  %% spec::project::Project::steps
  spec__project->>ext_projects: INSERT the revision
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | Person → `spec::view`: Ctrl+R | [`spec::view::session`](../../../src/spec/view.rs) |
| 2 | `spec::view` → `spec`: evaluate in a task, on a snapshot | [`spec::view::Work::launch`](../../../src/spec/view.rs) |
| 3 | `spec` → `lean::aeneas`: translate the file, if its content is new | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 4 | `spec` → `inference`: propose properties and questions from intent | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 5 | `spec` → `spec::recovery`: retry smaller independent tasks from complete inputs | [`spec::ask`](../../../src/spec/mod.rs) |
| 6 | `spec` → `nix`: check(tool, code) | [`spec::request`](../../../src/spec/mod.rs) |
| 7 | `inference` → `spec`: exact phrases and candidate claims | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 8 | `spec` → `inference`: return one corrected list using the source lines | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 9 | `spec` → `inference`: request replacements only for stale declaration lines | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 10 | `inference` → `spec`: replacement declarations or deletions by line | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 11 | `spec` → `inference`: implement the original intent independently | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 12 | `inference` → `spec`: executable Lean definitions | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 13 | `spec` → `inference`: review uncovered properties and suggested terms against existing Lean | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 14 | `inference` → `spec`: review, links to existing definitions and new definitions | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 15 | `spec` → `inference`: request a corrected review with the original source | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 16 | `spec` → `lean`: check the program before attempting a proof | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 17 | `spec` → `inference`: attempt one open property about this implementation | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 18 | `inference` → `spec`: one theorem or a blocker | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 19 | `spec` → `lean`: check the whole file | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 20 | `spec` → `inference`: repair the proof from its located failures | [`spec::prove`](../../../src/spec/mod.rs) |
| 21 | `spec` → `lean`: check the definitions, accepted claims and this one | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 22 | `spec` → `spec::view`: Done(Outcome) | [`spec::view::Work::launch`](../../../src/spec/view.rs) |
| 23 | `spec::view` → `spec::project`: record | [`spec::view::Work::commit`](../../../src/spec/view.rs) |
| 24 | `spec::project` → Project database: INSERT the revision | [`spec::project::Project::steps`](../../../src/spec/project.rs) |
<!-- arch:end steps -->
