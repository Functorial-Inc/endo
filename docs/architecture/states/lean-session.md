# Lean session

A session is lost in the same way on the cluster and on this machine, where losing it means that the Lean process ended. The states are implied by two fields of `session::Session`: whether it has an ID, and whether it knows the session is lost.

<!-- arch:begin diagram -->
```mermaid
stateDiagram-v2
  direction LR
  [*] --> Unopened: new
  Unopened --> Open: create
  Lost --> Open: reopen, and replay the journal
  Open --> Lost: 410, or an unknown session or environment
  Open --> Lost: the input ran out of time or memory
  Open --> Closed: close
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Transition | In the code |
| --- | --- | --- |
| 1 | [*] → Unopened: new | [`session::Session::new`](../../../src/session.rs) |
| 2 | Unopened → Open: create | [`session::Session::create`](../../../src/session.rs) |
| 3 | Lost → Open: reopen, and replay the journal | [`session::Session::reopen`](../../../src/session.rs) |
| 4 | Open → Lost: 410, or an unknown session or environment | [`session::Session::run`](../../../src/session.rs) |
| 5 | Open → Lost: the input ran out of time or memory | [`session::Session::run`](../../../src/session.rs) |
| 6 | Open → Closed: close | [`session::Session::close`](../../../src/session.rs) |
<!-- arch:end steps -->
