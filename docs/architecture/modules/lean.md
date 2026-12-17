# `lean`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`lean`](../../../src/lean.rs) | core | Check one Lean file, here or on the cluster, and read its diagnostics |
| [`lean::local`](../../../src/lean/local.rs) | local | Check Lean on this machine, with a toolchain and Mathlib that Nix helps fetch |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  auth__Gateway__send["auth::Gateway::send"]:::remote
  auth__checked["auth::checked"]:::remote
  backend__current["backend::current"]:::core
  ext_dot_endo(["~/.endo"]):::external
  ext_gateway(["Functorial gateway"]):::external
  ext_lean_tools(["Lean toolchain"]):::external
  ext_mathlib(["Lean and Mathlib releases"]):::external
  lean__MemoryStop__local["MemoryStop::local"]:::core
  lean__MemoryStop__take["MemoryStop::take"]:::core
  lean__check["check"]:::core
  lean__env_key["env_key"]:::core
  lean__environment["environment"]:::core
  lean__evaluate["evaluate"]:::core
  lean__local__budget["local::budget"]:::local
  lean__local__check["local::check"]:::local
  lean__local__finish["local::finish"]:::local
  lean__local__install["local::install"]:::local
  lean__local__lock["local::lock"]:::local
  lean__local__prepare["local::prepare"]:::local
  lean__local__ready["local::ready"]:::local
  lean__local__tool["local::tool"]:::local
  lean__new_failures["new_failures"]:::core
  lean__render["render"]:::core
  main["main"]:::entry
  memory__available["memory::available"]:::local
  nix["nix"]:::core
  repl["repl"]:::ui
  spec["spec"]:::core
  toolchain__command["toolchain::command"]:::local
  toolchain__finish["toolchain::finish"]:::local
  toolchain__keep["toolchain::keep"]:::local
  toolchain__require["toolchain::require"]:::local
  toolchain__say["toolchain::say"]:::local
  tools["tools"]:::local
  tui["tui"]:::ui
  lean__check --> backend__current
  lean__check --> lean__evaluate
  lean__check --> lean__local__check
  lean__environment --> backend__current
  lean__environment --> lean__env_key
  lean__evaluate -.-> auth__Gateway__send
  lean__evaluate --> auth__checked
  lean__evaluate -.-> ext_gateway
  lean__evaluate --> lean__env_key
  lean__evaluate -.-> lean__render
  lean__local__budget -.-> lean__MemoryStop__local
  lean__local__budget --> memory__available
  lean__local__check -.-> ext_lean_tools
  lean__local__check --> lean__local__finish
  lean__local__check --> lean__local__prepare
  lean__local__check --> lean__local__tool
  lean__local__check --> lean__render
  lean__local__finish -.-> ext_lean_tools
  lean__local__finish --> lean__MemoryStop__local
  lean__local__finish --> lean__local__budget
  lean__local__finish --> toolchain__finish
  lean__local__install -.-> ext_dot_endo
  lean__local__install -.-> ext_mathlib
  lean__local__install --> lean__local__lock
  lean__local__install --> toolchain__command
  lean__local__install --> toolchain__finish
  lean__local__install --> toolchain__keep
  lean__local__install --> toolchain__require
  lean__local__install --> toolchain__say
  lean__local__lock -.-> ext_dot_endo
  lean__local__prepare -.-> ext_dot_endo
  lean__local__prepare -.-> ext_mathlib
  lean__local__prepare --> lean__local__install
  lean__local__prepare --> lean__local__lock
  lean__local__prepare --> lean__local__ready
  lean__local__prepare --> toolchain__command
  lean__local__prepare --> toolchain__say
  lean__local__tool --> lean__local__install
  lean__local__tool --> toolchain__command
  main --> lean__check
  main --> lean__local__prepare
  nix --> lean__local__budget
  repl --> lean__env_key
  spec --> lean__check
  spec --> lean__environment
  spec --> lean__local__finish
  spec --> lean__local__tool
  spec --> lean__new_failures
  tools --> lean__check
  tui --> lean__MemoryStop__take
  tui --> lean__local__prepare
  tui --> lean__local__ready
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
| [`lean::environment`](../../../src/lean.rs) | The label that ties evidence to the environment that produced it |
| [`lean::check`](../../../src/lean.rs) | Compile one file. A failure or a `sorry` is an error |
| [`lean::evaluate`](../../../src/lean.rs) | Post the file, waiting while every worker is busy |
| [`lean::MemoryStop`](../../../src/lean.rs) | Distinguish running out of memory from an error in the Lean source |
| [`lean::MemoryStop::local`](../../../src/lean.rs) | Explain a local memory stop, and leave it for the screen to offer Functorial |
| [`lean::MemoryStop::take`](../../../src/lean.rs) | Take the memory stop that no screen has shown yet |
| [`lean::render`](../../../src/lean.rs) | Render diagnostics and retain the worker's memory stop as a typed error |
| [`lean::new_failures`](../../../src/lean.rs) | Failures an edit added, ignoring moved lines |
| [`lean::local::ready`](../../../src/lean/local.rs) | Has the download already happened |
| [`lean::local::lock`](../../../src/lean/local.rs) | Take a lock that other Endo processes respect |
| [`lean::local::install`](../../../src/lean/local.rs) | Install the pinned Lean release with elan, without Mathlib |
| [`lean::local::tool`](../../../src/lean/local.rs) | A command on the pinned toolchain, which is installed on first use |
| [`lean::local::prepare`](../../../src/lean/local.rs) | Fetch Lean and Mathlib once, whichever Endo process asks first |
| [`lean::local::budget`](../../../src/lean/local.rs) | How much private memory a check may take, or why it would run out |
| [`lean::local::finish`](../../../src/lean/local.rs) | Run a compiler within the memory budget, and say plainly when it runs out |
| [`lean::local::check`](../../../src/lean/local.rs) | Compile one file with Mathlib imported, as the cluster does |
<!-- arch:end items -->
