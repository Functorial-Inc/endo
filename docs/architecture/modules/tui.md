# `tui`

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`tui`](../../../src/tui.rs) | ui | The standalone chat: its state and event loop |
| [`tui::editor`](../../../src/tui/editor.rs) | ui | The line editor under every prompt, with no terminal in it |
| [`tui::editor::keymap`](../../../src/tui/editor/keymap.rs) | ui | Emacs and Vim keys for every editor |
| [`tui::feedback`](../../../src/tui/feedback.rs) | ui | Ask for a rating, and send only what was agreed to |
| [`tui::highlight`](../../../src/tui/highlight.rs) | ui | Lean syntax colors |
| [`tui::input`](../../../src/tui/input.rs) | ui | Keys, commands and completion in the chat |
| [`tui::latex`](../../../src/tui/latex.rs) | ui | TeX math as Unicode |
| [`tui::pointer`](../../../src/tui/pointer.rs) | ui | Mouse input in the chat |
| [`tui::restart`](../../../src/tui/restart.rs) | local | Hand the conversation to a new executable |
| [`tui::screen`](../../../src/tui/screen.rs) | ui | Render Markdown in chat and specification reviews and distinguish local shell commands from agent prompts |
| [`tui::symbols`](../../../src/tui/symbols.rs) | ui | The Lean `\name` abbreviation table |
| [`tui::theme`](../../../src/tui/theme.rs) | ui | Light and dark palettes that follow the system |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  agent__Agent__models["agent::Agent::models"]:::core
  agent__Agent__sign_in["agent::Agent::sign_in"]:::core
  agent__Agent__turn["agent::Agent::turn"]:::core
  auth__Gateway__send["auth::Gateway::send"]:::remote
  auth__finish_refresh["auth::finish_refresh"]:::remote
  ext_desktop(["Desktop"]):::external
  ext_dot_endo(["~/.endo"]):::external
  ext_executable(["Endo executable"]):::external
  ext_gateway(["Functorial gateway"]):::external
  ext_handoff(["Restart file"]):::external
  ext_user(["Person"]):::external
  main["main"]:::entry
  mention__list["mention::list"]:::local
  repl["repl"]:::ui
  shell__run["shell::run"]:::local
  spec["spec"]:::core
  tui__Chat__start["Chat::start"]:::ui
  tui__Chat__start_shell["Chat::start_shell"]:::ui
  tui__editor__Editor__load_history["editor::Editor::load_history"]:::ui
  tui__editor__Editor__save_history["editor::Editor::save_history"]:::ui
  tui__editor__keymap__Editor__map_key["editor::keymap::Editor::map_key"]:::ui
  tui__editor__keymap__Keys__configured["editor::keymap::Keys::configured"]:::ui
  tui__feedback__Feedback__allow_sharing["feedback::Feedback::allow_sharing"]:::ui
  tui__feedback__Feedback__dismiss["feedback::Feedback::dismiss"]:::ui
  tui__feedback__Feedback__offer["feedback::Feedback::offer"]:::ui
  tui__feedback__Feedback__open["feedback::Feedback::open"]:::ui
  tui__feedback__Feedback__preview["feedback::Feedback::preview"]:::ui
  tui__feedback__Feedback__rate["feedback::Feedback::rate"]:::ui
  tui__feedback__send["feedback::send"]:::ui
  tui__input__Chat__input["input::Chat::input"]:::ui
  tui__input__Chat__submit["input::Chat::submit"]:::ui
  tui__input__clipboard["input::clipboard"]:::ui
  tui__restart__exec["restart::exec"]:::local
  tui__restart__load["restart::load"]:::local
  tui__restart__prepare["restart::prepare"]:::local
  tui__run["run"]:::ui
  tui__screen__Chat__draw["screen::Chat::draw"]:::ui
  tui__theme__follow_system["theme::follow_system"]:::ui
  tui__theme__system_is_light["theme::system_is_light"]:::ui
  tui__work["work"]:::ui
  main --> tui__run
  repl --> tui__editor__Editor__load_history
  repl --> tui__editor__Editor__save_history
  repl --> tui__editor__keymap__Editor__map_key
  repl --> tui__editor__keymap__Keys__configured
  repl --> tui__theme__system_is_light
  spec --> tui__editor__keymap__Editor__map_key
  spec --> tui__editor__keymap__Keys__configured
  spec --> tui__theme__follow_system
  spec --> tui__theme__system_is_light
  tui__Chat__start --> tui__editor__Editor__load_history
  tui__Chat__start -.-> tui__editor__keymap__Keys__configured
  tui__Chat__start --> tui__restart__load
  tui__Chat__start_shell --> shell__run
  tui__editor__Editor__load_history -.-> ext_dot_endo
  tui__editor__Editor__save_history -.-> ext_dot_endo
  tui__editor__keymap__Keys__configured -.-> ext_dot_endo
  tui__feedback__Feedback__offer -.-> tui__feedback__Feedback__dismiss
  tui__feedback__Feedback__offer --> tui__feedback__Feedback__open
  tui__feedback__Feedback__rate --> tui__feedback__Feedback__dismiss
  tui__feedback__send -.-> auth__Gateway__send
  tui__feedback__send -.-> ext_gateway
  tui__input__Chat__input --> mention__list
  tui__input__Chat__input --> tui__editor__keymap__Editor__map_key
  tui__input__Chat__input --> tui__feedback__Feedback__allow_sharing
  tui__input__Chat__input --> tui__feedback__Feedback__dismiss
  tui__input__Chat__input --> tui__feedback__Feedback__open
  tui__input__Chat__input --> tui__feedback__Feedback__preview
  tui__input__Chat__input --> tui__feedback__Feedback__rate
  tui__input__Chat__input --> tui__input__Chat__submit
  tui__input__Chat__input --> tui__input__clipboard
  tui__input__Chat__submit --> tui__editor__Editor__save_history
  tui__input__Chat__submit -.-> tui__feedback__Feedback__dismiss
  tui__input__clipboard -.-> ext_desktop
  tui__restart__exec -.-> ext_executable
  tui__restart__load -.-> ext_handoff
  tui__restart__prepare -.-> ext_handoff
  tui__run --> auth__finish_refresh
  tui__run -.-> ext_executable
  tui__run -.-> ext_user
  tui__run --> tui__Chat__start
  tui__run --> tui__Chat__start_shell
  tui__run -.-> tui__feedback__Feedback__dismiss
  tui__run --> tui__feedback__Feedback__offer
  tui__run --> tui__input__Chat__input
  tui__run --> tui__restart__exec
  tui__run --> tui__restart__prepare
  tui__run --> tui__screen__Chat__draw
  tui__run --> tui__theme__follow_system
  tui__run --> tui__work
  tui__screen__Chat__draw --> tui__feedback__Feedback__dismiss
  tui__screen__Chat__draw -.-> tui__theme__system_is_light
  tui__theme__follow_system --> tui__theme__system_is_light
  tui__theme__system_is_light -.-> ext_desktop
  tui__work --> agent__Agent__models
  tui__work --> agent__Agent__sign_in
  tui__work --> agent__Agent__turn
  tui__work --> tui__feedback__send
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
| [`tui::Action`](../../../src/tui.rs) | What a key press asks the loop to do |
| [`tui::Chat`](../../../src/tui.rs) | The transcript, the draft and everything drawn around them |
| [`tui::Chat::start`](../../../src/tui.rs) | Set up the chat, and resume after /restart |
| [`tui::Chat::start_shell`](../../../src/tui.rs) | Run a !command beside whatever the model is doing |
| [`tui::work`](../../../src/tui.rs) | Do one action against the agent |
| [`tui::run`](../../../src/tui.rs) | The event loop: draw, read a key, and stay live while work runs |
| [`tui::editor::Editor`](../../../src/tui/editor.rs) | Text, cursor, undo, kill ring and history |
| [`tui::editor::Editor::load_history`](../../../src/tui/editor.rs) | Read earlier submissions |
| [`tui::editor::Editor::save_history`](../../../src/tui/editor.rs) | Append new submissions |
| [`tui::editor::keymap::Keys::configured`](../../../src/tui/editor/keymap.rs) | Pick a keymap from ENDO_KEYMAP or ~/.endo/keymap |
| [`tui::editor::keymap::Editor::map_key`](../../../src/tui/editor/keymap.rs) | Handle a key here, or pass it on |
| [`tui::feedback::Panel`](../../../src/tui/feedback.rs) | How far the question has gone |
| [`tui::feedback::Feedback::dismiss`](../../../src/tui/feedback.rs) | Hide the question |
| [`tui::feedback::Feedback::offer`](../../../src/tui/feedback.rs) | Remember the latest rateable answer, and perhaps ask |
| [`tui::feedback::Feedback::open`](../../../src/tui/feedback.rs) | Show the question |
| [`tui::feedback::Feedback::preview`](../../../src/tui/feedback.rs) | Show exactly what sharing would send |
| [`tui::feedback::Feedback::allow_sharing`](../../../src/tui/feedback.rs) | Record the choice to share |
| [`tui::feedback::Feedback::rate`](../../../src/tui/feedback.rs) | Build the body for a score |
| [`tui::feedback::send`](../../../src/tui/feedback.rs) | Send a rating, retrying while the call settles |
| [`tui::input::Chat::submit`](../../../src/tui/input.rs) | Sort a submission into a command, a shell command or a prompt |
| [`tui::input::Chat::input`](../../../src/tui/input.rs) | Turn one terminal event into an edit or an action |
| [`tui::input::clipboard`](../../../src/tui/input.rs) | Paste from the system clipboard |
| [`tui::restart::Saved`](../../../src/tui/restart.rs) | What survives a restart. No credentials |
| [`tui::restart::prepare`](../../../src/tui/restart.rs) | Write the conversation to a private file |
| [`tui::restart::exec`](../../../src/tui/restart.rs) | Become the executable now on disk |
| [`tui::restart::load`](../../../src/tui/restart.rs) | Check the file is ours, delete it and resume |
| [`tui::screen::Chat::draw`](../../../src/tui/screen.rs) | Lay out and paint one frame |
| [`tui::theme::follow_system`](../../../src/tui/theme.rs) | Watch the appearance from a background thread |
| [`tui::theme::system_is_light`](../../../src/tui/theme.rs) | Ask the desktop for its appearance |
<!-- arch:end items -->
