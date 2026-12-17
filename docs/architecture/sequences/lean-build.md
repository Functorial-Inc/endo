# Building a Lake project

The diagram shows the cluster. With a local Lean, `lean::project::create` starts a detached Endo that fetches, builds and saves its state in `~/.endo/builds`. It holds a lock for as long as it lives, so `status` can tell a running build from one that was killed.

The build service has no route to the internet to look up a branch, so Endo resolves it first. Ctrl+C stops watching and leaves the build running.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant main as main
  participant build as build
  participant ext_git as git
  participant ext_gateway as Functorial gateway
  participant ext_user as Person
  %% main::lean_build
  main->>build: start(git, rev, targets)
  %% build::resolve
  build->>ext_git: ls-remote, unless given a full commit
  %% build::resolve
  ext_git-->>build: the commit
  %% build::start
  build->>ext_gateway: POST /lean/v1/builds with git and commit
  %% build::start
  ext_gateway-->>build: build ID and state
  loop with --watch, until it is ok, failed or canceled
  %% build::watch
  build->>ext_gateway: GET /lean/v1/builds/{id}
  end
  %% build::watch
  build->>ext_user: status, and the key that opens a REPL
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `main` → `build`: start(git, rev, targets) | [`main::lean_build`](../../../src/main.rs) |
| 2 | `build` → git: ls-remote, unless given a full commit | [`build::resolve`](../../../src/build.rs) |
| 3 | git → `build`: the commit | [`build::resolve`](../../../src/build.rs) |
| 4 | `build` → Functorial gateway: POST /lean/v1/builds with git and commit | [`build::start`](../../../src/build.rs) |
| 5 | Functorial gateway → `build`: build ID and state | [`build::start`](../../../src/build.rs) |
| 6 | `build` → Functorial gateway: GET /lean/v1/builds/{id} | [`build::watch`](../../../src/build.rs) |
| 7 | `build` → Person: status, and the key that opens a REPL | [`build::watch`](../../../src/build.rs) |
<!-- arch:end steps -->
