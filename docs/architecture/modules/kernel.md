# `kernel`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`kernel`](../../../src/kernel.rs) | core | Conversation protocol and context planning, with no I/O |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  agent["agent"]:::core
  kernel__admissible["admissible"]:::core
  kernel__plan["plan"]:::core
  kernel__step["step"]:::core
  agent --> kernel__admissible
  agent --> kernel__plan
  kernel__admissible --> kernel__step
  classDef core stroke:#1d6b45,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`kernel::Protocol`](../../../src/kernel.rs) | Who speaks next, and how many tool results are missing |
| [`kernel::step`](../../../src/kernel.rs) | Append one event, or refuse it |
| [`kernel::admissible`](../../../src/kernel.rs) | The guard on every request: replay the transcript and require the model to speak next |
| [`kernel::plan`](../../../src/kernel.rs) | Decide which old turns to drop so the request fits |
<!-- arch:end items -->
