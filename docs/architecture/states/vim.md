# Vim modes

These apply when the keymap is `vim`. Emacs keys have no modes.

<!-- arch:begin diagram -->
```mermaid
stateDiagram-v2
  direction LR
  Pending --> Normal: Esc, or a finished d or y
  [*] --> Insert: open
  Insert --> Normal: Esc
  Pending --> Insert: cc, cw or c$
  Normal --> Insert: i a o I A O C
  Normal --> Pending: d c y g
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Transition | In the code |
| --- | --- | --- |
| 1 | Pending → Normal: Esc, or a finished d or y | [`tui::editor::keymap::Editor::map_key`](../../../src/tui/editor/keymap.rs) |
| 2 | [*] → Insert: open | [`tui::editor::keymap::Editor::map_key`](../../../src/tui/editor/keymap.rs) |
| 3 | Insert → Normal: Esc | [`tui::editor::keymap::Editor::map_key`](../../../src/tui/editor/keymap.rs) |
| 4 | Pending → Insert: cc, cw or c$ | [`tui::editor::keymap::Editor::map_key`](../../../src/tui/editor/keymap.rs) |
| 5 | Normal → Insert: i a o I A O C | [`tui::editor::keymap::Editor::map_key`](../../../src/tui/editor/keymap.rs) |
| 6 | Normal → Pending: d c y g | [`tui::editor::keymap::Editor::map_key`](../../../src/tui/editor/keymap.rs) |
<!-- arch:end steps -->
