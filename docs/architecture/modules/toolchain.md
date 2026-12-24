# `toolchain`

`toolchain::runtime` uses the Nix on this machine if there is one. Otherwise Linux gets a pinned static Nix in ~/.endo/tools with its store in ~/.endo/root. Nix maps that store for a child process through a user namespace, so the host needs no /nix and no system profile. Where `toolchain::namespaces` finds that the kernel refuses, `toolchain::portable` fetches nix-portable, which does the same with proot and is slower. macOS cannot relocate a store, so without Nix its programs come from the PATH.

Nixpkgs is pinned and building from source is off: a package that is not in the binary cache is an error. Programs run with the caller’s permissions. None of these stores is a sandbox.

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`toolchain`](../../../src/toolchain.rs) | local | Find or bootstrap Nix, and run pinned packages with it |
<!-- arch:end files -->

<!-- arch:begin calls -->
```mermaid
flowchart LR
  ext_dot_endo(["~/.endo"]):::external
  ext_kernel_namespaces(["User namespaces"]):::external
  ext_nix_portable(["nix-portable"]):::external
  ext_packages(["Binary cache"]):::external
  lean["lean"]:::core
  main["main"]:::entry
  memory__held["memory::held"]:::local
  nix["nix"]:::core
  spec["spec"]:::core
  toolchain__Binary__get["Binary::get"]:::local
  toolchain__Runtime__command["Runtime::command"]:::local
  toolchain__attach_screen["attach_screen"]:::local
  toolchain__build["build"]:::local
  toolchain__can_fetch["can_fetch"]:::local
  toolchain__command["command"]:::local
  toolchain__download["download"]:::local
  toolchain__finish["finish"]:::local
  toolchain__keep["keep"]:::local
  toolchain__namespaces["namespaces"]:::local
  toolchain__package["package"]:::local
  toolchain__portable["portable"]:::local
  toolchain__progress["progress"]:::local
  toolchain__require["require"]:::local
  toolchain__runtime["runtime"]:::local
  toolchain__say["say"]:::local
  tui["tui"]:::ui
  lean --> toolchain__build
  lean --> toolchain__command
  lean --> toolchain__finish
  lean --> toolchain__keep
  lean --> toolchain__require
  lean --> toolchain__say
  main --> toolchain__package
  nix --> toolchain__command
  nix --> toolchain__finish
  nix --> toolchain__require
  nix --> toolchain__say
  spec --> toolchain__attach_screen
  spec --> toolchain__finish
  spec --> toolchain__progress
  toolchain__Binary__get -.-> ext_dot_endo
  toolchain__Binary__get --> toolchain__download
  toolchain__Runtime__command -.-> ext_packages
  toolchain__build -.-> ext_packages
  toolchain__build --> toolchain__runtime
  toolchain__command --> toolchain__Runtime__command
  toolchain__command --> toolchain__runtime
  toolchain__download -.-> ext_packages
  toolchain__download --> toolchain__say
  toolchain__finish --> memory__held
  toolchain__keep -.-> ext_dot_endo
  toolchain__keep -.-> ext_packages
  toolchain__keep --> toolchain__runtime
  toolchain__namespaces -.-> ext_kernel_namespaces
  toolchain__package -.-> ext_packages
  toolchain__package --> toolchain__Runtime__command
  toolchain__package --> toolchain__runtime
  toolchain__portable -.-> ext_nix_portable
  toolchain__portable --> toolchain__say
  toolchain__require --> toolchain__runtime
  toolchain__runtime -.-> ext_dot_endo
  toolchain__runtime --> toolchain__namespaces
  toolchain__runtime --> toolchain__portable
  tui --> toolchain__attach_screen
  tui --> toolchain__can_fetch
  tui --> toolchain__progress
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef ui stroke:#2f6bff,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`toolchain::attach_screen`](../../../src/toolchain.rs) | Keep progress off stderr while a screen is drawn |
| [`toolchain::say`](../../../src/toolchain.rs) | Report a long download or setup step |
| [`toolchain::progress`](../../../src/toolchain.rs) | The setup step in progress, if a screen should show one |
| [`toolchain::download`](../../../src/toolchain.rs) | Authenticate the compressed archive before decoding |
| [`toolchain::Binary::get`](../../../src/toolchain.rs) | Atomically install one verified executable per digest |
| [`toolchain::portable`](../../../src/toolchain.rs) | Fetch the Nix that works without user namespaces |
| [`toolchain::Runtime`](../../../src/toolchain.rs) | Where Nix packages run on this machine |
| [`toolchain::can_fetch`](../../../src/toolchain.rs) | Can this machine get packages without anyone installing something first |
| [`toolchain::namespaces`](../../../src/toolchain.rs) | Can an unprivileged process mount its own store here |
| [`toolchain::runtime`](../../../src/toolchain.rs) | Use the installed Nix, or set up a private one on Linux |
| [`toolchain::Runtime::command`](../../../src/toolchain.rs) | Pin the package source, drop the caller's environment and never build from source |
| [`toolchain::command`](../../../src/toolchain.rs) | A command with these packages on its PATH, whatever provides them here |
| [`toolchain::require`](../../../src/toolchain.rs) | Say what to install on a Mac that has neither Nix nor the program |
| [`toolchain::OverBudget`](../../../src/toolchain.rs) | A program was stopped because it took more memory than it was allowed |
| [`toolchain::keep`](../../../src/toolchain.rs) | Keep packages that installed toolchains point into from being garbage collected |
| [`toolchain::build`](../../../src/toolchain.rs) | Build a pinned flake that no cache holds, and keep it from being garbage collected |
| [`toolchain::finish`](../../../src/toolchain.rs) | Run a program to its end with a deadline and a memory budget, and stop its whole process group on cancel |
| [`toolchain::package`](../../../src/toolchain.rs) | Run an explicitly requested package in the user store |
<!-- arch:end items -->
