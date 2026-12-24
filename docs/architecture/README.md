# Endo architecture

Endo is one Rust binary with three faces: a spec editor, a chat and a Lean REPL. It contains no model and no Lean. `backend::current` says who answers: the Functorial gateway, or programs on this machine. `auth::Gateway` is the only type that carries a credential to Functorial. Claude Code and Codex keep their own.

Three ideas explain most of the code:

- **Work happens on a copy.** `agent::Agent::turn` adds a turn to the conversation only when the turn is complete. `spec::view::Work` runs each job on a snapshot, and records the result as a revision. Stopping either one leaves nothing half done.
- **The model is kept on rails.** `kernel::admissible` replays the transcript before every request an agent turn makes. `spec::rebind::Target::apply` accepts one declaration, never a whole file.
- **Text from outside is data.** `auth::clean` strips terminal escapes from everything a service, a model or a command returns before it reaches the screen.

## What Endo touches

An arrow means the module uses what it points at. [Outside the program](externals.md) lists every crossing.

<!-- arch:begin context -->
```mermaid
flowchart LR
  accounting["accounting"]:::local
  auth["auth"]:::remote
  backend["backend"]:::core
  build["build"]:::remote
  ext_added_agent(["Added agent"]):::external
  ext_aeneas(["Charon and Aeneas"]):::external
  ext_browser(["Browser"]):::external
  ext_build_shell(["Build shell"]):::external
  ext_cargo(["Cargo"]):::external
  ext_claude_code(["Claude Code"]):::external
  ext_codex(["Codex"]):::external
  ext_credentials(["Credentials file"]):::external
  ext_desktop(["Desktop"]):::external
  ext_dot_endo(["~/.endo"]):::external
  ext_executable(["Endo executable"]):::external
  ext_gateway(["Functorial gateway"]):::external
  ext_git(["git"]):::external
  ext_handoff(["Restart file"]):::external
  ext_kernel_namespaces(["User namespaces"]):::external
  ext_keychain(["macOS Keychain"]):::external
  ext_lean_tools(["Lean toolchain"]):::external
  ext_ledger(["Spend ledger"]):::external
  ext_mathlib(["Lean and Mathlib releases"]):::external
  ext_nix_portable(["nix-portable"]):::external
  ext_packages(["Binary cache"]):::external
  ext_project_shell(["Project shell"]):::external
  ext_projects(["Project database"]):::external
  ext_releases(["Release site"]):::external
  ext_user(["Person"]):::external
  ext_worktree(["Working directory"]):::external
  inference["inference"]:::remote
  lean["lean"]:::core
  main["main"]:::entry
  mention["mention"]:::local
  nix["nix"]:::core
  repl["repl"]:::ui
  session["session"]:::remote
  shell["shell"]:::local
  spec["spec"]:::core
  toolchain["toolchain"]:::local
  tools["tools"]:::local
  tui["tui"]:::ui
  update["update"]:::remote
  accounting --> ext_ledger
  auth --> ext_browser
  auth --> ext_credentials
  auth --> ext_gateway
  auth --> ext_keychain
  backend --> ext_dot_endo
  build --> ext_gateway
  build --> ext_git
  inference --> ext_added_agent
  inference --> ext_claude_code
  inference --> ext_codex
  inference --> ext_gateway
  lean --> ext_aeneas
  lean --> ext_dot_endo
  lean --> ext_executable
  lean --> ext_gateway
  lean --> ext_lean_tools
  lean --> ext_mathlib
  lean --> ext_worktree
  main --> ext_user
  mention --> ext_git
  mention --> ext_worktree
  nix --> ext_gateway
  nix --> ext_packages
  repl --> ext_user
  repl --> ext_worktree
  session --> ext_gateway
  shell --> ext_project_shell
  spec --> ext_build_shell
  spec --> ext_cargo
  spec --> ext_dot_endo
  spec --> ext_lean_tools
  spec --> ext_projects
  spec --> ext_user
  spec --> ext_worktree
  toolchain --> ext_dot_endo
  toolchain --> ext_kernel_namespaces
  toolchain --> ext_nix_portable
  toolchain --> ext_packages
  tools --> ext_worktree
  tui --> ext_desktop
  tui --> ext_dot_endo
  tui --> ext_executable
  tui --> ext_gateway
  tui --> ext_handoff
  tui --> ext_user
  update --> ext_executable
  update --> ext_releases
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef ui stroke:#2f6bff,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
  classDef external stroke:#7b7f8c,stroke-width:2px
```
<!-- arch:end context -->

