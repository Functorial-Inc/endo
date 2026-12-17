# `nix`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`nix`](../../../src/nix.rs) | core | Check with Z3, Rocq or Dafny, on the gateway or on this machine |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  auth__Gateway__send["auth::Gateway::send"]:::remote
  auth__checked["auth::checked"]:::remote
  backend__current["backend::current"]:::core
  ext_gateway(["Functorial gateway"]):::external
  ext_packages(["Binary cache"]):::external
  lean__local__budget["lean::local::budget"]:::local
  nix__check["check"]:::core
  nix__definition["definition"]:::core
  nix__local["local"]:::core
  spec["spec"]:::core
  toolchain__command["toolchain::command"]:::local
  toolchain__finish["toolchain::finish"]:::local
  toolchain__require["toolchain::require"]:::local
  toolchain__say["toolchain::say"]:::local
  tools["tools"]:::local
  nix__check -.-> auth__Gateway__send
  nix__check --> auth__checked
  nix__check --> backend__current
  nix__check -.-> ext_gateway
  nix__check --> nix__local
  nix__local -.-> ext_packages
  nix__local --> lean__local__budget
  nix__local --> toolchain__command
  nix__local --> toolchain__finish
  nix__local --> toolchain__require
  nix__local --> toolchain__say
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
| [`nix::local`](../../../src/nix.rs) | Run a checker from pinned nixpkgs in an empty folder |
<!-- arch:end items -->
