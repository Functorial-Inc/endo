# Outside the program

Each section is something Endo does not control, with every function that reaches it.

<!-- arch:begin externals -->
## Added agent

A command that the user named in ~/.endo/agents.json.

| Where | What crosses the boundary |
| --- | --- |
| [`inference::local::added`](../../src/inference/local.rs) | The configured command line |
| [`inference::local::complete`](../../src/inference/local.rs) | Starts the command with the conversation on stdin and reads plain text |

## Charon and Aeneas

github.com/AeneasVerif, built by Nix at a pinned commit.

| Where | What crosses the boundary |
| --- | --- |
| [`lean::aeneas::prepare`](../../src/lean/aeneas.rs) | Nix builds the programs, and Lake builds the Lean library |
| [`lean::aeneas::translate`](../../src/lean/aeneas.rs) | Charon compiles a private copy, and Aeneas writes Lean |

## Browser

Opened for sign-in, sign-up and checkout.

| Where | What crosses the boundary |
| --- | --- |
| [`auth::Gateway::login`](../../src/auth.rs) | `open` or `xdg-open` with the authorize URL |
| [`auth::loopback::handle`](../../src/auth/loopback.rs) | GET /callback on 127.0.0.1 |

## Build shell

Interactive shell in the selected native build directory.

| Where | What crosses the boundary |
| --- | --- |
| [`spec::view::diagram::Diagram::run_binary`](../../src/spec/view/diagram.rs) | Runs ./app with inherited terminal input and output, then opens the user's shell |

## Cargo

The Rust toolchain on the PATH, which builds the package that a proof is about.

| Where | What crosses the boundary |
| --- | --- |
| [`spec::proved::compile`](../../src/spec/proved.rs) | Runs `cargo build --release --locked` and reads which sources went into the program |

## Claude Code

The claude command, with the sign-in it already has.

| Where | What crosses the boundary |
| --- | --- |
| [`inference::local::command`](../../src/inference/local.rs) | The command line of `claude -p` |
| [`inference::local::complete`](../../src/inference/local.rs) | Starts `claude -p` with the conversation on stdin and reads JSON lines |

## Codex

The codex command, with the sign-in it already has.

| Where | What crosses the boundary |
| --- | --- |
| [`inference::local::codex_tools`](../../src/inference/local.rs) | `codex features list` |
| [`inference::local::command`](../../src/inference/local.rs) | The command line of `codex exec` |
| [`inference::local::complete`](../../src/inference/local.rs) | Starts `codex exec` with the conversation on stdin and reads JSON lines |

## Credentials file

~/.config/endo/credentials.json, mode 0600, with a lock file beside it.

| Where | What crosses the boundary |
| --- | --- |
| [`auth::creds::Store::lock`](../../src/auth/creds.rs) | Locks credentials.json.lock |
| [`auth::creds::Store::read_db`](../../src/auth/creds.rs) | Reads every entry |
| [`auth::creds::Store::write_db`](../../src/auth/creds.rs) | Replaces the file through a temporary one |
| [`auth::creds::check_dir`](../../src/auth/creds.rs) | Creates or tightens the directory |

## Desktop

Appearance and clipboard, read through system commands.

| Where | What crosses the boundary |
| --- | --- |
| [`tui::input::clipboard`](../../src/tui/input.rs) | pbpaste, wl-paste or xclip |
| [`tui::theme::system_is_light`](../../src/tui/theme.rs) | defaults read, or gsettings get |

## ~/.endo

Input history, the keymap and local reviews.

