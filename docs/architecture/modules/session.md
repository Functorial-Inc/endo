# `session`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`session`](../../../src/session.rs) | remote | A Lean session that survives being lost |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  auth__Gateway__send["auth::Gateway::send"]:::remote
  backend__current["backend::current"]:::core
  ext_gateway(["Functorial gateway"]):::external
  lean__repl__Worker__start["lean::repl::Worker::start"]:::local
  repl["repl"]:::ui
  session__Reply__gone["Reply::gone"]:::remote
  session__Session__close["Session::close"]:::remote
  session__Session__command["Session::command"]:::remote
  session__Session__create["Session::create"]:::remote
  session__Session__delete["Session::delete"]:::remote
  session__Session__new["Session::new"]:::remote
  session__Session__open["Session::open"]:::remote
  session__Session__reopen["Session::reopen"]:::remote
  session__Session__run["Session::run"]:::remote
  session__call["call"]:::remote
  repl --> session__Session__close
  repl --> session__Session__new
  repl --> session__Session__open
  repl --> session__Session__run
  session__Session__close --> session__Session__delete
  session__Session__command -.-> ext_gateway
  session__Session__command --> session__call
  session__Session__create -.-> ext_gateway
  session__Session__create --> lean__repl__Worker__start
  session__Session__create --> session__call
  session__Session__delete -.-> ext_gateway
  session__Session__new --> backend__current
  session__Session__open --> session__Session__reopen
  session__Session__reopen --> session__Reply__gone
  session__Session__reopen --> session__Session__command
  session__Session__reopen --> session__Session__create
  session__Session__reopen --> session__Session__delete
  session__Session__run --> session__Reply__gone
  session__Session__run --> session__Session__command
  session__Session__run --> session__Session__open
  session__call -.-> auth__Gateway__send
  session__call -.-> ext_gateway
  classDef ui stroke:#2f6bff,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`session::Answer`](../../../src/session.rs) | What Lean said about one input |
| [`session::Reply::gone`](../../../src/session.rs) | Tell a lost session from any other failure |
| [`session::call`](../../../src/session.rs) | Send a request, and ask again while Lean is busy |
| [`session::Host`](../../../src/session.rs) | Who runs the inputs: the cluster, or a Lean process on this machine |
| [`session::Session`](../../../src/session.rs) | A session ID and the journal of inputs that can rebuild it |
| [`session::Session::new`](../../../src/session.rs) | Remember the environment. Nothing is opened yet |
| [`session::Session::open`](../../../src/session.rs) | Make sure there is a live session |
| [`session::Session::create`](../../../src/session.rs) | Ask for a session on an environment |
| [`session::Session::reopen`](../../../src/session.rs) | Open a new session and run the journal again |
| [`session::Session::command`](../../../src/session.rs) | Run Lean on an environment |
| [`session::Session::run`](../../../src/session.rs) | Run one input, restoring a lost session once |
| [`session::Session::delete`](../../../src/session.rs) | Give the slot back. Failure is fine |
| [`session::Session::close`](../../../src/session.rs) | End the session at the service |
<!-- arch:end items -->
