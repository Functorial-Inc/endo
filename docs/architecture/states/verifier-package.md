# Checker package in the Nix service

`nix_service::Package` stores Ready and Failed. An absent entry is Unknown, and Resolving holds a lock so only one package is prepared at a time.

<!-- arch:begin diagram -->
```mermaid
stateDiagram-v2
  direction LR
  Unknown --> Resolving: first request
  Resolving --> Ready: store path found
  Resolving --> Failed: resolver error
  Failed --> Resolving: a request after 60 s
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Transition | In the code |
| --- | --- | --- |
| 1 | Unknown → Resolving: first request | [`nix_service::check`](../../../services/nix/main.rs) |
| 2 | Resolving → Ready: store path found | [`nix_service::check`](../../../services/nix/main.rs) |
| 3 | Resolving → Failed: resolver error | [`nix_service::check`](../../../services/nix/main.rs) |
| 4 | Failed → Resolving: a request after 60 s | [`nix_service::check`](../../../services/nix/main.rs) |
<!-- arch:end steps -->