| Where | What crosses the boundary |
| --- | --- |
| [`backend::programs`](../../src/backend.rs) | Reads agents.json |
| [`backend::save`](../../src/backend.rs) | Replaces backend.json |
| [`backend::saved`](../../src/backend.rs) | Reads backend.json |
| [`lean::aeneas::Source::read`](../../src/lean/aeneas.rs) | Reads a translation in aeneas/ |
| [`lean::aeneas::prepare`](../../src/lean/aeneas.rs) | Creates aeneas/ with a Lake project that requires the library |
| [`lean::local::install`](../../src/lean/local.rs) | Keeps Lean toolchains in elan/ |
| [`lean::local::lock`](../../src/lean/local.rs) | Creates elan.lock and mathlib.lock |
| [`lean::local::prepare`](../../src/lean/local.rs) | Creates lean/ with a Lake project that requires Mathlib |
| [`lean::project::Build::lock`](../../src/lean/project.rs) | Creates and locks builds/ID/lock |
| [`lean::project::Build::running`](../../src/lean/project.rs) | Tries the lock |
| [`lean::project::Build::saved`](../../src/lean/project.rs) | Reads builds/ID/build.json |
| [`lean::project::Build::tail`](../../src/lean/project.rs) | Reads builds/ID/log |
| [`lean::project::create`](../../src/lean/project.rs) | Creates builds/ID with its state, log and lock |
| [`lean::project::list`](../../src/lean/project.rs) | Reads builds/ |
| [`lean::project::modules`](../../src/lean/project.rs) | Lists the compiled modules |
| [`lean::project::steps`](../../src/lean/project.rs) | Reads the checkout for its toolchain and lakefile |
| [`lean::project::uses_mathlib`](../../src/lean/project.rs) | Reads the checkout's lake-manifest.json |
| [`spec::view::feedback`](../../src/spec/view.rs) | Writes reviews/endo-review-*.json |
| [`toolchain::Binary::get`](../../src/toolchain.rs) | Reads and populates the local tool cache |
| [`toolchain::keep`](../../src/toolchain.rs) | Links the roots in tools/roots |
| [`toolchain::runtime`](../../src/toolchain.rs) | Creates local tools and store directories |
| [`tui::editor::Editor::load_history`](../../src/tui/editor.rs) | Reads histories/ or lean_history |
| [`tui::editor::Editor::save_history`](../../src/tui/editor.rs) | Appends to histories/ or lean_history |
| [`tui::editor::keymap::Keys::configured`](../../src/tui/editor/keymap.rs) | Reads keymap |

## Endo executable

The installed binary on disk.

| Where | What crosses the boundary |
| --- | --- |
| [`lean::project::create`](../../src/lean/project.rs) | Starts Endo again, detached, with the lock as its standard input |
| [`tui::restart::exec`](../../src/tui/restart.rs) | exec with --resume NAME |
| [`tui::run`](../../src/tui.rs) | /spec and /lean repl run Endo again in this terminal |
| [`update::install`](../../src/update.rs) | Unpacks beside it, tests it and renames it over the old one |

## Functorial gateway

One origin for OAuth, inference, Lean and feedback: id.functorial.inc or its staging twin.

| Where | What crosses the boundary |
| --- | --- |
| [`auth::Gateway::exchange`](../../src/auth.rs) | POST /oauth/token |
| [`auth::Gateway::login`](../../src/auth.rs) | The browser visits /oauth/authorize |
| [`auth::Gateway::logout`](../../src/auth.rs) | POST /oauth/revoke |
| [`auth::Gateway::userinfo`](../../src/auth.rs) | GET /oauth/userinfo |
| [`auth::loopback::authorize_url`](../../src/auth/loopback.rs) | Builds the /oauth/authorize URL |
| [`build::Builder::status`](../../src/build.rs) | GET /lean/v1/builds/{id} |
| [`build::cancel`](../../src/build.rs) | DELETE /lean/v1/builds/{id} |
| [`build::list`](../../src/build.rs) | GET /lean/v1/builds |
| [`build::log`](../../src/build.rs) | GET /lean/v1/builds/{id}/log |
| [`build::start`](../../src/build.rs) | POST /lean/v1/builds |
| [`inference::Model::complete`](../../src/inference.rs) | POST /infer/v1/messages, answered as server-sent events |
| [`inference::models`](../../src/inference.rs) | GET /infer/v1/models |
| [`lean::evaluate`](../../src/lean.rs) | POST /lean/v1/eval |
| [`nix::check`](../../src/nix.rs) | POST /lean/v1/nix/check |
| [`session::Session::command`](../../src/session.rs) | POST /lean/v1/sessions/{id}/commands |
| [`session::Session::create`](../../src/session.rs) | POST /lean/v1/sessions |
| [`session::Session::delete`](../../src/session.rs) | DELETE /lean/v1/sessions/{id} |
| [`session::call`](../../src/session.rs) | Any session request, repeated on 503 |
| [`tui::feedback::send`](../../src/tui/feedback.rs) | POST /infer/v1/feedback |

## git

The git command on this machine.

| Where | What crosses the boundary |
| --- | --- |
| [`build::resolve`](../../src/build.rs) | git ls-remote |
| [`mention::list`](../../src/mention.rs) | git ls-files |

## Restart file

A one-use private file in the temporary folder.

| Where | What crosses the boundary |
| --- | --- |
| [`tui::restart::load`](../../src/tui/restart.rs) | Reads and deletes the conversation |
| [`tui::restart::prepare`](../../src/tui/restart.rs) | Writes the conversation |

## User namespaces

Linux lets a process mount a private /nix, unless an administrator forbids it.

