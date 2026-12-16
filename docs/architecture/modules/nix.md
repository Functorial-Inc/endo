# `nix`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`nix`](../../../src/nix.rs) | remote | Ask the gateway for a Z3, Rocq or Dafny check |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  auth__Gateway__send["auth::Gateway::send"]:::remote
  auth__checked["auth::checked"]:::remote
  ext_gateway(["Functorial gateway"]):::external
  nix__check["check"]:::remote
  nix__definition["definition"]:::remote
  spec["spec"]:::core
  tools["tools"]:::local
  nix__check -.-> auth__Gateway__send
  nix__check --> auth__checked
  nix__check -.-> ext_gateway
  spec --> nix__check
  spec --> nix__definition
  tools --> nix__check
  tools --> nix__definition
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
| [`nix::definition`](../../../src/nix.rs) | The `nix_check` tool schema |
| [`nix::check`](../../../src/nix.rs) | Run an auxiliary checker, waiting while its package is prepared |
<!-- arch:end items -->
