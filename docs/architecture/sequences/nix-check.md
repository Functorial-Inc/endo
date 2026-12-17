# Auxiliary check with Z3, Rocq or Dafny

`nix::check` runs the checker where Lean runs. With local Lean, `nix::local` starts it from pinned nixpkgs in an empty folder, and the diagram does not apply. On Functorial, submitted code is never queued: while a package is prepared the client sends it again.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant nix as nix
  participant ext_gateway as Functorial gateway
  %% nix::check
  nix->>ext_gateway: POST /lean/v1/nix/check
  %% nix::check
  nix->>nix: wait 3 s, then 15 s, and ask again
  %% nix::check
  ext_gateway-->>nix: success and output
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `nix` → Functorial gateway: POST /lean/v1/nix/check | [`nix::check`](../../../src/nix.rs) |
| 2 | `nix` → `nix`: wait 3 s, then 15 s, and ask again | [`nix::check`](../../../src/nix.rs) |
| 3 | Functorial gateway → `nix`: success and output | [`nix::check`](../../../src/nix.rs) |
<!-- arch:end steps -->
