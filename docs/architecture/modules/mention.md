# `mention`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`mention`](../../../src/mention.rs) | local | Complete @paths and attach their contents |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  agent["agent"]:::core
  ext_git(["git"]):::external
  ext_worktree(["Working directory"]):::external
  mention__expand["expand"]:::local
  mention__list["list"]:::local
  mention__walk["walk"]:::local
  tools__path["tools::path"]:::local
  tools__read["tools::read"]:::local
  tui["tui"]:::ui
  agent --> mention__expand
  mention__expand -.-> ext_worktree
  mention__expand --> tools__path
  mention__expand --> tools__read
  mention__list -.-> ext_git
  mention__list --> mention__walk
  mention__walk -.-> ext_worktree
  tui --> mention__list
  classDef ui stroke:#2f6bff,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`mention::list`](../../../src/mention.rs) | Files a mention can complete to |
| [`mention::walk`](../../../src/mention.rs) | List files where there is no git checkout |
| [`mention::expand`](../../../src/mention.rs) | Append the contents of each @path once |
<!-- arch:end items -->