| Where | What crosses the boundary |
| --- | --- |
| [`toolchain::namespaces`](../../src/toolchain.rs) | Tries the two calls in a child that then exits |

## macOS Keychain

Reached through /usr/bin/security.

| Where | What crosses the boundary |
| --- | --- |
| [`auth::creds::keychain_delete`](../../src/auth/creds.rs) | security delete-generic-password |
| [`auth::creds::keychain_read`](../../src/auth/creds.rs) | security find-generic-password |
| [`auth::creds::keychain_write`](../../src/auth/creds.rs) | security -i, so a token is never an argument |

## Lean toolchain

Local Lean compiler and leanc, from the PATH or from elan.

| Where | What crosses the boundary |
| --- | --- |
| [`lean::aeneas::json`](../../src/lean/aeneas.rs) | Writes the file to a temporary folder and starts Lean there |
| [`lean::aeneas::translate`](../../src/lean/aeneas.rs) | Compiles the translation to a module that proofs import |
| [`lean::local::check`](../../src/lean/local.rs) | Writes the file to a temporary folder and starts Lean there |
| [`lean::local::finish`](../../src/lean/local.rs) | Starts Lean and reads its output |
| [`lean::project::step`](../../src/lean/project.rs) | Starts Git and Lake in the checkout |
| [`lean::repl::Worker::start`](../../src/lean/repl.rs) | Starts Lean with the REPL program and keeps it running |
| [`spec::native::build`](../../src/spec/native.rs) | Checks linked theorems before compiling the executable without running it |
| [`spec::native::invoke`](../../src/spec/native.rs) | Invokes Lean or leanc in a fresh directory and reads diagnostics |

## Spend ledger

~/.local/share/endo/ledger/spend.jsonl, one JSON line per model call.

| Where | What crosses the boundary |
| --- | --- |
| [`accounting::append`](../../src/accounting.rs) | Appends one line |
| [`accounting::report`](../../src/accounting.rs) | Reads every line |

## Lean and Mathlib releases

releases.lean-lang.org, GitHub and Mathlib's build cache.

| Where | What crosses the boundary |
| --- | --- |
| [`lean::local::install`](../../src/lean/local.rs) | elan downloads the official release |
| [`lean::local::prepare`](../../src/lean/local.rs) | elan, Lake and Mathlib's cache tool download the pinned versions |

## nix-portable

Static Nix with proot, from its GitHub release.

| Where | What crosses the boundary |
| --- | --- |
| [`toolchain::portable`](../../src/toolchain.rs) | Downloads the pinned release, checked against its digest |

## Binary cache

cache.nixos.org.

| Where | What crosses the boundary |
| --- | --- |
| [`nix::local`](../../src/nix.rs) | The z3, coq or dafny package, fetched on first use |
| [`toolchain::Runtime::command`](../../src/toolchain.rs) | Starts Nix, which fetches signed binaries |
| [`toolchain::build`](../../src/toolchain.rs) | `nix build` compiles it on this machine |
| [`toolchain::download`](../../src/toolchain.rs) | Downloads the pinned Nix archive without gateway credentials |
| [`toolchain::keep`](../../src/toolchain.rs) | `nix build` fetches each package and registers a root |
| [`toolchain::package`](../../src/toolchain.rs) | Nix fetches signed closures for pinned nixpkgs |

## Project shell

$SHELL -c in its own process group, with the user's permissions.

| Where | What crosses the boundary |
| --- | --- |
| [`shell::run`](../../src/shell.rs) | Runs the command and reads stdout and stderr |

## Project database

One SQLite file per spec path in ~/.endo/projects.

| Where | What crosses the boundary |
| --- | --- |
| [`spec::project::Project::adopt`](../../src/spec/project.rs) | Renames the matching history to the key of the new path |
| [`spec::project::Project::chat_prompts`](../../src/spec/project.rs) | Reads the last log entry of each question revision |
| [`spec::project::Project::chat_reply`](../../src/spec/project.rs) | Reads the chat result and optional review from a child revision |
| [`spec::project::Project::checkout`](../../src/spec/project.rs) | Reads a revision |
| [`spec::project::Project::discard_blank`](../../src/spec/project.rs) | Deletes a history that holds only the blank revision |
| [`spec::project::Project::draft_in`](../../src/spec/project.rs) | Creates the empty history that reserves the name |
| [`spec::project::Project::graph`](../../src/spec/project.rs) | Reads every revision label |
| [`spec::project::Project::histories`](../../src/spec/project.rs) | Opens existing histories read-only |
| [`spec::project::Project::init`](../../src/spec/project.rs) | Creates the schema and compares the last exported document |
| [`spec::project::Project::open_in`](../../src/spec/project.rs) | Opens the database, mode 0600 |
| [`spec::project::Project::preview`](../../src/spec/project.rs) | Reads a revision and its optional layout |
| [`spec::project::Project::private`](../../src/spec/project.rs) | Creates the folder, mode 0700 |
| [`spec::project::Project::recent`](../../src/spec/project.rs) | Reads path metadata from private SQLite histories in modification order |
| [`spec::project::Project::remember_view`](../../src/spec/project.rs) | Updates only the current revision's local view preferences |
| [`spec::project::Project::steps`](../../src/spec/project.rs) | Every write to the history |

