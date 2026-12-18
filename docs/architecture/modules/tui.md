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
| [`tui::print`](../../../src/tui/print.rs) | ui | Print the answer of `endo run` as it streams |
| [`tui::restart`](../../../src/tui/restart.rs) | local | Hand the conversation to a new executable |
| [`tui::screen`](../../../src/tui/screen.rs) | ui | Render Markdown in chat and specification reviews and distinguish local shell commands from agent prompts |
| [`tui::setup`](../../../src/tui/setup.rs) | ui | The first-run choice of providers, the Lean download and the offer after a memory stop |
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
  auth__Gateway__login["auth::Gateway::login"]:::remote
  auth__Gateway__open["auth::Gateway::open"]:::remote
  auth__Gateway__send["auth::Gateway::send"]:::remote
  auth__creds__Store__load["auth::creds::Store::load"]:::local
  auth__finish_refresh["auth::finish_refresh"]:::remote
  backend__agents["backend::agents"]:::core
  backend__chosen["backend::chosen"]:::core
  backend__current["backend::current"]:::core
  backend__find["backend::find"]:::core
  backend__listing["backend::listing"]:::core
  backend__save["backend::save"]:::core
  backend__switch["backend::switch"]:::core
  backend__upgrade_lean["backend::upgrade_lean"]:::core
  changelog__show["changelog::show"]:::core
  ext_desktop(["Desktop"]):::external
  ext_dot_endo(["~/.endo"]):::external
  ext_executable(["Endo executable"]):::external
  ext_gateway(["Functorial gateway"]):::external
  ext_handoff(["Restart file"]):::external
  ext_user(["Person"]):::external
  inference__label["inference::label"]:::remote
  lean__MemoryStop__take["lean::MemoryStop::take"]:::core
  lean__local__prepare["lean::local::prepare"]:::local
  lean__local__ready["lean::local::ready"]:::local
  main["main"]:::entry
  mention__list["mention::list"]:::local
  repl["repl"]:::ui
  shell__run["shell::run"]:::local
  spec["spec"]:::core
  toolchain__attach_screen["toolchain::attach_screen"]:::local
  toolchain__can_fetch["toolchain::can_fetch"]:::local
  toolchain__progress["toolchain::progress"]:::local
  tui__Chat__frame["Chat::frame"]:::ui
  tui__Chat__refresh_setup["Chat::refresh_setup"]:::ui
  tui__Chat__start["Chat::start"]:::ui
  tui__Chat__start_shell["Chat::start_shell"]:::ui
  tui__editor__Editor__load_history["editor::Editor::load_history"]:::ui
  tui__editor__Editor__save_history["editor::Editor::save_history"]:::ui
  tui__editor__keymap__Editor__map_key["editor::keymap::Editor::map_key"]:::ui
  tui__editor__keymap__Editor__readline["editor::keymap::Editor::readline"]:::ui
  tui__editor__keymap__Keys__configured["editor::keymap::Keys::configured"]:::ui
  tui__feedback__Feedback__allow_sharing["feedback::Feedback::allow_sharing"]:::ui
  tui__feedback__Feedback__dismiss["feedback::Feedback::dismiss"]:::ui
  tui__feedback__Feedback__offer["feedback::Feedback::offer"]:::ui
  tui__feedback__Feedback__open["feedback::Feedback::open"]:::ui
  tui__feedback__Feedback__preview["feedback::Feedback::preview"]:::ui
  tui__feedback__Feedback__rate["feedback::Feedback::rate"]:::ui
  tui__feedback__send["feedback::send"]:::ui
  tui__history_file["history_file"]:::ui
  tui__input__Chat__input["input::Chat::input"]:::ui
  tui__input__Chat__submit["input::Chat::submit"]:::ui
  tui__input__agent_rows["input::agent_rows"]:::ui
  tui__input__clipboard["input::clipboard"]:::ui
  tui__restart__exec["restart::exec"]:::local
  tui__restart__load["restart::load"]:::local
  tui__restart__prepare["restart::prepare"]:::local
  tui__run["run"]:::ui
  tui__screen__Chat__draw["screen::Chat::draw"]:::ui
  tui__screen__menu["screen::menu"]:::ui
  tui__screen__top_bar["screen::top_bar"]:::ui
  tui__setup__Modal__advance["setup::Modal::advance"]:::ui
  tui__setup__Modal__apply["setup::Modal::apply"]:::ui
  tui__setup__Modal__draw["setup::Modal::draw"]:::ui
  tui__setup__Modal__first_run["setup::Modal::first_run"]:::ui
  tui__setup__Modal__input["setup::Modal::input"]:::ui
  tui__setup__Modal__sign_in["setup::Modal::sign_in"]:::ui
  tui__setup__Modal__tick["setup::Modal::tick"]:::ui
  tui__setup__run["setup::run"]:::ui
  tui__setup__switched["setup::switched"]:::ui
  tui__theme__follow_system["theme::follow_system"]:::ui
  tui__theme__system_is_light["theme::system_is_light"]:::ui
  tui__work["work"]:::ui
  update__request["update::request"]:::remote
  update__run["update::run"]:::remote
  main --> tui__run
  main --> tui__setup__run
  main --> tui__setup__switched
  main --> tui__theme__system_is_light
  repl --> tui__editor__Editor__load_history
  repl --> tui__editor__Editor__save_history
  repl --> tui__editor__keymap__Editor__map_key
  repl --> tui__editor__keymap__Editor__readline
  repl --> tui__editor__keymap__Keys__configured
  repl --> tui__theme__system_is_light
  spec --> tui__editor__keymap__Editor__map_key
  spec --> tui__editor__keymap__Editor__readline
  spec --> tui__editor__keymap__Keys__configured
  spec --> tui__input__agent_rows
  spec --> tui__screen__menu
  spec --> tui__screen__top_bar
  spec --> tui__setup__Modal__draw
  spec --> tui__setup__Modal__first_run
  spec --> tui__setup__Modal__input
  spec --> tui__setup__Modal__tick
  spec --> tui__theme__follow_system
  spec --> tui__theme__system_is_light
  tui__Chat__frame --> toolchain__progress
  tui__Chat__frame --> tui__screen__Chat__draw
  tui__Chat__frame --> tui__setup__Modal__draw
  tui__Chat__frame -.-> tui__theme__system_is_light
  tui__Chat__refresh_setup -.-> inference__label
  tui__Chat__refresh_setup --> tui__setup__Modal__tick
  tui__Chat__start --> tui__editor__Editor__load_history
  tui__Chat__start -.-> tui__editor__keymap__Keys__configured
  tui__Chat__start --> tui__history_file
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
  tui__input__Chat__input -.-> inference__label
  tui__input__Chat__input --> mention__list
  tui__input__Chat__input --> tui__editor__keymap__Editor__map_key
  tui__input__Chat__input --> tui__editor__keymap__Editor__readline
  tui__input__Chat__input --> tui__feedback__Feedback__allow_sharing
  tui__input__Chat__input --> tui__feedback__Feedback__dismiss
  tui__input__Chat__input --> tui__feedback__Feedback__open
  tui__input__Chat__input --> tui__feedback__Feedback__preview
  tui__input__Chat__input --> tui__feedback__Feedback__rate
  tui__input__Chat__input --> tui__input__Chat__submit
  tui__input__Chat__input -.-> tui__input__agent_rows
  tui__input__Chat__input --> tui__input__clipboard
  tui__input__Chat__input --> tui__setup__Modal__input
  tui__input__Chat__submit --> backend__listing
  tui__input__Chat__submit --> backend__switch
  tui__input__Chat__submit --> changelog__show
  tui__input__Chat__submit -.-> inference__label
  tui__input__Chat__submit --> tui__editor__Editor__save_history
  tui__input__Chat__submit -.-> tui__feedback__Feedback__dismiss
  tui__input__Chat__submit --> update__request
  tui__input__agent_rows --> backend__agents
  tui__input__clipboard -.-> ext_desktop
  tui__restart__exec -.-> ext_executable
  tui__restart__load -.-> ext_handoff
  tui__restart__prepare -.-> ext_handoff
  tui__run --> auth__finish_refresh
  tui__run -.-> ext_executable
  tui__run -.-> ext_user
  tui__run --> toolchain__attach_screen
  tui__run --> tui__Chat__frame
  tui__run --> tui__Chat__refresh_setup
  tui__run --> tui__Chat__start
  tui__run --> tui__Chat__start_shell
  tui__run -.-> tui__feedback__Feedback__dismiss
  tui__run --> tui__feedback__Feedback__offer
  tui__run --> tui__input__Chat__input
  tui__run --> tui__restart__exec
  tui__run --> tui__restart__prepare
  tui__run --> tui__setup__Modal__first_run
  tui__run --> tui__theme__follow_system
  tui__run --> tui__work
  tui__screen__Chat__draw --> tui__feedback__Feedback__dismiss
  tui__screen__Chat__draw -.-> tui__input__agent_rows
  tui__screen__Chat__draw -.-> tui__screen__menu
  tui__screen__Chat__draw --> tui__screen__top_bar
  tui__screen__Chat__draw -.-> tui__theme__system_is_light
  tui__screen__menu -.-> tui__theme__system_is_light
  tui__screen__top_bar -.-> tui__theme__system_is_light
  tui__setup__Modal__advance -.-> lean__local__prepare
  tui__setup__Modal__advance --> tui__setup__switched
  tui__setup__Modal__apply --> backend__save
  tui__setup__Modal__apply -.-> lean__local__prepare
  tui__setup__Modal__apply --> tui__setup__Modal__sign_in
  tui__setup__Modal__apply --> tui__setup__switched
  tui__setup__Modal__draw --> toolchain__progress
  tui__setup__Modal__draw -.-> tui__theme__system_is_light
  tui__setup__Modal__first_run --> auth__Gateway__open
  tui__setup__Modal__first_run -.-> auth__creds__Store__load
  tui__setup__Modal__first_run --> backend__chosen
  tui__setup__Modal__first_run -.-> backend__find
  tui__setup__Modal__first_run -.-> lean__local__ready
  tui__setup__Modal__first_run -.-> toolchain__can_fetch
  tui__setup__Modal__input --> tui__setup__Modal__apply
  tui__setup__Modal__sign_in --> auth__Gateway__login
  tui__setup__Modal__sign_in --> auth__Gateway__open
  tui__setup__Modal__tick --> auth__Gateway__open
  tui__setup__Modal__tick -.-> auth__creds__Store__load
  tui__setup__Modal__tick -.-> backend__find
  tui__setup__Modal__tick --> lean__MemoryStop__take
  tui__setup__Modal__tick -.-> lean__local__ready
  tui__setup__Modal__tick -.-> toolchain__can_fetch
  tui__setup__Modal__tick -.-> tui__setup__Modal__advance
  tui__setup__run -.-> auth__Gateway__open
  tui__setup__run -.-> auth__creds__Store__load
  tui__setup__run -.-> backend__chosen
  tui__setup__run -.-> backend__current
  tui__setup__run -.-> backend__find
  tui__setup__run -.-> ext_user
  tui__setup__run -.-> lean__local__ready
  tui__setup__run --> toolchain__attach_screen
  tui__setup__run -.-> toolchain__can_fetch
  tui__setup__run --> tui__setup__Modal__input
  tui__setup__run --> tui__setup__Modal__tick
  tui__setup__run --> tui__theme__follow_system
  tui__setup__run -.-> tui__theme__system_is_light
  tui__setup__switched --> backend__current
  tui__setup__switched --> backend__upgrade_lean
  tui__theme__follow_system --> tui__theme__system_is_light
  tui__theme__system_is_light -.-> ext_desktop
  tui__work --> agent__Agent__models
  tui__work --> agent__Agent__sign_in
  tui__work --> agent__Agent__turn
  tui__work --> tui__feedback__send
  tui__work --> update__run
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
| [`tui::history_file`](../../../src/tui.rs) | Keep the prompts of each directory apart, so that no project recalls another's |
| [`tui::Chat::start`](../../../src/tui.rs) | Set up the chat, and resume after /restart |
| [`tui::Chat::frame`](../../../src/tui.rs) | Draw the chat, a running download and the setup dialog over it |
| [`tui::Chat::refresh_setup`](../../../src/tui.rs) | Advance the setup dialog, and report the step of a background download |
| [`tui::Chat::start_shell`](../../../src/tui.rs) | Run a !command beside whatever the model is doing |
| [`tui::work`](../../../src/tui.rs) | Do one action against the agent |
| [`tui::run`](../../../src/tui.rs) | The event loop: draw, read a key, and stay live while work runs |
| [`tui::editor::Editor`](../../../src/tui/editor.rs) | Text, cursor, undo, kill ring and history |
| [`tui::editor::Editor::load_history`](../../../src/tui/editor.rs) | Read earlier submissions |
| [`tui::editor::Editor::save_history`](../../../src/tui/editor.rs) | Append new submissions |
| [`tui::editor::keymap::Keys::configured`](../../../src/tui/editor/keymap.rs) | Pick a keymap from ENDO_KEYMAP or ~/.endo/keymap |
| [`tui::editor::keymap::Editor::readline`](../../../src/tui/editor/keymap.rs) | The Ctrl keys of a shell prompt, shared by the chat, the REPL and the Agent input |
| [`tui::editor::keymap::Editor::map_key`](../../../src/tui/editor/keymap.rs) | Handle a key here, or pass it on |
| [`tui::feedback::Panel`](../../../src/tui/feedback.rs) | How far the question has gone |
| [`tui::feedback::Feedback::dismiss`](../../../src/tui/feedback.rs) | Hide the question |
| [`tui::feedback::Feedback::offer`](../../../src/tui/feedback.rs) | Remember the latest rateable answer, and perhaps ask |
| [`tui::feedback::Feedback::open`](../../../src/tui/feedback.rs) | Show the question |
| [`tui::feedback::Feedback::preview`](../../../src/tui/feedback.rs) | Show exactly what sharing would send |
| [`tui::feedback::Feedback::allow_sharing`](../../../src/tui/feedback.rs) | Record the choice to share |
| [`tui::feedback::Feedback::rate`](../../../src/tui/feedback.rs) | Build the body for a score |
| [`tui::feedback::send`](../../../src/tui/feedback.rs) | Send a rating, retrying while the call settles |
| [`tui::input::agent_rows`](../../../src/tui/input.rs) | The agents whose name starts with what was typed, for the menu in both editors |
| [`tui::input::Chat::submit`](../../../src/tui/input.rs) | Sort a submission into a command, a shell command or a prompt |
| [`tui::input::Chat::input`](../../../src/tui/input.rs) | Turn one terminal event into an edit or an action |
| [`tui::input::clipboard`](../../../src/tui/input.rs) | Paste from the system clipboard |
| [`tui::print::Printer`](../../../src/tui/print.rs) | Format Markdown for a terminal, and leave it as written for a pipe or NO_COLOR |
| [`tui::restart::Saved`](../../../src/tui/restart.rs) | What survives a restart. No credentials |
| [`tui::restart::prepare`](../../../src/tui/restart.rs) | Write the conversation to a private file |
| [`tui::restart::exec`](../../../src/tui/restart.rs) | Become the executable now on disk |
| [`tui::restart::load`](../../../src/tui/restart.rs) | Check the file is ours, delete it and resume |
| [`tui::screen::top_bar`](../../../src/tui/screen.rs) | Draw the top bar, with the maker's name at its right end when there is room |
| [`tui::screen::menu`](../../../src/tui/screen.rs) | Draw a completion menu that ends at the bottom of an area |
| [`tui::screen::Chat::draw`](../../../src/tui/screen.rs) | Lay out and paint one frame |
| [`tui::setup::Page`](../../../src/tui/setup.rs) | The pages of the dialog |
| [`tui::setup::Do`](../../../src/tui/setup.rs) | What a key asks the dialog to do |
| [`tui::setup::Modal`](../../../src/tui/setup.rs) | The dialog, its choice and the task it waits for |
| [`tui::setup::Modal::first_run`](../../../src/tui/setup.rs) | Open on the first start without an account or a choice |
| [`tui::setup::Modal::tick`](../../../src/tui/setup.rs) | Advance the dialog before each frame, and return a notice when it is finished |
| [`tui::setup::Modal::advance`](../../../src/tui/setup.rs) | Move to the next page when a sign-in or a download ends |
| [`tui::setup::Modal::sign_in`](../../../src/tui/setup.rs) | Start the same browser sign-in as `endo auth login` |
| [`tui::setup::Modal::apply`](../../../src/tui/setup.rs) | Save the choice and start what it needs |
| [`tui::setup::Modal::input`](../../../src/tui/setup.rs) | Handle an event while the dialog is open, and return a notice if that closes it |
| [`tui::setup::Modal::draw`](../../../src/tui/setup.rs) | Draw the dialog over whatever is on screen |
| [`tui::setup::switched`](../../../src/tui/setup.rs) | Move Lean to Functorial and say what happened |
| [`tui::setup::run`](../../../src/tui/setup.rs) | Show the dialog by itself for `endo setup` |
| [`tui::theme::follow_system`](../../../src/tui/theme.rs) | Watch the appearance from a background thread |
| [`tui::theme::system_is_light`](../../../src/tui/theme.rs) | Ask the desktop for its appearance |
<!-- arch:end items -->
