# Reloading Endo with /restart

The conversation crosses to the new executable in a private file that is deleted before it is read back. It holds no credentials.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant ext_user as Person
  participant tui as tui
  participant auth as auth
  participant tui__restart as tui::restart
  participant ext_handoff as Restart file
  participant ext_executable as Endo executable
  %% tui::input::Chat::submit
  ext_user->>tui: /restart
  %% tui::run
  tui->>auth: finish_refresh()
  %% tui::run
  tui->>tui__restart: prepare(agent, chat)
  %% tui::restart::prepare
  tui__restart->>ext_handoff: write the conversation
  %% tui::restart::exec
  tui__restart->>ext_executable: exec with --resume NAME
  %% tui::restart::load
  tui__restart->>ext_handoff: check the owner and mode, delete it and resume
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | Person → `tui`: /restart | [`tui::input::Chat::submit`](../../../src/tui/input.rs) |
| 2 | `tui` → `auth`: finish_refresh() | [`tui::run`](../../../src/tui.rs) |
| 3 | `tui` → `tui::restart`: prepare(agent, chat) | [`tui::run`](../../../src/tui.rs) |
| 4 | `tui::restart` → Restart file: write the conversation | [`tui::restart::prepare`](../../../src/tui/restart.rs) |
| 5 | `tui::restart` → Endo executable: exec with --resume NAME | [`tui::restart::exec`](../../../src/tui/restart.rs) |
| 6 | `tui::restart` → Restart file: check the owner and mode, delete it and resume | [`tui::restart::load`](../../../src/tui/restart.rs) |
<!-- arch:end steps -->