## How the modules depend on each other

An arrow means the module names something in the other one. Helpers count, so `auth` and `tools` have many arrows because they own `auth::clean` and `tools::clip`.

<!-- arch:begin dependencies -->
```mermaid
flowchart LR
  accounting["accounting"]:::local
  agent["agent"]:::core
  auth["auth"]:::remote
  backend["backend"]:::core
  build["build"]:::remote
  changelog["changelog"]:::core
  inference["inference"]:::remote
  kernel["kernel"]:::core
  lean["lean"]:::core
  main["main"]:::entry
  memory["memory"]:::local
  mention["mention"]:::local
  nix["nix"]:::core
  repl["repl"]:::ui
  session["session"]:::remote
  shell["shell"]:::local
  spec["spec"]:::core
  toolchain["toolchain"]:::local
  tools["tools"]:::local
  tui["tui"]:::ui
  update["update"]:::remote
  accounting --> auth
  agent --> accounting
  agent --> auth
  agent --> backend
  agent --> inference
  agent --> kernel
  agent --> mention
  agent --> nix
  agent --> tools
  backend --> auth
  backend --> toolchain
  build --> auth
  build --> backend
  build --> lean
  inference --> accounting
  inference --> auth
  inference --> backend
  inference --> shell
  lean --> auth
  lean --> backend
  lean --> memory
  lean --> shell
  lean --> toolchain
  main --> accounting
  main --> agent
  main --> auth
  main --> backend
  main --> build
  main --> lean
  main --> repl
  main --> spec
  main --> toolchain
  main --> tui
  main --> update
  mention --> auth
  mention --> tools
  nix --> auth
  nix --> backend
  nix --> lean
  nix --> toolchain
  nix --> tools
  repl --> auth
  repl --> lean
  repl --> session
  repl --> tui
  session --> auth
  session --> backend
  session --> lean
  shell --> auth
  shell --> tools
  spec --> accounting
  spec --> auth
  spec --> backend
  spec --> changelog
  spec --> inference
  spec --> lean
  spec --> nix
  spec --> shell
  spec --> toolchain
  spec --> tools
  spec --> tui
  spec --> update
  toolchain --> auth
  toolchain --> memory
  toolchain --> shell
  tools --> auth
  tools --> lean
  tools --> nix
  tools --> shell
  tui --> accounting
  tui --> agent
  tui --> auth
  tui --> backend
  tui --> changelog
  tui --> inference
  tui --> lean
  tui --> mention
  tui --> repl
  tui --> shell
  tui --> toolchain
  tui --> update
  update --> auth
  classDef entry stroke:#6b4bd6,stroke-width:2px
  classDef ui stroke:#2f6bff,stroke-width:2px
  classDef core stroke:#1d6b45,stroke-width:2px
  classDef remote stroke:#c4742b,stroke-width:2px
  classDef local stroke:#8a5a00,stroke-width:2px
```
<!-- arch:end dependencies -->

## Modules by layer

<!-- arch:begin modules -->
### entry

Parses the command line and picks a mode.

| Module | Role |
| --- | --- |
| [`main`](../../src/main.rs) | Parse the command line and pick a mode |

### ui

Draws the terminal and turns keys into actions.

