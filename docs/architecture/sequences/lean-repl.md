# Lean REPL input and session recovery

The diagram shows the cluster. With a local Lean the same session drives a `lean::repl::Worker` instead: one Lean process that runs `src/lean/repl.lean`. Cancelling an input or running out of memory ends that process, which counts as a loss.

The service keeps no journal, so Endo does. A failed input is not added to it. After a loss, `session::Session::reopen` runs the earlier inputs again, and the new one goes on from the same place.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant ext_user as Person
  participant repl as repl
  participant session as session
  participant ext_gateway as Functorial gateway
  %% repl::run
  ext_user->>repl: an input
  %% repl::Repl::run
  repl->>session: run(input)
  opt there is no session, or it was lost
  %% session::Session::create
  session->>ext_gateway: POST /lean/v1/sessions
  %% session::Session::create
  ext_gateway-->>session: a session ID and the base environment
  loop each input in the journal
  %% session::Session::reopen
  session->>ext_gateway: run it again
  end
  end
  %% session::Session::run
  session->>ext_gateway: POST the command with the last good environment
  %% session::Session::run
  ext_gateway-->>session: messages and the new environment
  Note over session: 410, 404 or 409 means lost. Reopen and try once more
  %% session::Session::run
  session-->>repl: Answer
  %% repl::Repl::close
  repl->>session: close on exit
  %% session::Session::delete
  session->>ext_gateway: DELETE the session
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | Person → `repl`: an input | [`repl::run`](../../../src/repl.rs) |
| 2 | `repl` → `session`: run(input) | [`repl::Repl::run`](../../../src/repl.rs) |
| 3 | `session` → Functorial gateway: POST /lean/v1/sessions | [`session::Session::create`](../../../src/session.rs) |
| 4 | Functorial gateway → `session`: a session ID and the base environment | [`session::Session::create`](../../../src/session.rs) |
| 5 | `session` → Functorial gateway: run it again | [`session::Session::reopen`](../../../src/session.rs) |
| 6 | `session` → Functorial gateway: POST the command with the last good environment | [`session::Session::run`](../../../src/session.rs) |
| 7 | Functorial gateway → `session`: messages and the new environment | [`session::Session::run`](../../../src/session.rs) |
| 8 | `session` → `repl`: Answer | [`session::Session::run`](../../../src/session.rs) |
| 9 | `repl` → `session`: close on exit | [`repl::Repl::close`](../../../src/repl.rs) |
| 10 | `session` → Functorial gateway: DELETE the session | [`session::Session::delete`](../../../src/session.rs) |
<!-- arch:end steps -->
