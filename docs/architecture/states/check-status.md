# Lean status of the open document

Typing in the intent or Lean returns the status to Unchecked. A job can also bring its own verdict: see `spec::view::Work::finish`.

<!-- arch:begin diagram -->
```mermaid
stateDiagram-v2
  direction LR
  Unchecked --> Unchecked: the check could not finish
  [*] --> Unchecked: open
  Unchecked --> Passed: Lean accepts the file
  Unchecked --> Failed: Lean rejects it
  Passed --> Unchecked: edit
  Failed --> Unchecked: edit
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Transition | In the code |
| --- | --- | --- |
| 1 | Unchecked → Unchecked: the check could not finish | [`spec::view::Work::finish`](../../../src/spec/view.rs) |
| 2 | [*] → Unchecked: open | [`spec::view::Work::finish`](../../../src/spec/view.rs) |
| 3 | Unchecked → Passed: Lean accepts the file | [`spec::view::Work::finish`](../../../src/spec/view.rs) |
| 4 | Unchecked → Failed: Lean rejects it | [`spec::view::Work::finish`](../../../src/spec/view.rs) |
| 5 | Passed → Unchecked: edit | [`spec::view::session`](../../../src/spec/view.rs) |
| 6 | Failed → Unchecked: edit | [`spec::view::session`](../../../src/spec/view.rs) |
<!-- arch:end steps -->