| Module | Role |
| --- | --- |
| [`repl`](../../src/repl.rs) | The Lean REPL: prompts, commands and printed answers |
| [`repl::line`](../../src/repl/line.rs) | The inline prompt: editing, highlighting and history |
| [`repl::paint`](../../src/repl/paint.rs) | Styled text as plain SGR escapes |
| [`spec::view`](../../src/spec/view.rs) | Edit a spec and browse the selected project’s workflow and conversation |
| [`spec::view::compose`](../../src/spec/view/compose.rs) | The Agent input of the spec editor: slash commands, their menu and cut and paste |
| [`spec::view::controls`](../../src/spec/view/controls.rs) | Keys, buttons, tabs and the pane layout |
| [`spec::view::diagram`](../../src/spec/view/diagram.rs) | Show live stages, recovery actions and formatted obligations over the editor |
| [`spec::view::history`](../../src/spec/view/history.rs) | The history window: browse revisions without checking them out |
| [`spec::view::history::preview`](../../src/spec/view/history/preview.rs) | A revision, or its difference from its parent |
| [`spec::view::interpret`](../../src/spec/view/interpret.rs) | The dialog that changes the binding of a term |
| [`spec::view::panels`](../../src/spec/view/panels.rs) | Show intent links, suggestions and the next open property in Checks |
| [`spec::view::projects`](../../src/spec/view/projects.rs) | Start a named draft or return to a project without mixing revision histories |
| [`spec::view::resize`](../../src/spec/view/resize.rs) | Keep pane proportions separate from transient drag and screen coordinates |
| [`spec::view::transcript`](../../src/spec/view/transcript.rs) | Browse project conversations and link current checks to source lines |
| [`tui`](../../src/tui.rs) | The standalone chat: its state and event loop |
| [`tui::editor`](../../src/tui/editor.rs) | The line editor under every prompt, with no terminal in it |
| [`tui::editor::keymap`](../../src/tui/editor/keymap.rs) | Emacs and Vim keys for every editor |
| [`tui::feedback`](../../src/tui/feedback.rs) | Ask for a rating, and send only what was agreed to |
| [`tui::highlight`](../../src/tui/highlight.rs) | Lean syntax colors |
| [`tui::input`](../../src/tui/input.rs) | Keys, commands and completion in the chat |
| [`tui::latex`](../../src/tui/latex.rs) | TeX math as Unicode |
| [`tui::pointer`](../../src/tui/pointer.rs) | Mouse input in the chat |
| [`tui::print`](../../src/tui/print.rs) | Print the answer of `endo run` as it streams |
| [`tui::screen`](../../src/tui/screen.rs) | Render Markdown in chat and specification reviews and distinguish local shell commands from agent prompts |
| [`tui::setup`](../../src/tui/setup.rs) | The first-run choice of providers, the Lean download and the offer after a memory stop |
| [`tui::symbols`](../../src/tui/symbols.rs) | The Lean `\name` abbreviation table |
| [`tui::theme`](../../src/tui/theme.rs) | Light and dark palettes that follow the system |

### core

Decides what happens: turns, specs, revisions, limits.

| Module | Role |
| --- | --- |
| [`agent`](../../src/agent.rs) | Run a turn: a request, its tool rounds and the final answer |
| [`backend`](../../src/backend.rs) | Which agent answers the model calls, and where Lean checks run |
| [`changelog`](../../src/changelog.rs) | What each release changed, compiled in from CHANGELOG.md |
| [`kernel`](../../src/kernel.rs) | Conversation protocol and context planning, with no I/O |
| [`lean`](../../src/lean.rs) | Check one Lean file, here or on the cluster, and read its diagnostics |
| [`nix`](../../src/nix.rs) | Check with Z3, Rocq or Dafny, on the gateway or on this machine |
| [`spec::binding`](../../src/spec/binding.rs) | Links a person confirmed between a phrase and a declaration |
| [`spec::commands`](../../src/spec/commands.rs) | Slash commands of the Agent input in the spec editor |
| [`spec::commit`](../../src/spec/commit.rs) | The order of every write to the history and the spec file, proved atomic |
| [`spec::decision`](../../src/spec/decision.rs) | Rank the phrases worth clarifying, offline |
| [`spec::export`](../../src/spec/export.rs) | Export an executable Lean snapshot after a fresh check of its linked theorems |
| [`spec::impact`](../../src/spec/impact.rs) | Find the intent phrases an edit to Lean may have left behind |
| [`spec`](../../src/spec/mod.rs) | The spec document, and the model and Lean calls that work on it |
| [`spec::progress`](../../src/spec/progress.rs) | Keep proposed readings of intent separate from the evidence Lean returned |
| [`spec::read`](../../src/spec/read.rs) | Decide whether bytes are a spec file worth parsing, proved never to crash |
| [`spec::rebind`](../../src/spec/rebind.rs) | Change what one phrase means, without replacing the file |
| [`spec::recovery`](../../src/spec/recovery.rs) | Recover truncated generations with bounded, independent model requests |
| [`spec::rust`](../../src/spec/rust.rs) | Tie a spec to the Rust file its intent names, and to that file's content |
| [`spec::suggest`](../../src/spec/suggest.rs) | Propose the next line of the intent while it is typed, offline |
| [`spec::terms`](../../src/spec/terms.rs) | A tiny classifier for terms the rules do not know |
| [`spec::workflow`](../../src/spec/workflow.rs) | Keep the actual path through a Lean refinement with its revision |
| [`spec::workspace`](../../src/spec/workspace.rs) | Give the agent the editor’s refinement, proof, binding and output actions |

### remote

