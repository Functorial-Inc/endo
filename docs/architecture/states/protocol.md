# Conversation protocol

`kernel::step` is the whole protocol. Any event without an arrow here is refused, and `kernel::admissible` blocks a request built from it.

<!-- arch:begin diagram -->
```mermaid
stateDiagram-v2
  direction LR
  User --> Assistant: UserText
  Assistant --> User: AssistantText
  Assistant --> Tools: AssistantCalls(n)
  Tools --> Tools: ToolResult, more pending
  Tools --> Assistant: the last ToolResult
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Transition | In the code |
| --- | --- | --- |
| 1 | User → Assistant: UserText | [`kernel::step`](../../../src/kernel.rs) |
| 2 | Assistant → User: AssistantText | [`kernel::step`](../../../src/kernel.rs) |
| 3 | Assistant → Tools: AssistantCalls(n) | [`kernel::step`](../../../src/kernel.rs) |
| 4 | Tools → Tools: ToolResult, more pending | [`kernel::step`](../../../src/kernel.rs) |
| 5 | Tools → Assistant: the last ToolResult | [`kernel::step`](../../../src/kernel.rs) |
<!-- arch:end steps -->
