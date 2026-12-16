# `toolchain`

Endo pins a static Nix archive for Linux. The executable lives under ~/.endo/tools and the store under ~/.endo/root. Nix maps that store for a child process. The separate bubblewrap sandbox confines the checker. On Apple Silicon the compiler and solver run from the private cache under a macOS sandbox. `toolchain::package` runs with the caller’s permissions: the store alone is not a sandbox.

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`toolchain`](../../../src/toolchain.rs) | local | Bootstrap private checker tools without installing a system profile |
<!-- arch:end files -->

<!-- arch:begin calls -->
```mermaid
flowchart LR
  ext_bounded(["Local tools"]):::external
  ext_dot_endo(["~/.endo"]):::external
  ext_packages(["Binary caches"]):::external
  ext_worktree(["Working directory"]):::external
  main["main"]:::entry
  spec["spec"]:::core
  toolchain__Binary__get["Binary::get"]:::local
  toolchain__Tools__command["Tools::command"]:::local
  toolchain__download["download"]:::local
  toolchain__package["package"]:::local
  toolchain__prepare["prepare"]:::local
  toolchain__shell["shell"]:::local
  toolchain__zig["zig"]:::local
  main --> toolchain__package
  spec --> toolchain__Tools__command
  spec --> toolchain__prepare
  toolchain__Binary__get -.-> ext_dot_endo
  toolchain__Binary__get --> toolchain__download
  toolchain__Tools__command -.-> ext_bounded
  toolchain__Tools__command --> toolchain__shell
  toolchain__Tools__command --> toolchain__zig
  toolchain__download -.-> ext_packages
  toolchain__package -.-> ext_dot_endo
  toolchain__package -.-> ext_packages
  toolchain__package --> toolchain__prepare
  toolchain__package --> toolchain__shell
  toolchain__prepare -.-> ext_dot_endo
  toolchain__prepare --> toolchain__zig
  toolchain__shell -.-> ext_packages
  toolchain__zig -.-> ext_dot_endo
  toolchain__zig -.-> ext_worktree
  toolchain__zig --> toolchain__download
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`toolchain::download`](../../../src/toolchain.rs) | Authenticate the compressed archive before decoding |
| [`toolchain::Binary::get`](../../../src/toolchain.rs) | Atomically install one verified executable per digest |
| [`toolchain::zig`](../../../src/toolchain.rs) | Unpack the Apple Silicon compiler with its own headers |
| [`toolchain::prepare`](../../../src/toolchain.rs) | Select a private Linux chroot store or relocatable Darwin binaries |
| [`toolchain::shell`](../../../src/toolchain.rs) | Pin the registry source and keep Nix state beneath the private root |
| [`toolchain::package`](../../../src/toolchain.rs) | Run an explicitly requested package in the user store |
| [`toolchain::Tools::command`](../../../src/toolchain.rs) | Keep the C worker outside the user environment |
<!-- arch:end items -->
