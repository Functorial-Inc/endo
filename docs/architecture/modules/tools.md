# `tools`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`tools`](../../../src/tools.rs) | local | The tools the model may call, confined to the working directory |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  agent["agent"]:::core
  ext_worktree(["Working directory"]):::external
  lean__check["lean::check"]:::remote
  mention["mention"]:::local
  nix__check["nix::check"]:::remote
  nix__definition["nix::definition"]:::remote
  shell__run["shell::run"]:::local
  tools__call["call"]:::local
  tools__definitions["definitions"]:::local
  tools__path["path"]:::local
  tools__read["read"]:::local
  tools__save["save"]:::local
  agent --> tools__call
  agent --> tools__definitions
  mention --> tools__path
  mention --> tools__read
  tools__call -.-> ext_worktree
  tools__call --> lean__check
  tools__call --> nix__check
  tools__call --> shell__run
  tools__call --> tools__path
  tools__call --> tools__read
  tools__call --> tools__save
  tools__definitions --> nix__definition
  tools__read -.-> ext_worktree
  tools__save -.-> ext_worktree
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`tools::definitions`](../../../src/tools.rs) | The tool schemas sent with every request |
| [`tools::path`](../../../src/tools.rs) | Accept only relative paths with no symbolic links |
| [`tools::read`](../../../src/tools.rs) | Read a regular file of at most 2 MiB |
| [`tools::save`](../../../src/tools.rs) | Create or replace a file atomically |
| [`tools::call`](../../../src/tools.rs) | Run one tool call and clip its output to 16 KiB |
<!-- arch:end items -->