Talks to a network service.

| Module | Role |
| --- | --- |
| [`auth`](../../src/auth.rs) | Browser sign-in and every authenticated request to the gateway |
| [`auth::loopback`](../../src/auth/loopback.rs) | PKCE values, and the local listener that receives the redirect |
| [`build`](../../src/build.rs) | Build a Lake project, on the cluster or on this machine |
| [`inference`](../../src/inference.rs) | Model catalog and the streamed messages API |
| [`session`](../../src/session.rs) | A Lean session that survives being lost |
| [`update`](../../src/update.rs) | Replace this executable with a published release |

### local

Touches this machine: files, processes, the ledger.

| Module | Role |
| --- | --- |
| [`accounting`](../../src/accounting.rs) | Estimate spend and keep the local ledger |
| [`auth::creds`](../../src/auth/creds.rs) | Keep one credential per gateway, in the Keychain or a private file |
| [`inference::local`](../../src/inference/local.rs) | Answer model calls with Claude Code, Codex or a command from agents.json |
| [`lean::aeneas`](../../src/lean/aeneas.rs) | Translate one Rust file to Lean with Aeneas, and check Lean that is about it |
| [`lean::local`](../../src/lean/local.rs) | Check Lean on this machine, with a toolchain and Mathlib that Nix helps fetch |
| [`lean::project`](../../src/lean/project.rs) | Build a Lake project on this machine, in the background |
| [`lean::repl`](../../src/lean/repl.rs) | A Lean process on this machine that keeps its environments between inputs |
| [`memory`](../../src/memory.rs) | Read how much memory is free, and how much a program holds |
| [`mention`](../../src/mention.rs) | Complete @paths and attach their contents |
| [`shell`](../../src/shell.rs) | Run a command in the project, and stop all of it on cancel |
| [`spec::artifacts`](../../src/spec/artifacts.rs) | Publish immutable, revision-specific files beside a portable spec |
| [`spec::native`](../../src/spec/native.rs) | Lower audited Lean definitions to runtime C and optionally link a host executable |
| [`spec::project`](../../src/spec/project.rs) | Every revision of a spec, in a private SQLite database |
| [`spec::proved`](../../src/spec/proved.rs) | Compile the Rust that a spec proves, and refuse to if it is not the same Rust |
| [`toolchain`](../../src/toolchain.rs) | Find or bootstrap Nix, and run pinned packages with it |
| [`tools`](../../src/tools.rs) | The tools the model may call, confined to the working directory |
| [`tui::restart`](../../src/tui/restart.rs) | Hand the conversation to a new executable |

### service

Runs as a separate program behind the gateway.

| Module | Role |
| --- | --- |
<!-- arch:end modules -->

## Configuration

Every environment variable the code reads, found by scanning for `std::env::var`.

