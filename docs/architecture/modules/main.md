# `main`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`main`](../../../src/main.rs) | entry | Parse the command line and pick a mode |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  accounting__report["accounting::report"]:::local
  agent__Agent__turn["agent::Agent::turn"]:::core
  auth__Gateway__login["auth::Gateway::login"]:::remote
  auth__Gateway__logout["auth::Gateway::logout"]:::remote
  auth__Gateway__open["auth::Gateway::open"]:::remote
  auth__Gateway__status["auth::Gateway::status"]:::remote
  auth__creds__Store__load["auth::creds::Store::load"]:::local
  auth__finish_refresh["auth::finish_refresh"]:::remote
  backend__choose["backend::choose"]:::core
  backend__save["backend::save"]:::core
  backend__validate["backend::validate"]:::core
  build__Builder__current["build::Builder::current"]:::remote
  build__cancel["build::cancel"]:::remote
  build__list["build::list"]:::remote
  build__log["build::log"]:::remote
  build__start["build::start"]:::remote
  build__status["build::status"]:::remote
  ext_user(["Person"]):::external
  inference__label["inference::label"]:::remote
  lean__check["lean::check"]:::core
  lean__local__prepare["lean::local::prepare"]:::local
  lean__project__run["lean::project::run"]:::local
  main__lean_build["lean_build"]:::entry
  main__main["main"]:::entry
  main__run["run"]:::entry
  main__run_once["run_once"]:::entry
  main__setup["setup"]:::entry
  repl__paint__Colors__detect["repl::paint::Colors::detect"]:::ui
  repl__run["repl::run"]:::ui
  spec__run["spec::run"]:::core
  toolchain__package["toolchain::package"]:::local
  tui__run["tui::run"]:::ui
  tui__setup__run["tui::setup::run"]:::ui
  tui__setup__switched["tui::setup::switched"]:::ui
  tui__theme__system_is_light["tui::theme::system_is_light"]:::ui
  update__run["update::run"]:::remote
  main__lean_build --> build__Builder__current
  main__lean_build --> build__cancel
  main__lean_build --> build__list
  main__lean_build --> build__log
  main__lean_build --> build__start
  main__lean_build --> build__status
  main__lean_build --> lean__project__run
  main__main --> auth__finish_refresh
  main__main --> backend__validate
  main__main --> main__run
  main__run --> auth__Gateway__open
  main__run --> main__lean_build
  main__run --> main__run_once
  main__run --> repl__run
  main__run_once --> accounting__report
  main__run_once --> agent__Agent__turn
  main__run_once --> auth__Gateway__login
  main__run_once --> auth__Gateway__logout
  main__run_once --> auth__Gateway__open
  main__run_once --> auth__Gateway__status
  main__run_once -.-> ext_user
  main__run_once -.-> inference__label
  main__run_once --> lean__check
  main__run_once --> main__setup
  main__run_once -.-> repl__paint__Colors__detect
  main__run_once -.-> spec__run
  main__run_once --> toolchain__package
  main__run_once --> tui__run
  main__run_once --> tui__setup__switched
  main__run_once -.-> tui__theme__system_is_light
  main__run_once --> update__run
  main__setup --> auth__Gateway__open
  main__setup -.-> auth__creds__Store__load
  main__setup --> backend__choose
  main__setup --> backend__save
  main__setup --> lean__local__prepare
  main__setup --> tui__setup__run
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
| [`main::Spec`](../../../src/main.rs) | The spec to open, and what to do with it instead of editing it |
| [`main::lean_build`](../../../src/main.rs) | Route `endo lean build` and its subcommands |
| [`main::run`](../../../src/main.rs) | Route the Lean REPL and builds, which choose their own exit code |
| [`main::setup`](../../../src/main.rs) | Choose providers in a dialog, or from flags without a terminal |
| [`main::run_once`](../../../src/main.rs) | Dispatch Spec editing, checking, native builds and export with the same document format |
| [`main::main`](../../../src/main.rs) | Run one command, stop it on Ctrl+C, and let a token refresh finish |
<!-- arch:end items -->
