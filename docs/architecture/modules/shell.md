# `shell`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`shell`](../../../src/shell.rs) | local | Run a command in the project, and stop all of it on cancel |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  ext_project_shell(["Project shell"]):::external
  shell__run["run"]:::local
  spec["spec"]:::core
  tools["tools"]:::local
  tui["tui"]:::ui
  shell__run -.-> ext_project_shell
  spec --> shell__run
  tools --> shell__run
  tui --> shell__run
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
| [`shell::Pipeline`](../../../src/shell.rs) | A process group that dies when dropped |
| [`shell::run`](../../../src/shell.rs) | Run a command with captured, clipped output |
<!-- arch:end items -->
