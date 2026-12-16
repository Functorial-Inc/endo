# Ctrl+R, from intent to checked Lean

`endo spec --batch` runs the same function without the editor. The claims are checked one by one only when the whole file failed, to tell the reader which of them stand.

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
  %% spec::evaluate
  spec->>inference: elicit properties of the intent
  opt the model asks for an auxiliary check, in either stage
  %% spec::ask
  spec->>nix: check(tool, code)
  end
  %% spec::evaluate
  inference-->>spec: properties
  %% spec::evaluate
  spec->>inference: synthesize Lean from the intent and properties
  %% spec::evaluate
  inference-->>spec: a candidate file
  %% spec::evaluate
  spec->>lean: check the whole file
  opt it failed and holds several claims
  loop the first six claims
  %% spec::evaluate
  spec->>lean: check the definitions, accepted claims and this one
  end
  end
  %% spec::view::Work::launch
  spec-->>spec__view: Done(Outcome)
  %% spec::view::Work::commit
  spec__view->>spec__project: record
  Note over spec__view: If the head moved, the result becomes a side branch
  %% spec::project::Project::record
  spec__project->>ext_projects: INSERT the revision
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | Person → `spec::view`: Ctrl+R | [`spec::view::session`](../../../src/spec/view.rs) |
| 2 | `spec::view` → `spec`: evaluate in a task, on a snapshot | [`spec::view::Work::launch`](../../../src/spec/view.rs) |
| 3 | `spec` → `inference`: elicit properties of the intent | [`spec::evaluate`](../../../src/spec/mod.rs) |
| 4 | `spec` → `nix`: check(tool, code) | [`spec::ask`](../../../src/spec/mod.rs) |
| 5 | `inference` → `spec`: properties | [`spec::evaluate`](../../../src/spec/mod.rs) |
| 6 | `spec` → `inference`: synthesize Lean from the intent and properties | [`spec::evaluate`](../../../src/spec/mod.rs) |
| 7 | `inference` → `spec`: a candidate file | [`spec::evaluate`](../../../src/spec/mod.rs) |
| 8 | `spec` → `lean`: check the whole file | [`spec::evaluate`](../../../src/spec/mod.rs) |
| 9 | `spec` → `lean`: check the definitions, accepted claims and this one | [`spec::evaluate`](../../../src/spec/mod.rs) |
| 10 | `spec` → `spec::view`: Done(Outcome) | [`spec::view::Work::launch`](../../../src/spec/view.rs) |
| 11 | `spec::view` → `spec::project`: record | [`spec::view::Work::commit`](../../../src/spec/view.rs) |
| 12 | `spec::project` → Project database: INSERT the revision | [`spec::project::Project::record`](../../../src/spec/project.rs) |
<!-- arch:end steps -->
