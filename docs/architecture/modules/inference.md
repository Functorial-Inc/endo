# `inference`

A stream ending with `finish_reason` set to `length` yields
`inference::OutputLimit`. The caller receives any reported usage and
discards the incomplete reply, including apparently valid tool calls.
Network errors and streams missing their final marker bypass this recovery.

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`inference`](../../../src/inference.rs) | remote | Model catalog and the streamed messages API |
| [`inference::local`](../../../src/inference/local.rs) | local | Answer model calls with Claude Code, Codex or a command from agents.json |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  agent["agent"]:::core
  auth__Gateway__send["auth::Gateway::send"]:::remote
  auth__checked["auth::checked"]:::remote
  backend__current["backend::current"]:::core
  backend__find["backend::find"]:::core
  backend__programs["backend::programs"]:::core
  ext_added_agent(["Added agent"]):::external
  ext_claude_code(["Claude Code"]):::external
  ext_codex(["Codex"]):::external
  ext_gateway(["Functorial gateway"]):::external
  inference__Model__complete["Model::complete"]:::remote
  inference__Stream__feed["Stream::feed"]:::remote
  inference__Stream__finish["Stream::finish"]:::remote
  inference__label["label"]:::remote
  inference__local__added["local::added"]:::local
  inference__local__catalog["local::catalog"]:::local
  inference__local__claude["local::claude"]:::local
  inference__local__codex["local::codex"]:::local
  inference__local__codex_tools["local::codex_tools"]:::local
  inference__local__command["local::command"]:::local
  inference__local__complete["local::complete"]:::local
  inference__local__prompt["local::prompt"]:::local
  inference__models["models"]:::remote
  inference__preferred["preferred"]:::remote
  main["main"]:::entry
  spec["spec"]:::core
  tui["tui"]:::ui
  agent --> inference__Model__complete
  agent --> inference__label
  agent --> inference__models
  inference__Model__complete -.-> auth__Gateway__send
  inference__Model__complete --> auth__checked
  inference__Model__complete -.-> ext_gateway
  inference__Model__complete --> inference__Stream__feed
  inference__Model__complete -.-> inference__Stream__finish
  inference__Model__complete --> inference__local__complete
  inference__label --> backend__current
  inference__label --> inference__local__catalog
  inference__local__added --> backend__find
  inference__local__added --> backend__programs
  inference__local__added -.-> ext_added_agent
  inference__local__catalog --> backend__programs
  inference__local__codex_tools -.-> ext_codex
  inference__local__command -.-> ext_claude_code
  inference__local__command -.-> ext_codex
  inference__local__command --> inference__local__codex_tools
  inference__local__complete --> backend__find
  inference__local__complete -.-> ext_added_agent
  inference__local__complete -.-> ext_claude_code
  inference__local__complete -.-> ext_codex
  inference__local__complete --> inference__local__added
  inference__local__complete --> inference__local__claude
  inference__local__complete --> inference__local__codex
  inference__local__complete --> inference__local__command
  inference__local__complete --> inference__local__prompt
  inference__models -.-> auth__Gateway__send
  inference__models --> auth__checked
  inference__models --> backend__current
  inference__models -.-> ext_gateway
  inference__models --> inference__local__catalog
  inference__preferred --> inference__label
  inference__preferred --> inference__models
  main --> inference__label
  spec --> inference__Model__complete
  spec --> inference__label
  spec --> inference__preferred
  tui --> inference__label
  classDef entry stroke:#6b4bd6,stroke-width:2px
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
| [`inference::OutputLimit`](../../../src/inference.rs) | Distinguish a truncated generation from transport errors and invalid streams |
| [`inference::Model`](../../../src/inference.rs) | One catalog entry: window, output limit and price |
| [`inference::label`](../../../src/inference.rs) | The default model's ID, to show before the catalog is read |
| [`inference::preferred`](../../../src/inference.rs) | The default model of the chosen provider |
| [`inference::models`](../../../src/inference.rs) | Fetch and validate the model catalog |
| [`inference::Model::complete`](../../../src/inference.rs) | Stream one model call, and report its usage even when it fails |
| [`inference::Reply`](../../../src/inference.rs) | A complete answer: text, tool calls and a rateable request ID |
| [`inference::Stream::feed`](../../../src/inference.rs) | Fold one SSE line into text, tool calls and usage |
| [`inference::Stream::finish`](../../../src/inference.rs) | Accept a reply only if the stream ended in a usable state |
| [`inference::local::catalog`](../../../src/inference/local.rs) | The models a local program offers. Its subscription pays, so they have no price |
| [`inference::local::prompt`](../../../src/inference/local.rs) | Turn a request body into a system prompt and one text prompt |
| [`inference::local::Tagged`](../../../src/inference/local.rs) | Show the text of an answer as it arrives, and keep a tool call out of it |
| [`inference::local::claude`](../../../src/inference/local.rs) | Read one line of Claude Code's stream-json |
| [`inference::local::codex`](../../../src/inference/local.rs) | Read one line of `codex exec --json` |
| [`inference::local::codex_tools`](../../../src/inference/local.rs) | Name the Codex features to switch off, among those this version knows |
| [`inference::local::command`](../../../src/inference/local.rs) | Build a call with no tools, settings, history or project files |
| [`inference::local::added`](../../../src/inference/local.rs) | Start a command from agents.json. It finds the instructions in `{system}` or above the conversation |
| [`inference::local::complete`](../../../src/inference/local.rs) | Get the next message from a local program, and report its usage even when it fails |
<!-- arch:end items -->
