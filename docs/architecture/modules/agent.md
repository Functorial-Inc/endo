# `agent`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`agent`](../../../src/agent.rs) | core | Run a turn: a request, its tool rounds and the final answer |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  accounting__append["accounting::append"]:::local
  agent__Agent__models["Agent::models"]:::core
  agent__Agent__sign_in["Agent::sign_in"]:::core
  agent__Agent__turn["Agent::turn"]:::core
  agent__request["request"]:::core
  auth__Gateway__login["auth::Gateway::login"]:::remote
  auth__creds__Store__load["auth::creds::Store::load"]:::local
  backend__current["backend::current"]:::core
  inference__Model__complete["inference::Model::complete"]:::remote
  inference__label["inference::label"]:::remote
  inference__models["inference::models"]:::remote
  kernel__admissible["kernel::admissible"]:::core
  kernel__plan["kernel::plan"]:::core
  main["main"]:::entry
  mention__expand["mention::expand"]:::local
  tools__call["tools::call"]:::local
  tools__definitions["tools::definitions"]:::local
  tui["tui"]:::ui
  agent__Agent__models --> inference__label
  agent__Agent__models --> inference__models
  agent__Agent__sign_in --> auth__Gateway__login
  agent__Agent__sign_in -.-> auth__creds__Store__load
  agent__Agent__sign_in --> backend__current
  agent__Agent__turn --> accounting__append
  agent__Agent__turn --> agent__Agent__models
  agent__Agent__turn --> agent__request
  agent__Agent__turn --> backend__current
  agent__Agent__turn --> inference__Model__complete
  agent__Agent__turn --> mention__expand
  agent__Agent__turn --> tools__call
  agent__Agent__turn --> tools__definitions
  agent__request --> kernel__admissible
  agent__request --> kernel__plan
  main --> agent__Agent__turn
  tui --> agent__Agent__models
  tui --> agent__Agent__sign_in
  tui --> agent__Agent__turn
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef ui stroke:#2f6bff,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`agent::Update`](../../../src/agent.rs) | What a turn reports while it runs, for whichever UI is listening |
| [`agent::Session`](../../../src/agent.rs) | The conversation, model choice and meter. Holds no credentials |
| [`agent::Agent`](../../../src/agent.rs) | A signed-in gateway, a working directory and one session |
| [`agent::Agent::sign_in`](../../../src/agent.rs) | Sign in through the browser if there is no credential yet |
| [`agent::Agent::models`](../../../src/agent.rs) | List the catalog, and select a model |
| [`agent::Agent::turn`](../../../src/agent.rs) | Alternate model calls and tool calls until the model answers |
| [`agent::request`](../../../src/agent.rs) | Build the request body from the turns that fit the context window |
<!-- arch:end items -->
