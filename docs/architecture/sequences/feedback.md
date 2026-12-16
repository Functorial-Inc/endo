# Rating an answer

The score alone is sent unless the person previews the text and agrees to share it. `tui::feedback::send` retries only while the gateway is still settling the call.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant tui as tui
  participant tui__feedback as tui::feedback
  participant ext_user as Person
  participant ext_gateway as Functorial gateway
  %% tui::run
  tui->>tui__feedback: offer(prompt, reply)
  %% tui::feedback::Feedback::rate
  ext_user->>tui__feedback: 0 to 3, after Tab and y to share the text
  loop while the call is still settling, three tries
  %% tui::feedback::send
  tui__feedback->>ext_gateway: POST /infer/v1/feedback
  %% tui::feedback::send
  ext_gateway-->>tui__feedback: saved, already rated or call_pending
  end
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `tui` → `tui::feedback`: offer(prompt, reply) | [`tui::run`](../../../src/tui.rs) |
| 2 | Person → `tui::feedback`: 0 to 3, after Tab and y to share the text | [`tui::feedback::Feedback::rate`](../../../src/tui/feedback.rs) |
| 3 | `tui::feedback` → Functorial gateway: POST /infer/v1/feedback | [`tui::feedback::send`](../../../src/tui/feedback.rs) |
| 4 | Functorial gateway → `tui::feedback`: saved, already rated or call_pending | [`tui::feedback::send`](../../../src/tui/feedback.rs) |
<!-- arch:end steps -->
