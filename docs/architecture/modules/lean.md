# `lean`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`lean`](../../../src/lean.rs) | remote | Check one Lean file on the cluster and read its diagnostics |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  auth__Gateway__send["auth::Gateway::send"]:::remote
  auth__checked["auth::checked"]:::remote
  ext_gateway(["Functorial gateway"]):::external
  lean__check["check"]:::remote
  lean__diagnostics["diagnostics"]:::remote
  lean__env_key["env_key"]:::remote
  lean__evaluate["evaluate"]:::remote
  lean__new_failures["new_failures"]:::remote
  main["main"]:::entry
  repl["repl"]:::ui
  spec["spec"]:::core
  tools["tools"]:::local
  lean__check --> lean__evaluate
  lean__evaluate -.-> auth__Gateway__send
  lean__evaluate --> auth__checked
  lean__evaluate -.-> ext_gateway
  lean__evaluate --> lean__diagnostics
  lean__evaluate --> lean__env_key
  main --> lean__check
  repl --> lean__env_key
  spec --> lean__check
  spec --> lean__env_key
  spec --> lean__new_failures
  tools --> lean__check
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef ui stroke:#2f6bff,stroke-width:2px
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
| [`lean::env_key`](../../../src/lean.rs) | The Lean environment: flag, LEAN_ENV or the default |
| [`lean::check`](../../../src/lean.rs) | Compile one file. A failure or a `sorry` is an error |
| [`lean::evaluate`](../../../src/lean.rs) | Post the file, waiting while every worker is busy |
| [`lean::MemoryStop`](../../../src/lean.rs) | Distinguish a remote memory stop from an error in the Lean source |
| [`lean::diagnostics`](../../../src/lean.rs) | Render diagnostics and retain the worker's memory stop as a typed error |
| [`lean::new_failures`](../../../src/lean.rs) | Failures an edit added, ignoring moved lines |
<!-- arch:end items -->
