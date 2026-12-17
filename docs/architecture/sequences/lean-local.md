# Checking Lean on this machine

Mathlib is more than 5 GB of files that Lean maps into memory. The system can drop those pages, so `memory::held` counts only private memory, and `lean::local::budget` compares that with what is free. Lean's own `-M` option counts the mapped files too and would stop every check.

Running out becomes a `lean::MemoryStop`, never a failed proof. The label `lean::environment` keeps a verdict from this machine apart from one from the cluster, although both use the same Lean and Mathlib. Setup resumes after an interruption, because only the last step marks the folder as ready.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant lean__local as lean::local
  participant ext_dot_endo as ~/.endo
  participant toolchain as toolchain
  participant ext_mathlib as Lean and Mathlib releases
  participant ext_lean_tools as Lean toolchain
  %% lean::local::prepare
  lean__local->>ext_dot_endo: lock, so that one process downloads
  opt the first check on this machine
  %% lean::local::prepare
  lean__local->>toolchain: elan, Git and curl from pinned nixpkgs
  %% lean::local::prepare
  lean__local->>ext_mathlib: Lean, Mathlib's sources and its compiled files
  end
  %% lean::local::check
  lean__local->>ext_lean_tools: compile the file, watching its memory
  %% lean::local::check
  ext_lean_tools-->>lean__local: JSON messages, or no verdict if memory ran out
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `lean::local` → ~/.endo: lock, so that one process downloads | [`lean::local::prepare`](../../../src/lean/local.rs) |
| 2 | `lean::local` → `toolchain`: elan, Git and curl from pinned nixpkgs | [`lean::local::prepare`](../../../src/lean/local.rs) |
| 3 | `lean::local` → Lean and Mathlib releases: Lean, Mathlib's sources and its compiled files | [`lean::local::prepare`](../../../src/lean/local.rs) |
| 4 | `lean::local` → Lean toolchain: compile the file, watching its memory | [`lean::local::check`](../../../src/lean/local.rs) |
| 5 | Lean toolchain → `lean::local`: JSON messages, or no verdict if memory ran out | [`lean::local::check`](../../../src/lean/local.rs) |
<!-- arch:end steps -->
