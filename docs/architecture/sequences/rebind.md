# Changing the binding of a term

The model may return a link to another declaration, or one replacement. A file that failed before is still allowed to fail afterwards, as long as `lean::new_failures` finds nothing new.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant ext_user as Person
  participant spec__view as spec::view
  participant spec__rebind as spec::rebind
  participant inference as inference
  participant lean as lean
  %% spec::view::interpret::Desk::dialog_event
  ext_user->>spec__view: right-click a term and describe it
  %% spec::view::Work::launch
  spec__view->>spec__rebind: run in a task, on a snapshot
  %% spec::rebind::Target::run
  spec__rebind->>inference: the term, the document and the new interpretation
  %% spec::rebind::Target::run
  inference-->>spec__rebind: LINK n, or one declaration
  %% spec::rebind::Target::run
  spec__rebind->>spec__rebind: require the same name and kind, and no sorry or axiom
  %% spec::rebind::Target::run
  spec__rebind->>lean: check the changed file
  opt it fails
  %% spec::rebind::Target::run
  spec__rebind->>lean: check the original file
  %% spec::rebind::Target::run
  spec__rebind->>spec__rebind: reject if there are new failures
  end
  %% spec::view::Work::launch
  spec__rebind-->>spec__view: Done(Bound)
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | Person → `spec::view`: right-click a term and describe it | [`spec::view::interpret::Desk::dialog_event`](../../../src/spec/view/interpret.rs) |
| 2 | `spec::view` → `spec::rebind`: run in a task, on a snapshot | [`spec::view::Work::launch`](../../../src/spec/view.rs) |
| 3 | `spec::rebind` → `inference`: the term, the document and the new interpretation | [`spec::rebind::Target::run`](../../../src/spec/rebind.rs) |
| 4 | `inference` → `spec::rebind`: LINK n, or one declaration | [`spec::rebind::Target::run`](../../../src/spec/rebind.rs) |
| 5 | `spec::rebind` → `spec::rebind`: require the same name and kind, and no sorry or axiom | [`spec::rebind::Target::run`](../../../src/spec/rebind.rs) |
| 6 | `spec::rebind` → `lean`: check the changed file | [`spec::rebind::Target::run`](../../../src/spec/rebind.rs) |
| 7 | `spec::rebind` → `lean`: check the original file | [`spec::rebind::Target::run`](../../../src/spec/rebind.rs) |
| 8 | `spec::rebind` → `spec::rebind`: reject if there are new failures | [`spec::rebind::Target::run`](../../../src/spec/rebind.rs) |
| 9 | `spec::rebind` → `spec::view`: Done(Bound) | [`spec::view::Work::launch`](../../../src/spec/view.rs) |
<!-- arch:end steps -->
