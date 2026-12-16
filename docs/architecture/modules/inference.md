# `inference`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`inference`](../../../src/inference.rs) | remote | Model catalog and the streamed messages API |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  agent["agent"]:::core
  auth__Gateway__send["auth::Gateway::send"]:::remote
  auth__checked["auth::checked"]:::remote
  ext_gateway(["Functorial gateway"]):::external
  inference__Model__complete["Model::complete"]:::remote
  inference__Stream__feed["Stream::feed"]:::remote
  inference__Stream__finish["Stream::finish"]:::remote
  inference__models["models"]:::remote
  spec["spec"]:::core
  agent --> inference__Model__complete
  agent --> inference__models
  inference__Model__complete -.-> auth__Gateway__send
  inference__Model__complete --> auth__checked
  inference__Model__complete -.-> ext_gateway
  inference__Model__complete --> inference__Stream__feed
  inference__Model__complete -.-> inference__Stream__finish
  inference__models -.-> auth__Gateway__send
  inference__models --> auth__checked
  inference__models -.-> ext_gateway
  spec --> inference__Model__complete
  spec --> inference__models
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`inference::Model`](../../../src/inference.rs) | One catalog entry: window, output limit and price |
| [`inference::models`](../../../src/inference.rs) | Fetch and validate the model catalog |
| [`inference::Model::complete`](../../../src/inference.rs) | Stream one model call, and report its usage even when it fails |
| [`inference::Reply`](../../../src/inference.rs) | A complete answer: text, tool calls and a rateable request ID |
| [`inference::Stream::feed`](../../../src/inference.rs) | Fold one SSE line into text, tool calls and usage |
| [`inference::Stream::finish`](../../../src/inference.rs) | Accept a reply only if the stream ended in a usable state |
<!-- arch:end items -->
