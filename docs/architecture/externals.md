# Outside the program

Each section is something Endo does not control, with every function that reaches it.

<!-- arch:begin externals -->
## Local tools

Isolated C compiler and CBMC.

| Where | What crosses the boundary |
| --- | --- |
| [`spec::viverra::verify::Worker::run`](../../src/spec/viverra/verify.rs) | Executes fixed commands with a private scratch directory |
| [`toolchain::Tools::command`](../../src/toolchain.rs) | Configures bubblewrap or the macOS sandbox |

## Browser

Opened for sign-in, sign-up and checkout.

| Where | What crosses the boundary |
| --- | --- |
| [`auth::Gateway::login`](../../src/auth.rs) | `open` or `xdg-open` with the authorize URL |
| [`auth::loopback::handle`](../../src/auth/loopback.rs) | GET /callback on 127.0.0.1 |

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

## Docker

Runs the resolver, and every checker without a network.

| Where | What crosses the boundary |
| --- | --- |
| [`nix_service::resolve`](../../services/nix/main.rs) | resolve.sh, the only step with a network or a writable store |
| [`nix_service::run`](../../services/nix/main.rs) | docker run --network=none --read-only, source on stdin |

## ~/.endo

Input history, the keymap and local reviews.

| Where | What crosses the boundary |
| --- | --- |
| [`spec::view::feedback`](../../src/spec/view.rs) | Writes reviews/endo-review-*.json |
| [`toolchain::Binary::get`](../../src/toolchain.rs) | Reads and populates the local tool cache |
| [`toolchain::package`](../../src/toolchain.rs) | Nix maps the private store for this command on Linux |
| [`toolchain::prepare`](../../src/toolchain.rs) | Creates local tools and store directories |
| [`toolchain::zig`](../../src/toolchain.rs) | Publishes a complete Zig directory in one rename |
| [`tui::editor::Editor::load_history`](../../src/tui/editor.rs) | Reads history or lean_history |
| [`tui::editor::Editor::save_history`](../../src/tui/editor.rs) | Appends to history or lean_history |
| [`tui::editor::keymap::Keys::configured`](../../src/tui/editor/keymap.rs) | Reads keymap |

## Endo executable

The installed binary on disk.

| Where | What crosses the boundary |
| --- | --- |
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
| [`build::cancel`](../../src/build.rs) | DELETE /lean/v1/builds/{id} |
| [`build::list`](../../src/build.rs) | GET /lean/v1/builds |
| [`build::log`](../../src/build.rs) | GET /lean/v1/builds/{id}/log |
| [`build::start`](../../src/build.rs) | POST /lean/v1/builds |
| [`build::status`](../../src/build.rs) | GET /lean/v1/builds/{id} |
| [`build::watch`](../../src/build.rs) | GET /lean/v1/builds/{id}, every 15 s |
| [`inference::Model::complete`](../../src/inference.rs) | POST /infer/v1/messages, answered as server-sent events |
| [`inference::models`](../../src/inference.rs) | GET /infer/v1/models |
| [`lean::evaluate`](../../src/lean.rs) | POST /lean/v1/eval |
| [`nix::check`](../../src/nix.rs) | POST /lean/v1/nix/check |
| [`nix_service::check`](../../services/nix/main.rs) | Serves POST /v1/nix/check to the gateway |
| [`nix_service::main`](../../services/nix/main.rs) | Listens on NIX_LISTEN |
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

## macOS Keychain

Reached through /usr/bin/security.

| Where | What crosses the boundary |
| --- | --- |
| [`auth::creds::keychain_delete`](../../src/auth/creds.rs) | security delete-generic-password |
| [`auth::creds::keychain_read`](../../src/auth/creds.rs) | security find-generic-password |
| [`auth::creds::keychain_write`](../../src/auth/creds.rs) | security -i, so a token is never an argument |

## Spend ledger

~/.local/share/endo/ledger/spend.jsonl, one JSON line per model call.

