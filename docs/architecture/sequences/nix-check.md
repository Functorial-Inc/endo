# Auxiliary check with Z3, Rocq or Dafny

Two programs meet here. `nix::check` is in Endo. The worker, `nix_service::check`, answers only the gateway. Submitted code is never queued: while a package is prepared the client sends it again.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant nix as nix
  participant ext_gateway as Functorial gateway
  participant nix_service as nix_service
  participant ext_docker as Docker
  %% nix::check
  nix->>ext_gateway: POST /lean/v1/nix/check
  %% nix_service::check
  ext_gateway->>nix_service: POST /v1/nix/check with the service token
  alt the package is not ready
  %% nix_service::resolve
  nix_service->>ext_docker: resolve.sh, in the background
  %% nix_service::check
  nix_service-->>ext_gateway: 202 preparing
  %% nix::check
  nix->>nix: wait 3 s, then 15 s, and ask again
  else the package is ready
  %% nix_service::run
  nix_service->>ext_docker: run the checker, source on stdin
  %% nix_service::run
  ext_docker-->>nix_service: exit status and output
  %% nix_service::check
  nix_service-->>ext_gateway: 200 with success and output
  end
  %% nix::check
  ext_gateway-->>nix: success and output
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `nix` → Functorial gateway: POST /lean/v1/nix/check | [`nix::check`](../../../src/nix.rs) |
| 2 | Functorial gateway → `nix_service`: POST /v1/nix/check with the service token | [`nix_service::check`](../../../services/nix/main.rs) |
| 3 | `nix_service` → Docker: resolve.sh, in the background | [`nix_service::resolve`](../../../services/nix/main.rs) |
| 4 | `nix_service` → Functorial gateway: 202 preparing | [`nix_service::check`](../../../services/nix/main.rs) |
| 5 | `nix` → `nix`: wait 3 s, then 15 s, and ask again | [`nix::check`](../../../src/nix.rs) |
| 6 | `nix_service` → Docker: run the checker, source on stdin | [`nix_service::run`](../../../services/nix/main.rs) |
| 7 | Docker → `nix_service`: exit status and output | [`nix_service::run`](../../../services/nix/main.rs) |
| 8 | `nix_service` → Functorial gateway: 200 with success and output | [`nix_service::check`](../../../services/nix/main.rs) |
| 9 | Functorial gateway → `nix`: success and output | [`nix::check`](../../../src/nix.rs) |
<!-- arch:end steps -->
