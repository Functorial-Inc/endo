# The rating question

`tui::feedback::Panel` is private to the terminal. Nothing leaves before a score is pressed.

<!-- arch:begin diagram -->
```mermaid
stateDiagram-v2
  direction LR
  Question --> Hidden: 0–3 or Esc
  Preview --> Hidden: 0–3 or Esc
  Sharing --> Hidden: 0–3 or Esc
  [*] --> Hidden: start
  Hidden --> Question: a complete answer, or Ctrl+G
  Question --> Preview: Tab
  Preview --> Sharing: y
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Transition | In the code |
| --- | --- | --- |
| 1 | Question → Hidden: 0–3 or Esc | [`tui::feedback::Feedback::dismiss`](../../../src/tui/feedback.rs) |
| 2 | Preview → Hidden: 0–3 or Esc | [`tui::feedback::Feedback::dismiss`](../../../src/tui/feedback.rs) |
| 3 | Sharing → Hidden: 0–3 or Esc | [`tui::feedback::Feedback::dismiss`](../../../src/tui/feedback.rs) |
| 4 | [*] → Hidden: start | [`tui::feedback::Feedback::open`](../../../src/tui/feedback.rs) |
| 5 | Hidden → Question: a complete answer, or Ctrl+G | [`tui::feedback::Feedback::open`](../../../src/tui/feedback.rs) |
| 6 | Question → Preview: Tab | [`tui::feedback::Feedback::preview`](../../../src/tui/feedback.rs) |
| 7 | Preview → Sharing: y | [`tui::feedback::Feedback::allow_sharing`](../../../src/tui/feedback.rs) |
<!-- arch:end steps -->