| Where | What crosses the boundary |
| --- | --- |
| [`accounting::append`](../../src/accounting.rs) | Appends one line |
| [`accounting::report`](../../src/accounting.rs) | Reads every line |

## Binary caches

cache.nixos.org and ziglang.org.

| Where | What crosses the boundary |
| --- | --- |
| [`toolchain::download`](../../src/toolchain.rs) | Downloads pinned archives without gateway credentials |
| [`toolchain::package`](../../src/toolchain.rs) | Static Nix fetches signed closures for pinned nixpkgs |
| [`toolchain::shell`](../../src/toolchain.rs) | Starts the embedded Linux Nix client |

## Project shell

$SHELL -c in its own process group, with the user's permissions.

| Where | What crosses the boundary |
| --- | --- |
| [`shell::run`](../../src/shell.rs) | Runs the command and reads stdout and stderr |

## Project database

One SQLite file per spec path in ~/.endo/projects.

| Where | What crosses the boundary |
| --- | --- |
| [`spec::project::Project::checkout`](../../src/spec/project.rs) | Reads a revision |
| [`spec::project::Project::graph`](../../src/spec/project.rs) | Reads every revision label |
| [`spec::project::Project::init`](../../src/spec/project.rs) | Creates the schema and compares the last exported document |
| [`spec::project::Project::open_in`](../../src/spec/project.rs) | Opens the database, mode 0600 |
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

## Working directory

The project Endo was started in.

| Where | What crosses the boundary |
| --- | --- |
| [`mention::expand`](../../src/mention.rs) | Reads the mentioned files and directories |
| [`mention::walk`](../../src/mention.rs) | Walks directories, with limits |
| [`repl::Repl::command`](../../src/repl.rs) | :load reads a file |
| [`spec::Document::save`](../../src/spec/mod.rs) | Writes endo.spec.json |
| [`spec::project::Project::export`](../../src/spec/project.rs) | Replaces the spec JSON |
| [`spec::run`](../../src/spec/mod.rs) | Reads the spec JSON |
| [`spec::sync_file`](../../src/spec/mod.rs) | Reads and replaces the spec JSON |
| [`spec::viverra::generation::Generator::request`](../../src/spec/viverra/generation.rs) | Stores per-stage requests, responses and metrics |
| [`spec::viverra::replay_at`](../../src/spec/viverra/mod.rs) | Reads frozen artifacts from a local directory |
| [`spec::viverra::replay`](../../src/spec/viverra/mod.rs) | Reads a single immutable run including the recorded Clang tree |
| [`spec::viverra::run`](../../src/spec/viverra/mod.rs) | Reports the run ids for each local benchmark row |
| [`spec::viverra::start`](../../src/spec/viverra/mod.rs) | Writes immutable run artifacts in .endo/viverra |
| [`spec::viverra::verify::Worker::check`](../../src/spec/viverra/verify.rs) | Stores each model query and its preprocessed input |
| [`spec::viverra::verify::Worker::compile`](../../src/spec/viverra/verify.rs) | Writes a scratch translation unit |
| [`spec::viverra::verify::Worker::run`](../../src/spec/viverra/verify.rs) | Saves exact commands and worker streams under the run id |
| [`spec::viverra::verify::read_verdict`](../../src/spec/viverra/verify.rs) | Reads solver streams without executing archived code |
| [`spec::viverra::verify::replay`](../../src/spec/viverra/verify.rs) | Rechecks saved queries and decodes worker outputs |
| [`spec::viverra::write`](../../src/spec/viverra/mod.rs) | Writes one file in a fresh run |
| [`toolchain::zig`](../../src/toolchain.rs) | Runs the system tar in a private directory |
| [`tools::call`](../../src/tools.rs) | Lists a directory |
| [`tools::read`](../../src/tools.rs) | Reads a file |
| [`tools::save`](../../src/tools.rs) | Writes through a temporary file |
<!-- arch:end externals -->
