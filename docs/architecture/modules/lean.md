# `lean`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`lean`](../../../src/lean.rs) | core | Check one Lean file, here or on the cluster, and read its diagnostics |
| [`lean::aeneas`](../../../src/lean/aeneas.rs) | local | Translate one Rust file to Lean with Aeneas, and check Lean that is about it |
| [`lean::local`](../../../src/lean/local.rs) | local | Check Lean on this machine, with a toolchain and Mathlib that Nix helps fetch |
| [`lean::project`](../../../src/lean/project.rs) | local | Build a Lake project on this machine, in the background |
| [`lean::repl`](../../../src/lean/repl.rs) | local | A Lean process on this machine that keeps its environments between inputs |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  auth__Gateway__send["auth::Gateway::send"]:::remote
  auth__checked["auth::checked"]:::remote
  backend__current["backend::current"]:::core
  build["build"]:::remote
  ext_aeneas(["Charon and Aeneas"]):::external
  ext_dot_endo(["~/.endo"]):::external
  ext_executable(["Endo executable"]):::external
  ext_gateway(["Functorial gateway"]):::external
  ext_lean_tools(["Lean toolchain"]):::external
  ext_mathlib(["Lean and Mathlib releases"]):::external
  ext_worktree(["Working directory"]):::external
  lean__MemoryStop__local["MemoryStop::local"]:::core
  lean__MemoryStop__take["MemoryStop::take"]:::core
  lean__aeneas__Source__lean["aeneas::Source::lean"]:::local
  lean__aeneas__Source__namespace["aeneas::Source::namespace"]:::local
  lean__aeneas__Source__of["aeneas::Source::of"]:::local
  lean__aeneas__Source__read["aeneas::Source::read"]:::local
  lean__aeneas__Source__rust["aeneas::Source::rust"]:::local
  lean__aeneas__command["aeneas::command"]:::local
  lean__aeneas__json["aeneas::json"]:::local
  lean__aeneas__prepare["aeneas::prepare"]:::local
  lean__aeneas__translate["aeneas::translate"]:::local
  lean__check["check"]:::core
  lean__env_key["env_key"]:::core
  lean__environment["environment"]:::core
  lean__evaluate["evaluate"]:::core
  lean__local__budget["local::budget"]:::local
  lean__local__check["local::check"]:::local
  lean__local__finish["local::finish"]:::local
  lean__local__imports["local::imports"]:::local
  lean__local__install["local::install"]:::local
  lean__local__lake["local::lake"]:::local
  lean__local__lock["local::lock"]:::local
  lean__local__prepare["local::prepare"]:::local
  lean__local__ready["local::ready"]:::local
  lean__local__room["local::room"]:::local
  lean__local__tool["local::tool"]:::local
  lean__new_failures["new_failures"]:::core
  lean__project__Build__lock["project::Build::lock"]:::local
  lean__project__Build__running["project::Build::running"]:::local
  lean__project__Build__saved["project::Build::saved"]:::local
  lean__project__Build__state["project::Build::state"]:::local
  lean__project__Build__tail["project::Build::tail"]:::local
  lean__project__cancel["project::cancel"]:::local
  lean__project__create["project::create"]:::local
  lean__project__environment["project::environment"]:::local
  lean__project__list["project::list"]:::local
  lean__project__modules["project::modules"]:::local
  lean__project__run["project::run"]:::local
  lean__project__step["project::step"]:::local
  lean__project__steps["project::steps"]:::local
  lean__project__uses_mathlib["project::uses_mathlib"]:::local
  lean__render["render"]:::core
  lean__repl__Worker__run["repl::Worker::run"]:::local
  lean__repl__Worker__start["repl::Worker::start"]:::local
  lean__session_key["session_key"]:::core
  main["main"]:::entry
  memory__available["memory::available"]:::local
  memory__held["memory::held"]:::local
  nix["nix"]:::core
  repl["repl"]:::ui
  session["session"]:::remote
  spec["spec"]:::core
  toolchain__build["toolchain::build"]:::local
  toolchain__command["toolchain::command"]:::local
  toolchain__finish["toolchain::finish"]:::local
  toolchain__keep["toolchain::keep"]:::local
  toolchain__require["toolchain::require"]:::local
  toolchain__say["toolchain::say"]:::local
  tools["tools"]:::local
  tui["tui"]:::ui
  build --> lean__project__Build__state
  build --> lean__project__Build__tail
  build --> lean__project__cancel
  build --> lean__project__create
  build --> lean__project__list
  lean__aeneas__Source__lean --> lean__aeneas__Source__read
  lean__aeneas__Source__read -.-> ext_dot_endo
  lean__aeneas__Source__read -.-> lean__aeneas__Source__namespace
  lean__aeneas__Source__rust --> lean__aeneas__Source__read
  lean__aeneas__command --> lean__aeneas__Source__lean
  lean__aeneas__command -.-> lean__aeneas__Source__namespace
  lean__aeneas__command --> lean__aeneas__prepare
  lean__aeneas__command --> lean__local__lake
  lean__aeneas__json -.-> ext_lean_tools
  lean__aeneas__json --> lean__aeneas__command
  lean__aeneas__json --> lean__local__finish
  lean__aeneas__prepare -.-> ext_aeneas
  lean__aeneas__prepare -.-> ext_dot_endo
  lean__aeneas__prepare --> lean__local__lake
  lean__aeneas__prepare --> lean__local__lock
  lean__aeneas__prepare --> lean__local__room
  lean__aeneas__prepare --> toolchain__build
  lean__aeneas__prepare --> toolchain__finish
  lean__aeneas__prepare --> toolchain__say
  lean__aeneas__translate -.-> ext_aeneas
  lean__aeneas__translate -.-> ext_lean_tools
  lean__aeneas__translate -.-> ext_worktree
  lean__aeneas__translate -.-> lean__aeneas__Source__namespace
  lean__aeneas__translate --> lean__aeneas__prepare
  lean__aeneas__translate --> lean__local__lake
  lean__aeneas__translate -.-> toolchain__finish
  lean__check --> backend__current
  lean__check --> lean__aeneas__Source__of
  lean__check --> lean__evaluate
  lean__check --> lean__local__check
  lean__environment --> backend__current
  lean__environment --> lean__aeneas__Source__of
  lean__environment --> lean__env_key
  lean__evaluate -.-> auth__Gateway__send
  lean__evaluate --> auth__checked
  lean__evaluate -.-> ext_gateway
  lean__evaluate --> lean__env_key
  lean__evaluate -.-> lean__render
  lean__local__budget -.-> lean__MemoryStop__local
  lean__local__budget --> memory__available
  lean__local__check -.-> ext_lean_tools
  lean__local__check --> lean__aeneas__Source__of
  lean__local__check --> lean__aeneas__json
  lean__local__check --> lean__local__finish
  lean__local__check --> lean__local__prepare
  lean__local__check --> lean__local__tool
  lean__local__check --> lean__render
  lean__local__finish -.-> ext_lean_tools
  lean__local__finish --> lean__MemoryStop__local
  lean__local__finish --> lean__local__budget
  lean__local__finish --> toolchain__finish
  lean__local__imports --> lean__local__lake
  lean__local__imports --> lean__local__prepare
  lean__local__imports --> lean__local__tool
  lean__local__imports --> lean__project__environment
  lean__local__install -.-> ext_dot_endo
  lean__local__install -.-> ext_mathlib
  lean__local__install --> lean__local__lock
  lean__local__install --> toolchain__command
  lean__local__install --> toolchain__finish
  lean__local__install --> toolchain__keep
  lean__local__install --> toolchain__require
  lean__local__install --> toolchain__say
  lean__local__lake --> toolchain__command
  lean__local__lake --> toolchain__keep
  lean__local__lake --> toolchain__require
  lean__local__lock -.-> ext_dot_endo
  lean__local__prepare -.-> ext_dot_endo
  lean__local__prepare -.-> ext_mathlib
  lean__local__prepare --> lean__local__install
  lean__local__prepare --> lean__local__lock
  lean__local__prepare --> lean__local__ready
  lean__local__prepare --> lean__local__room
  lean__local__prepare --> toolchain__command
  lean__local__prepare --> toolchain__say
  lean__local__tool --> lean__local__install
  lean__local__tool --> toolchain__command
  lean__project__Build__lock -.-> ext_dot_endo
  lean__project__Build__running -.-> ext_dot_endo
  lean__project__Build__saved -.-> ext_dot_endo
  lean__project__Build__state --> lean__project__Build__running
  lean__project__Build__state --> lean__project__Build__saved
  lean__project__Build__state --> lean__project__Build__tail
  lean__project__Build__tail -.-> ext_dot_endo
  lean__project__cancel --> lean__project__Build__running
  lean__project__cancel --> lean__project__Build__saved
  lean__project__create -.-> ext_dot_endo
  lean__project__create -.-> ext_executable
  lean__project__create --> lean__project__Build__lock
  lean__project__create --> lean__project__Build__saved
  lean__project__create --> lean__project__Build__state
  lean__project__environment --> lean__project__Build__saved
  lean__project__environment --> lean__project__modules
  lean__project__list -.-> ext_dot_endo
  lean__project__modules -.-> ext_dot_endo
  lean__project__run --> lean__local__budget
  lean__project__run --> lean__project__Build__running
  lean__project__run -.-> lean__project__Build__saved
  lean__project__run --> lean__project__steps
  lean__project__run --> memory__held
  lean__project__step -.-> ext_lean_tools
  lean__project__steps -.-> ext_dot_endo
  lean__project__steps --> lean__local__lake
  lean__project__steps --> lean__local__room
  lean__project__steps --> lean__project__Build__saved
  lean__project__steps --> lean__project__step
  lean__project__steps --> lean__project__uses_mathlib
  lean__project__uses_mathlib -.-> ext_dot_endo
  lean__repl__Worker__run -.-> memory__held
  lean__repl__Worker__start -.-> ext_lean_tools
  lean__repl__Worker__start --> lean__local__budget
  lean__repl__Worker__start --> lean__local__imports
  lean__repl__Worker__start -.-> memory__held
  lean__session_key --> backend__current
  lean__session_key --> lean__env_key
  main --> lean__check
  main --> lean__local__prepare
  main --> lean__project__run
  nix --> lean__local__budget
  repl --> lean__session_key
  session --> lean__repl__Worker__start
  spec --> lean__check
  spec --> lean__environment
  spec --> lean__local__check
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
| [`lean::session_key`](../../../src/lean.rs) | The environment a REPL starts on, where Lean runs now |
| [`lean::environment`](../../../src/lean.rs) | The label that ties evidence to the environment that produced it |
| [`lean::check`](../../../src/lean.rs) | Compile one file. A failure or a `sorry` is an error |
| [`lean::evaluate`](../../../src/lean.rs) | Post the file, waiting while every worker is busy |
| [`lean::MemoryStop`](../../../src/lean.rs) | Distinguish running out of memory from an error in the Lean source |
| [`lean::MemoryStop::local`](../../../src/lean.rs) | Explain a local memory stop, and leave it for the screen to offer Functorial |
| [`lean::MemoryStop::take`](../../../src/lean.rs) | Take the memory stop that no screen has shown yet |
| [`lean::render`](../../../src/lean.rs) | Render diagnostics and retain the worker's memory stop as a typed error |
| [`lean::new_failures`](../../../src/lean.rs) | Failures an edit added, ignoring moved lines |
| [`lean::aeneas::Source`](../../../src/lean/aeneas.rs) | The Rust file a spec is about, and the content its proofs are about |
| [`lean::aeneas::Source::of`](../../../src/lean/aeneas.rs) | Read the first line of a spec's Lean |
| [`lean::aeneas::Source::namespace`](../../../src/lean/aeneas.rs) | The crate name Charon sees, which is the Lean namespace of the translation |
| [`lean::aeneas::Source::lean`](../../../src/lean/aeneas.rs) | The Lean that Aeneas wrote for this content |
| [`lean::aeneas::Source::rust`](../../../src/lean/aeneas.rs) | The Rust that was translated, which the file beside the spec may no longer hold |
| [`lean::aeneas::Source::read`](../../../src/lean/aeneas.rs) | Open one file of a translation, or say how to make it |
| [`lean::aeneas::prepare`](../../../src/lean/aeneas.rs) | Fetch Aeneas and its Lean library once |
| [`lean::aeneas::translate`](../../../src/lean/aeneas.rs) | Turn one dependency-free Rust file into a compiled Lean module, once per content |
| [`lean::aeneas::command`](../../../src/lean/aeneas.rs) | Start Lean on a file that imports a translation |
| [`lean::aeneas::json`](../../../src/lean/aeneas.rs) | Lean's own JSON for a file about Rust, as the native build reads it |
| [`lean::local::ready`](../../../src/lean/local.rs) | Has the download already happened |
| [`lean::local::lock`](../../../src/lean/local.rs) | Take a lock that other Endo processes respect |
| [`lean::local::install`](../../../src/lean/local.rs) | Install the pinned Lean release with elan, without Mathlib |
| [`lean::local::tool`](../../../src/lean/local.rs) | A command on the pinned toolchain, which is installed on first use |
| [`lean::local::Imports`](../../../src/lean/local.rs) | Lean on an environment, and the modules to import there |
| [`lean::local::imports`](../../../src/lean/local.rs) | Find the environment for a REPL: Mathlib, or a project built here |
| [`lean::local::lake`](../../../src/lean/local.rs) | A command in a project, with elan, Git and the toolchain that the project names |
| [`lean::local::prepare`](../../../src/lean/local.rs) | Fetch Lean and Mathlib once, whichever Endo process asks first |
| [`lean::local::room`](../../../src/lean/local.rs) | Refuse a copy of Mathlib that the disk cannot hold |
| [`lean::local::budget`](../../../src/lean/local.rs) | How much private memory a check may take, or why it would run out |
| [`lean::local::finish`](../../../src/lean/local.rs) | Run a compiler within the memory budget, and say plainly when it runs out |
| [`lean::local::check`](../../../src/lean/local.rs) | Compile one file with Mathlib imported, as the cluster does |
| [`lean::project::Build`](../../../src/lean/project.rs) | One build's folder |
| [`lean::project::Build::lock`](../../../src/lean/project.rs) | Claim a build, so that one process runs it |
| [`lean::project::Build::running`](../../../src/lean/project.rs) | Is the process that runs the build still alive |
| [`lean::project::Build::saved`](../../../src/lean/project.rs) | The state as the build last saved it |
| [`lean::project::Build::tail`](../../../src/lean/project.rs) | The end of the log |
| [`lean::project::Build::state`](../../../src/lean/project.rs) | The saved state, corrected when the process that wrote it is gone |
| [`lean::project::create`](../../../src/lean/project.rs) | Start a build in a process that outlives this one |
| [`lean::project::list`](../../../src/lean/project.rs) | Every build on this machine, newest first |
| [`lean::project::cancel`](../../../src/lean/project.rs) | Stop a build and everything it started |
| [`lean::project::run`](../../../src/lean/project.rs) | Run a build to its end inside the detached process |
| [`lean::project::steps`](../../../src/lean/project.rs) | Fetch the commit, get Mathlib compiled if it is used, and build |
| [`lean::project::step`](../../../src/lean/project.rs) | Run one program of a build, with its output in the log |
| [`lean::project::uses_mathlib`](../../../src/lean/project.rs) | Does the project depend on Mathlib |
| [`lean::project::environment`](../../../src/lean/project.rs) | Where a finished build is, and the modules that a REPL on it imports |
| [`lean::project::modules`](../../../src/lean/project.rs) | Find what a REPL on a build imports |
| [`lean::repl::Worker`](../../../src/lean/repl.rs) | The process, its pipes and the memory it may use |
| [`lean::repl::Worker::start`](../../../src/lean/repl.rs) | Start Lean on an environment and wait until its imports are loaded |
| [`lean::repl::Worker::run`](../../../src/lean/repl.rs) | Run one input on an environment. `false` means that the process is gone |
<!-- arch:end items -->
