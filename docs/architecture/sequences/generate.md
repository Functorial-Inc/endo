# Ctrl+R, from intent to checked Lean

`endo spec --batch` runs the same round without the editor. Changed intent
triggers new proposals. With existing Lean, Endo requests replacements by
line for declarations that lost all their links. It applies the replacements
together, rebuilds links and checks the entire file before returning for
review. A later refinement can attempt a proof. An empty Lean pane gets
a fresh program from the intent alone. A clarification can
end the round before any code is written. One proof attempt uses the actual
program. Endo checks a new program before requesting a proof so that a
compiler error goes straight to the editor. If the whole file fails, up to six subset checks can isolate claims
to keep while the author and agent repair the first error.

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
  participant inference as inference
  participant nix as nix
  participant lean as lean
  participant spec__project as spec::project
  participant ext_projects as Project database
  %% spec::view::session
  ext_user->>spec__view: Ctrl+R
  %% spec::view::Work::launch
  spec__view->>spec: evaluate in a task, on a snapshot
  %% spec::evaluate_with
  spec->>inference: propose properties and questions from intent
  opt the model asks for an auxiliary check, during refinement
  %% spec::ask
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
  opt existing Lean after intent changed
  %% spec::evaluate_with
  spec->>inference: compare intent, proposed properties, source and bindings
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
| 3 | `spec` → `inference`: propose properties and questions from intent | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 4 | `spec` → `nix`: check(tool, code) | [`spec::ask`](../../../src/spec/mod.rs) |
| 5 | `inference` → `spec`: exact phrases and candidate claims | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 6 | `spec` → `inference`: return one corrected list using the source lines | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 7 | `spec` → `inference`: request replacements only for stale declaration lines | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 8 | `inference` → `spec`: replacement declarations or deletions by line | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 9 | `spec` → `inference`: implement the original intent independently | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 10 | `inference` → `spec`: executable Lean definitions | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 11 | `spec` → `inference`: compare intent, proposed properties, source and bindings | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 12 | `spec` → `lean`: check the program before attempting a proof | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 13 | `spec` → `inference`: attempt one open property about this implementation | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 14 | `inference` → `spec`: one theorem or a blocker | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 15 | `spec` → `lean`: check the whole file | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 16 | `spec` → `lean`: check the definitions, accepted claims and this one | [`spec::evaluate_with`](../../../src/spec/mod.rs) |
| 17 | `spec` → `spec::view`: Done(Outcome) | [`spec::view::Work::launch`](../../../src/spec/view.rs) |
| 18 | `spec::view` → `spec::project`: record | [`spec::view::Work::commit`](../../../src/spec/view.rs) |
| 19 | `spec::project` → Project database: INSERT the revision | [`spec::project::Project::steps`](../../../src/spec/project.rs) |
<!-- arch:end steps -->
