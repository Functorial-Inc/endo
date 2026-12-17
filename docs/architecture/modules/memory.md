# `memory`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`memory`](../../../src/memory.rs) | local | Read how much memory is free, and how much a program holds |
<!-- arch:end files -->

<!-- arch:begin calls -->
```mermaid
flowchart LR
  lean["lean"]:::core
  memory__available["available"]:::local
  memory__held["held"]:::local
  toolchain["toolchain"]:::local
  lean --> memory__available
  lean --> memory__held
  toolchain --> memory__held
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
```
<!-- arch:end calls -->

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`memory::held`](../../../src/memory.rs) | Private memory of every process in a group, in MiB |
| [`memory::available`](../../../src/memory.rs) | Memory a new program could take, in MiB, within this container's limit |
<!-- arch:end items -->