## Release site

endo.sh or staging.endo.sh, without sign-in.

| Where | What crosses the boundary |
| --- | --- |
| [`update::fetch`](../../src/update.rs) | GET /releases/… |
| [`update::install`](../../src/update.rs) | latest, SHA256SUMS and the archive for this platform |

## Person

Types in the terminal, or pipes text into Endo.

| Where | What crosses the boundary |
| --- | --- |
| [`main::run_once`](../../src/main.rs) | Arguments and stdin in, the answer on stdout and progress on stderr |
| [`repl::line::Reader::read`](../../src/repl/line.rs) | Keys and pastes |
| [`repl::run`](../../src/repl.rs) | Inputs from a terminal or stdin, answers on stdout |
| [`spec::run`](../../src/spec/mod.rs) | With --batch, a document on stdin and a report on stdout |
| [`spec::view::session`](../../src/spec/view.rs) | Keys, pastes and mouse events |
| [`tui::run`](../../src/tui.rs) | Keys, pastes and mouse events |
| [`tui::setup::run`](../../src/tui/setup.rs) | Keys and mouse events |

## Working directory

The project Endo was started in.

| Where | What crosses the boundary |
| --- | --- |
| [`lean::aeneas::translate`](../../src/lean/aeneas.rs) | Reads the Rust file |
| [`mention::expand`](../../src/mention.rs) | Reads the mentioned files and directories |
| [`mention::walk`](../../src/mention.rs) | Walks directories, with limits |
| [`repl::Repl::command`](../../src/repl.rs) | :load reads a file |
| [`spec::Document::read`](../../src/spec/mod.rs) | Reads the selected project's spec JSON |
| [`spec::Document::save`](../../src/spec/mod.rs) | Writes the spec JSON |
| [`spec::artifacts::Document::publish`](../../src/spec/artifacts.rs) | Renames a complete temporary directory beside the spec |
| [`spec::artifacts::directory`](../../src/spec/artifacts.rs) | Creates a directory and refuses symbolic links |
| [`spec::export::run`](../../src/spec/export.rs) | Reads one saved spec and writes its Lean bytes without overwriting an existing file |
| [`spec::native::Receipt::verified_directory`](../../src/spec/native.rs) | Reads the manifest and hashes the linked app in its build directory |
| [`spec::native::build`](../../src/spec/native.rs) | Writes only in a private build directory beside the spec and temporary compiler scratch space |
| [`spec::native::keep`](../../src/spec/native.rs) | Creates a directory under builds/ beside the spec |
| [`spec::native::run`](../../src/spec/native.rs) | Checks that the saved spec still matches the build input |
| [`spec::project::Project::archived`](../../src/spec/project.rs) | Checks whether a saved spec is still at its path |
| [`spec::project::Project::draft_in`](../../src/spec/project.rs) | Checks which names are taken |
| [`spec::project::Project::export`](../../src/spec/project.rs) | Replaces the spec JSON |
| [`spec::proved::build`](../../src/spec/proved.rs) | Reads the Rust file before and after, and copies the program beside the spec |
| [`spec::read_file`](../../src/spec/mod.rs) | Reads the spec JSON |
| [`spec::run`](../../src/spec/mod.rs) | Reads the spec JSON |
| [`spec::rust::Document::follow_rust`](../../src/spec/rust.rs) | Reads the Rust file that the spec names |
| [`spec::sync_file`](../../src/spec/mod.rs) | Reads and replaces the spec JSON |
| [`spec::view::projects::Picker::choose`](../../src/spec/view/projects.rs) | Checks whether the selected spec path already exists |
| [`spec::view::projects::Picker::new`](../../src/spec/view/projects.rs) | Resolves the active spec directory |
| [`tools::call`](../../src/tools.rs) | Lists a directory |
| [`tools::read`](../../src/tools.rs) | Reads a file |
| [`tools::save`](../../src/tools.rs) | Writes through a temporary file |
<!-- arch:end externals -->
