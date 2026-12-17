# One model call through Claude Code or Codex

Both programs are agents. Endo wants only the next message, so it switches off their tools, settings and history, and starts them in an empty folder. Neither accepts tool definitions from the command line. The system prompt describes Endo's tools, and `inference::local::Tagged` finds a call in the text and hides it from the screen. Only the first call counts, because the model wrote anything after it without seeing a result.

A command from `agents.json` gets the same text and answers in plain text. It reports no tokens, and its exit code says whether the answer is whole. `backend::programs` reads that file only from the home folder, because a project that could name a command could run one.

The tags that separate messages carry a random mark, so a file that the agent reads cannot pass for another message.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant inference__local as inference::local
  participant ext_claude_code as Claude Code
  participant ext_codex as Codex
  participant ext_added_agent as Added agent
  participant inference as inference
  %% inference::local::complete
  inference__local->>ext_claude_code: the system prompt and the conversation
  alt Codex is chosen
  %% inference::local::complete
  inference__local->>ext_codex: the same
  else An agent from agents.json is chosen
  %% inference::local::complete
  inference__local->>ext_added_agent: the instructions and the conversation as text
  end
  %% inference::local::complete
  ext_claude_code-->>inference__local: text, then token counts
  %% inference::local::complete
  inference__local-->>inference: a Reply with at most one tool call
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `inference::local` → Claude Code: the system prompt and the conversation | [`inference::local::complete`](../../../src/inference/local.rs) |
| 2 | `inference::local` → Codex: the same | [`inference::local::complete`](../../../src/inference/local.rs) |
| 3 | `inference::local` → Added agent: the instructions and the conversation as text | [`inference::local::complete`](../../../src/inference/local.rs) |
| 4 | Claude Code → `inference::local`: text, then token counts | [`inference::local::complete`](../../../src/inference/local.rs) |
| 5 | `inference::local` → `inference`: a Reply with at most one tool call | [`inference::local::complete`](../../../src/inference/local.rs) |
<!-- arch:end steps -->
