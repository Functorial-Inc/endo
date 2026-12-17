# One agent turn

`endo run` follows the same path and prints to the terminal through `tui::print::Printer`, which holds a line back while later text could still change how it reads. Tools run one at a time, in order, so a Lean check sees the edit before it. A stream that closes early is an error even if its last tool call looks complete.

If the gateway reports an output limit, the next round requests smaller
steps. This retry is available once per turn and counts toward the round
limit. The agent keeps completed tool results and accounts for both calls.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant ext_user as Person
  participant tui as tui
  participant agent as agent
  participant inference as inference
  participant ext_gateway as Functorial gateway
  participant mention as mention
  participant ext_worktree as Working directory
  participant kernel as kernel
  participant accounting as accounting
  participant ext_ledger as Spend ledger
  participant tools as tools
  participant nix as nix
  participant shell as shell
  participant lean as lean
  %% tui::input::Chat::submit
  ext_user->>tui: a prompt
  %% tui::work
  tui->>agent: turn(prompt, notes)
  opt no model is selected yet
  %% agent::Agent::turn
  agent->>inference: models()
  %% inference::models
  inference->>ext_gateway: GET /infer/v1/models
  end
  %% agent::Agent::turn
  agent->>mention: expand(prompt)
  %% mention::expand
  mention->>ext_worktree: read each @path
  loop until a reply asks for no tools, at most 64 rounds
  %% agent::request
  agent->>kernel: plan what fits, then check the transcript is admissible
  %% agent::Agent::turn
  agent->>inference: complete(body)
  %% inference::Model::complete
  inference->>ext_gateway: POST /infer/v1/messages
  %% inference::Model::complete
  ext_gateway-->>inference: SSE deltas until [DONE]
  %% inference::Model::complete
  inference-->>agent: text as it arrives, then a Reply
  %% agent::Agent::turn
  agent->>accounting: append(model, usage)
  %% accounting::append
  accounting->>ext_ledger: one JSON line
  opt the reply asks for tools
  loop each call, in order
  %% agent::Agent::turn
  agent->>tools: call(name, args)
  alt nix_check
  %% tools::call
  tools->>nix: check(tool, code)
  else list, read, write or edit a file
  %% tools::call
  tools->>ext_worktree: relative paths only
  else shell
  %% tools::call
  tools->>shell: run(command)
  else lean_check
  %% tools::call
  tools->>lean: check(code)
  end
  %% tools::call
  tools-->>agent: output, at most 16 KiB
  end
  end
  end
  %% agent::Agent::turn
  agent-->>tui: the final Reply
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | Person → `tui`: a prompt | [`tui::input::Chat::submit`](../../../src/tui/input.rs) |
| 2 | `tui` → `agent`: turn(prompt, notes) | [`tui::work`](../../../src/tui.rs) |
| 3 | `agent` → `inference`: models() | [`agent::Agent::turn`](../../../src/agent.rs) |
| 4 | `inference` → Functorial gateway: GET /infer/v1/models | [`inference::models`](../../../src/inference.rs) |
| 5 | `agent` → `mention`: expand(prompt) | [`agent::Agent::turn`](../../../src/agent.rs) |
| 6 | `mention` → Working directory: read each @path | [`mention::expand`](../../../src/mention.rs) |
| 7 | `agent` → `kernel`: plan what fits, then check the transcript is admissible | [`agent::request`](../../../src/agent.rs) |
| 8 | `agent` → `inference`: complete(body) | [`agent::Agent::turn`](../../../src/agent.rs) |
| 9 | `inference` → Functorial gateway: POST /infer/v1/messages | [`inference::Model::complete`](../../../src/inference.rs) |
| 10 | Functorial gateway → `inference`: SSE deltas until [DONE] | [`inference::Model::complete`](../../../src/inference.rs) |
| 11 | `inference` → `agent`: text as it arrives, then a Reply | [`inference::Model::complete`](../../../src/inference.rs) |
| 12 | `agent` → `accounting`: append(model, usage) | [`agent::Agent::turn`](../../../src/agent.rs) |
| 13 | `accounting` → Spend ledger: one JSON line | [`accounting::append`](../../../src/accounting.rs) |
| 14 | `agent` → `tools`: call(name, args) | [`agent::Agent::turn`](../../../src/agent.rs) |
| 15 | `tools` → `nix`: check(tool, code) | [`tools::call`](../../../src/tools.rs) |
| 16 | `tools` → Working directory: relative paths only | [`tools::call`](../../../src/tools.rs) |
| 17 | `tools` → `shell`: run(command) | [`tools::call`](../../../src/tools.rs) |
| 18 | `tools` → `lean`: check(code) | [`tools::call`](../../../src/tools.rs) |
| 19 | `tools` → `agent`: output, at most 16 KiB | [`tools::call`](../../../src/tools.rs) |
| 20 | `agent` → `tui`: the final Reply | [`agent::Agent::turn`](../../../src/agent.rs) |
<!-- arch:end steps -->
