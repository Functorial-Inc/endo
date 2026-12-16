# `toolchain`

Endo pins a static Nix archive for Linux. The executable lives under ~/.endo/tools and the store under ~/.endo/root. Nix maps that store for a child process, so the host needs no /nix and no system profile. `toolchain::package` runs with the caller’s permissions. The store is not a sandbox.

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`toolchain`](../../../src/toolchain.rs) | local | Bootstrap a private Nix store without installing a system profile |
<!-- arch:end files -->

<!-- arch:begin calls -->
```mermaid
flowchart LR
  ext_dot_endo(["~/.endo"]):::external
  ext_packages(["Binary cache"]):::external
  main["main"]:::entry
  toolchain__Binary__get["Binary::get"]:::local
  toolchain__download["download"]:::local
  toolchain__package["package"]:::local
  toolchain__prepare["prepare"]:::local
  toolchain__shell["shell"]:::local
  main --> toolchain__package
  toolchain__Binary__get -.-> ext_dot_endo
  toolchain__Binary__get --> toolchain__download
  toolchain__download -.-> ext_packages
  toolchain__package -.-> ext_dot_endo
  toolchain__package -.-> ext_packages
  toolchain__package --> toolchain__prepare
  toolchain__package --> toolchain__shell
  toolchain__prepare -.-> ext_dot_endo
  toolchain__shell -.-> ext_packages
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`toolchain::download`](../../../src/toolchain.rs) | Authenticate the compressed archive before decoding |
| [`toolchain::Binary::get`](../../../src/toolchain.rs) | Atomically install one verified executable per digest |
| [`toolchain::prepare`](../../../src/toolchain.rs) | Install the pinned Nix client and create the private chroot store |
| [`toolchain::shell`](../../../src/toolchain.rs) | Pin the registry source and keep Nix state beneath the private root |
| [`toolchain::package`](../../../src/toolchain.rs) | Run an explicitly requested package in the user store |
<!-- arch:end items -->