<!-- arch:begin configuration -->
| Variable | Read by |
| --- | --- |
| `COLORFGBG` | [`tui::theme::theme`](../../src/tui/theme.rs) |
| `COLORTERM` | [`repl::paint::Colors::detect`](../../src/repl/paint.rs) |
| `ENDO_AENEAS` | [`lean::aeneas::home`](../../src/lean/aeneas.rs) |
| `ENDO_BUILD_POLL_S` | [`build::Builder::poll`](../../src/build.rs) |
| `ENDO_CREDENTIALS_FILE` | [`auth::creds::Store::from_env`](../../src/auth/creds.rs) |
| `ENDO_FEEDBACK` | [`spec::view::session`](../../src/spec/view.rs), [`tui::feedback::Feedback::from_env`](../../src/tui/feedback.rs) |
| `ENDO_HISTORY` | [`tui::Chat::start`](../../src/tui.rs) |
| `ENDO_INFERENCE` | [`backend::switch`](../../src/backend.rs), [`backend::validate`](../../src/backend.rs) |
| `ENDO_KEYMAP` | [`tui::editor::keymap::Keys::configured`](../../src/tui/editor/keymap.rs) |
| `ENDO_LEAN` | [`backend::validate`](../../src/backend.rs) |
| `ENDO_LEAN_BUSY_WAIT_S` | [`session::patience`](../../src/session.rs) |
| `ENDO_LEAN_HISTORY` | [`repl::history_path`](../../src/repl.rs) |
| `ENDO_LEAN_MEMORY` | [`lean::local::budget`](../../src/lean/local.rs) |
| `ENDO_LEDGER` | [`accounting::ledger`](../../src/accounting.rs) |
| `ENDO_MODEL` | [`inference::local::catalog`](../../src/inference/local.rs) |
| `ENDO_NIX` | [`toolchain::runtime`](../../src/toolchain.rs) |
| `ENDO_PROJECTS_DIR` | [`spec::project::Project::directory`](../../src/spec/project.rs) |
| `ENDO_STAGING` | [`auth::Gateway::open`](../../src/auth.rs) |
| `ENDO_THEME` | [`tui::theme::theme`](../../src/tui/theme.rs), [`tui::theme::follow_system`](../../src/tui/theme.rs) |
| `FUNCTORIAL_ID_URL` | [`auth::Gateway::open`](../../src/auth.rs) |
| `GIT_CONFIG_GLOBAL` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `GIT_SSL_CAINFO` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `HOME` | [`accounting::data_dir`](../../src/accounting.rs), [`auth::creds::config_dir`](../../src/auth/creds.rs), [`repl::history_path`](../../src/repl.rs), [`spec::view::feedback`](../../src/spec/view.rs), [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `HTTPS_PROXY` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `LANG` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `LEAN_ENV` | [`lean::env_key`](../../src/lean.rs) |
| `NIX_SSL_CERT_FILE` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `NO_COLOR` | [`repl::paint::Colors::detect`](../../src/repl/paint.rs) |
| `NP_GIT` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `NP_LOCATION` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `NP_RUNTIME` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `PATH` | [`backend::find`](../../src/backend.rs), [`toolchain::installed`](../../src/toolchain.rs), [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `SHELL` | [`shell::run`](../../src/shell.rs) |
| `SSL_CERT_FILE` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `TMPDIR` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `USER` | [`toolchain::Runtime::command`](../../src/toolchain.rs) |
| `XDG_CONFIG_HOME` | [`auth::creds::config_dir`](../../src/auth/creds.rs) |
| `XDG_DATA_HOME` | [`accounting::data_dir`](../../src/accounting.rs) |
<!-- arch:end configuration -->

## All pages

The pages are compiled into [one interactive file](../architecture.html). `AGENTS.md` in the repository root explains how to change them.

<!-- arch:begin contents -->
**Sequence diagrams**

- [Rating an answer](sequences/feedback.md)
- [Ctrl+R, from intent to checked Lean](sequences/generate.md)
- [Revisions: open, edit, undo and save](sequences/history.md)
- [Building a Lake project](sequences/lean-build.md)
- [Checking one Lean file](sequences/lean-check.md)
- [Checking Lean on this machine](sequences/lean-local.md)
- [Lean REPL input and session recovery](sequences/lean-repl.md)
- [One model call through Claude Code or Codex](sequences/local-inference.md)
- [Browser sign-in (OAuth with PKCE)](sequences/login.md)
- [Auxiliary check with Z3, Rocq or Dafny](sequences/nix-check.md)
- [Changing the binding of a term](sequences/rebind.md)
- [Authenticated request and token rotation](sequences/request.md)
- [Reloading Endo with /restart](sequences/restart.md)
- [Asking the agent to change the spec](sequences/spec-chat.md)
- [Running a local command from Spec chat](sequences/spec-shell.md)
- [One agent turn](sequences/turn.md)
- [Updating Endo](sequences/update.md)

**State machines**

- [Lean status of the open document](states/check-status.md)
- [The rating question](states/feedback-panel.md)
- [Lean session](states/lean-session.md)
- [Conversation protocol](states/protocol.md)
- [First run and upgrade](states/setup.md)
- [Vim modes](states/vim.md)
- [Following a Lean refinement](states/workflow.md)

**Modules and call graphs**

- [accounting](modules/accounting.md)
- [agent](modules/agent.md)
- [auth](modules/auth.md)
- [backend](modules/backend.md)
- [build](modules/build.md)
- [changelog](modules/changelog.md)
- [inference](modules/inference.md)
- [kernel](modules/kernel.md)
- [lean](modules/lean.md)
- [main](modules/main.md)
- [memory](modules/memory.md)
- [mention](modules/mention.md)
- [nix](modules/nix.md)
- [repl](modules/repl.md)
- [session](modules/session.md)
- [shell](modules/shell.md)
- [spec](modules/spec.md)
- [toolchain](modules/toolchain.md)
- [tools](modules/tools.md)
- [tui](modules/tui.md)
- [update](modules/update.md)

**Reference**

- [Outside the program](externals.md)
<!-- arch:end contents -->
