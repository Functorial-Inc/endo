# `update`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`update`](../../../src/update.rs) | remote | Replace this executable with a published release |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  ext_executable(["Endo executable"]):::external
  ext_releases(["Release site"]):::external
  main["main"]:::entry
  update__fetch["fetch"]:::remote
  update__install["install"]:::remote
  update__run["run"]:::remote
  main --> update__run
  update__fetch -.-> ext_releases
  update__install -.-> ext_executable
  update__install -.-> ext_releases
  update__install --> update__fetch
  update__run --> update__install
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`update::run`](../../../src/update.rs) | Pick the release site and find this executable |
| [`update::fetch`](../../../src/update.rs) | Download with a size limit |
| [`update::install`](../../../src/update.rs) | Verify a newer release, then swap it in atomically |
<!-- arch:end items -->
