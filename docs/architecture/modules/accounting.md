# `accounting`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`accounting`](../../../src/accounting.rs) | local | Estimate spend and keep the local ledger |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  accounting__append["append"]:::local
  accounting__report["report"]:::local
  agent["agent"]:::core
  ext_ledger(["Spend ledger"]):::external
  main["main"]:::entry
  spec["spec"]:::core
  accounting__append -.-> ext_ledger
  accounting__report -.-> ext_ledger
  agent --> accounting__append
  main --> accounting__report
  spec --> accounting__append
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`accounting::Usage`](../../../src/accounting.rs) | Tokens and estimated cost of one call |
| [`accounting::Meter`](../../../src/accounting.rs) | What the footer shows: context size and session totals |
| [`accounting::append`](../../../src/accounting.rs) | Record one model call. Never its text |
| [`accounting::report`](../../../src/accounting.rs) | Total the ledger for `endo accounting` |
<!-- arch:end items -->
