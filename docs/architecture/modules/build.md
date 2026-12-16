# `build`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`build`](../../../src/build.rs) | remote | Build a Lake project on the cluster |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  auth__Gateway__send["auth::Gateway::send"]:::remote
  build__answer["answer"]:::remote
  build__cancel["cancel"]:::remote
  build__list["list"]:::remote
  build__log["log"]:::remote
  build__resolve["resolve"]:::remote
  build__start["start"]:::remote
  build__status["status"]:::remote
  build__watch["watch"]:::remote
  ext_gateway(["Functorial gateway"]):::external
  ext_git(["git"]):::external
  main["main"]:::entry
  build__cancel -.-> auth__Gateway__send
  build__cancel --> build__answer
  build__cancel -.-> ext_gateway
  build__list -.-> auth__Gateway__send
  build__list -.-> build__answer
  build__list -.-> ext_gateway
  build__log -.-> auth__Gateway__send
  build__log -.-> build__answer
  build__log -.-> ext_gateway
  build__resolve -.-> ext_git
  build__start -.-> auth__Gateway__send
  build__start --> build__answer
  build__start --> build__resolve
  build__start --> build__watch
  build__start -.-> ext_gateway
  build__status -.-> auth__Gateway__send
  build__status -.-> build__answer
  build__status --> build__watch
  build__status -.-> ext_gateway
  build__watch -.-> auth__Gateway__send
  build__watch -.-> build__answer
  build__watch -.-> ext_gateway
  main --> build__cancel
  main --> build__list
  main --> build__log
  main --> build__start
  main --> build__status
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`build::answer`](../../../src/build.rs) | JSON, or one sentence for why there is none |
| [`build::resolve`](../../../src/build.rs) | Turn a branch or tag into the commit the service needs |
| [`build::watch`](../../../src/build.rs) | Print each change until the build ends |
| [`build::start`](../../../src/build.rs) | Start a build, and perhaps follow it |
| [`build::status`](../../../src/build.rs) | Show one build |
| [`build::log`](../../../src/build.rs) | Print the end of a log |
| [`build::list`](../../../src/build.rs) | List builds |
| [`build::cancel`](../../../src/build.rs) | Stop a build and keep its volume |
<!-- arch:end items -->
