# `main`

The Viverra command and the editor share one bounded-check pipeline. The package command is a separate, explicit way to use the Linux store.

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
  auth__finish_refresh["auth::finish_refresh"]:::remote
  build__cancel["build::cancel"]:::remote
  build__list["build::list"]:::remote
  build__log["build::log"]:::remote
  build__start["build::start"]:::remote
  build__status["build::status"]:::remote
  ext_user(["Person"]):::external
  lean__check["lean::check"]:::remote
  main__lean_build["lean_build"]:::entry
  main__main["main"]:::entry
  main__run["run"]:::entry
  main__run_once["run_once"]:::entry
  repl__run["repl::run"]:::ui
  spec__run["spec::run"]:::core
  spec__viverra__run["spec::viverra::run"]:::core
  toolchain__package["toolchain::package"]:::local
  tui__run["tui::run"]:::ui
  update__run["update::run"]:::remote
  main__lean_build --> auth__Gateway__open
  main__lean_build --> build__cancel
  main__lean_build --> build__list
  main__lean_build --> build__log
  main__lean_build --> build__start
  main__lean_build --> build__status
  main__main --> auth__finish_refresh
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
  main__run_once --> lean__check
  main__run_once --> spec__run
  main__run_once --> spec__viverra__run
  main__run_once --> toolchain__package
  main__run_once --> tui__run
  main__run_once --> update__run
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
| [`main::lean_build`](../../../src/main.rs) | Route `endo lean build` and its subcommands |
| [`main::run`](../../../src/main.rs) | Route the Lean REPL and builds, which choose their own exit code |
| [`main::run_once`](../../../src/main.rs) | Route one-shot commands, local packages and bounded benchmark runs |
| [`main::main`](../../../src/main.rs) | Run one command, stop it on Ctrl+C, and let a token refresh finish |
<!-- arch:end items -->
