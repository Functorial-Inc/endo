# `repl`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`repl`](../../../src/repl.rs) | ui | The Lean REPL: prompts, commands and printed answers |
| [`repl::line`](../../../src/repl/line.rs) | ui | The inline prompt: editing, highlighting and history |
| [`repl::paint`](../../../src/repl/paint.rs) | ui | Styled text as plain SGR escapes |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  ext_user(["Person"]):::external
  ext_worktree(["Working directory"]):::external
  lean__session_key["lean::session_key"]:::core
  main["main"]:::entry
  repl__Repl__close["Repl::close"]:::ui
  repl__Repl__command["Repl::command"]:::ui
  repl__Repl__input["Repl::input"]:::ui
  repl__Repl__run["Repl::run"]:::ui
  repl__line__Reader__new["line::Reader::new"]:::ui
  repl__line__Reader__read["line::Reader::read"]:::ui
  repl__line__key["line::key"]:::ui
  repl__line__unfinished["line::unfinished"]:::ui
  repl__paint__Colors__detect["paint::Colors::detect"]:::ui
  repl__render["render"]:::ui
  repl__run["run"]:::ui
  session__Session__close["session::Session::close"]:::remote
  session__Session__new["session::Session::new"]:::remote
  session__Session__open["session::Session::open"]:::remote
  session__Session__run["session::Session::run"]:::remote
  tui__editor__Editor__load_history["tui::editor::Editor::load_history"]:::ui
  tui__editor__Editor__save_history["tui::editor::Editor::save_history"]:::ui
  tui__editor__keymap__Editor__map_key["tui::editor::keymap::Editor::map_key"]:::ui
  tui__editor__keymap__Editor__readline["tui::editor::keymap::Editor::readline"]:::ui
  tui__editor__keymap__Keys__configured["tui::editor::keymap::Keys::configured"]:::ui
  tui__theme__system_is_light["tui::theme::system_is_light"]:::ui
  main --> repl__paint__Colors__detect
  main --> repl__run
  repl__Repl__close --> session__Session__close
  repl__Repl__command -.-> ext_worktree
  repl__Repl__command --> repl__Repl__run
  repl__Repl__command -.-> session__Session__new
  repl__Repl__command -.-> session__Session__open
  repl__Repl__input --> repl__Repl__command
  repl__Repl__input --> repl__Repl__run
  repl__Repl__run --> repl__render
  repl__Repl__run --> session__Session__run
  repl__line__Reader__new --> tui__editor__Editor__load_history
  repl__line__Reader__new -.-> tui__editor__keymap__Keys__configured
  repl__line__Reader__read -.-> ext_user
  repl__line__Reader__read --> repl__line__key
  repl__line__Reader__read --> tui__editor__Editor__save_history
  repl__line__Reader__read -.-> tui__theme__system_is_light
  repl__line__key --> repl__line__unfinished
  repl__line__key --> tui__editor__keymap__Editor__map_key
  repl__line__key --> tui__editor__keymap__Editor__readline
  repl__run -.-> ext_user
  repl__run --> lean__session_key
  repl__run --> repl__Repl__close
  repl__run --> repl__Repl__input
  repl__run --> repl__line__Reader__new
  repl__run --> repl__line__Reader__read
  repl__run --> repl__paint__Colors__detect
  repl__run -.-> session__Session__new
  repl__run -.-> session__Session__open
  repl__run -.-> tui__theme__system_is_light
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef ui stroke:#2f6bff,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end calls -->

## Annotated items

<!-- arch:begin items -->
| Item | Purpose |
| --- | --- |
| [`repl::render`](../../../src/repl.rs) | Messages, goals and one status line |
| [`repl::Repl`](../../../src/repl.rs) | A session and the output it prints to |
| [`repl::Repl::input`](../../../src/repl.rs) | Run a `:command` or Lean |
| [`repl::Repl::run`](../../../src/repl.rs) | Run Lean and print the answer |
| [`repl::Repl::command`](../../../src/repl.rs) | :reset, :env, :load and the rest |
| [`repl::Repl::close`](../../../src/repl.rs) | End the session on the way out |
| [`repl::run`](../../../src/repl.rs) | Read inputs from a terminal or a pipe until the end |
| [`repl::line::unfinished`](../../../src/repl/line.rs) | Whether Enter should add a line instead of running |
| [`repl::line::key`](../../../src/repl/line.rs) | Apply one key to the editor |
| [`repl::line::Reader`](../../../src/repl/line.rs) | The prompt and its history file |
| [`repl::line::Reader::new`](../../../src/repl/line.rs) | Load history and start an empty prompt |
| [`repl::line::Reader::read`](../../../src/repl/line.rs) | Read one input in raw mode, then restore the terminal |
| [`repl::paint::Colors::detect`](../../../src/repl/paint.rs) | How many colors this terminal shows |
<!-- arch:end items -->
