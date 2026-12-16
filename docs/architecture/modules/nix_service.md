# `nix_service`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`nix_service`](../../../services/nix/main.rs) | service | Run Z3, Rocq and Dafny in locked-down containers for the gateway |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  ext_docker(["Docker"]):::external
  ext_gateway(["Functorial gateway"]):::external
  nix_service__check["check"]:::service
  nix_service__main["main"]:::service
  nix_service__resolve["resolve"]:::service
  nix_service__run["run"]:::service
  nix_service__check -.-> ext_gateway
  nix_service__check --> nix_service__resolve
  nix_service__check --> nix_service__run
  nix_service__main -.-> ext_gateway
  nix_service__main --> nix_service__check
  nix_service__resolve -.-> ext_docker
  nix_service__run -.-> ext_docker
  classDef service stroke:#c43b45,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`nix_service::Package`](../../../services/nix/main.rs) | A resolved store path, or when resolving failed |
| [`nix_service::resolve`](../../../services/nix/main.rs) | Build or download a checker into the Nix store |
| [`nix_service::run`](../../../services/nix/main.rs) | Run one checker, offline, read-only and with limits |
| [`nix_service::check`](../../../services/nix/main.rs) | Authenticate the gateway, then run the checker or start preparing it |
| [`nix_service::main`](../../../services/nix/main.rs) | Listen for the gateway on a private address |
<!-- arch:end items -->
