# Checking one Lean file

This is a check on Functorial. [Checking Lean on this machine](lean-local.md) is the other way. A 503 means no worker took the file, so asking again never runs it twice. `lean::check` gives up after 130 seconds.

A worker that reports `end=memory` stopped before a verdict. The editor keeps
that result with the source hash and environment. Ctrl+R points to a repair
in chat until the code changes. Ctrl+D remains available for an explicit retry.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant lean as lean
  participant ext_gateway as Functorial gateway
  loop while every worker is busy (503)
  %% lean::evaluate
  lean->>ext_gateway: POST /lean/v1/eval with env and code
  %% lean::evaluate
  lean->>lean: wait for Retry-After, or 2 to 32 s
  end
  %% lean::evaluate
  ext_gateway-->>lean: messages with severity and position
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `lean` → Functorial gateway: POST /lean/v1/eval with env and code | [`lean::evaluate`](../../../src/lean.rs) |
| 2 | `lean` → `lean`: wait for Retry-After, or 2 to 32 s | [`lean::evaluate`](../../../src/lean.rs) |
| 3 | Functorial gateway → `lean`: messages with severity and position | [`lean::evaluate`](../../../src/lean.rs) |
<!-- arch:end steps -->
