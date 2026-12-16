# `spec`

Generate with bounded facts uses the same snapshot and background job as the Lean editor. A run stores the original C source, links and evidence together. Only a reachable success on the reduced model receives an overlay. The Lean status is independent. Intent edits leave a stale review available in history.

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`spec::binding`](../../../src/spec/binding.rs) | core | Links a person confirmed between a phrase and a declaration |
| [`spec::commit`](../../../src/spec/commit.rs) | core | The order of every write to the history and the spec file, proved atomic |
| [`spec::decision`](../../../src/spec/decision.rs) | core | Rank the phrases worth clarifying, offline |
| [`spec::impact`](../../../src/spec/impact.rs) | core | Find the intent phrases an edit to Lean may have left behind |
| [`spec`](../../../src/spec/mod.rs) | core | The spec document, and the model and Lean calls that work on it |
| [`spec::project`](../../../src/spec/project.rs) | local | Every revision of a spec, in a private SQLite database |
| [`spec::rebind`](../../../src/spec/rebind.rs) | core | Change what one phrase means, without replacing the file |
| [`spec::terms`](../../../src/spec/terms.rs) | core | A tiny classifier for terms the rules do not know |
| [`spec::view`](../../../src/spec/view.rs) | ui | The spec editor: its state, drawing and event loop |
| [`spec::view::controls`](../../../src/spec/view/controls.rs) | ui | Keys, buttons, tabs and the pane layout |
| [`spec::view::history`](../../../src/spec/view/history.rs) | ui | The history window: browse revisions without checking them out |
| [`spec::view::history::preview`](../../../src/spec/view/history/preview.rs) | ui | A revision, or its difference from its parent |
| [`spec::view::interpret`](../../../src/spec/view/interpret.rs) | ui | The dialog that changes the binding of a term |
| [`spec::view::panels`](../../../src/spec/view/panels.rs) | ui | Suggestions, manual links, and the Checks and Links tabs |
| [`spec::view::resize`](../../../src/spec/view/resize.rs) | ui | Draggable borders between panes |
| [`spec::view::transcript`](../../../src/spec/view/transcript.rs) | ui | The agent log, folded into stages |
| [`spec::viverra::generation`](../../../src/spec/viverra/generation.rs) | remote | Request independent C and property candidates from the configured Endo model |
| [`spec::viverra`](../../../src/spec/viverra/mod.rs) | core | Keep candidate claims, reduced C evidence and reviewer decisions separate from Lean |
| [`spec::viverra::model`](../../../src/spec/viverra/model.rs) | core | Bind assertion insertions to Clang statements and build whole-program queries |
| [`spec::viverra::verify`](../../../src/spec/viverra/verify.rs) | local | Decode CBMC properties and verify ordered predicates under their exact prefixes |
| [`spec::workspace`](../../../src/spec/workspace.rs) | core | Let Ergo edit Lean, intent and links in one chat turn |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  accounting__append["accounting::append"]:::local
  auth__Gateway__open["auth::Gateway::open"]:::remote
  auth__creds__Store__load["auth::creds::Store::load"]:::local
  ext_bounded(["Local tools"]):::external
  ext_dot_endo(["~/.endo"]):::external
  ext_projects(["Project database"]):::external
  ext_user(["Person"]):::external
  ext_worktree(["Working directory"]):::external
  inference__Model__complete["inference::Model::complete"]:::remote
  inference__models["inference::models"]:::remote
  lean__check["lean::check"]:::remote
  lean__env_key["lean::env_key"]:::remote
  lean__new_failures["lean::new_failures"]:::remote
  main["main"]:::entry
  nix__check["nix::check"]:::remote
  nix__definition["nix::definition"]:::remote
  spec__Document__declarations["Document::declarations"]:::core
  spec__Document__save["Document::save"]:::core
  spec__ask["ask"]:::core
  spec__binding__Binding__target["binding::Binding::target"]:::core
  spec__binding__Document__sync["binding::Document::sync"]:::core
  spec__binding__follow["binding::follow"]:::core
  spec__binding__rebase["binding::rebase"]:::core
  spec__commit__recover["commit::recover"]:::core
  spec__commit__step["commit::step"]:::core
  spec__decision__suggest["decision::suggest"]:::core
  spec__evaluate["evaluate"]:::core
  spec__impact__outline["impact::outline"]:::core
  spec__impact__review["impact::review"]:::core
  spec__project__Project__agree["project::Project::agree"]:::local
  spec__project__Project__amend_typing["project::Project::amend_typing"]:::local
  spec__project__Project__checkout["project::Project::checkout"]:::local
  spec__project__Project__export["project::Project::export"]:::local
  spec__project__Project__graph["project::Project::graph"]:::local
  spec__project__Project__init["project::Project::init"]:::local
  spec__project__Project__open["project::Project::open"]:::local
  spec__project__Project__open_in["project::Project::open_in"]:::local
  spec__project__Project__perform["project::Project::perform"]:::local
  spec__project__Project__record["project::Project::record"]:::local
  spec__project__Project__steps["project::Project::steps"]:::local
  spec__rebind__Target__apply["rebind::Target::apply"]:::core
  spec__rebind__Target__run["rebind::Target::run"]:::core
  spec__run["run"]:::core
  spec__sync_file["sync_file"]:::core
  spec__view__Desk__draw["view::Desk::draw"]:::ui
  spec__view__Desk__restore["view::Desk::restore"]:::ui
  spec__view__Desk__snapshot["view::Desk::snapshot"]:::ui
  spec__view__Work__commit["view::Work::commit"]:::ui
  spec__view__Work__finish["view::Work::finish"]:::ui
  spec__view__Work__launch["view::Work::launch"]:::ui
  spec__view__Work__poll["view::Work::poll"]:::ui
  spec__view__controls__Desk__input["view::controls::Desk::input"]:::ui
  spec__view__feedback["view::feedback"]:::ui
  spec__view__history__Desk__graph_event["view::history::Desk::graph_event"]:::ui
  spec__view__history__preview__Preview__load["view::history::preview::Preview::load"]:::ui
  spec__view__interpret__Desk__dialog_event["view::interpret::Desk::dialog_event"]:::ui
  spec__view__panels__Desk__bind["view::panels::Desk::bind"]:::ui
  spec__view__run["view::run"]:::ui
  spec__view__session["view::session"]:::ui
  spec__view__transcript__Desk__transcript["view::transcript::Desk::transcript"]:::ui
  spec__viverra__generation__Generator__request["viverra::generation::Generator::request"]:::remote
  spec__viverra__model__Program__order["viverra::model::Program::order"]:::core
  spec__viverra__replay["viverra::replay"]:::core
  spec__viverra__replay_at["viverra::replay_at"]:::core
  spec__viverra__run["viverra::run"]:::core
  spec__viverra__start["viverra::start"]:::core
  spec__viverra__verify__Worker__check["viverra::verify::Worker::check"]:::local
  spec__viverra__verify__Worker__compile["viverra::verify::Worker::compile"]:::local
  spec__viverra__verify__Worker__run["viverra::verify::Worker::run"]:::local
  spec__viverra__verify__read_verdict["viverra::verify::read_verdict"]:::local
  spec__viverra__verify__replay["viverra::verify::replay"]:::local
  spec__viverra__write["viverra::write"]:::core
  spec__workspace__Workspace__call["workspace::Workspace::call"]:::core
  spec__workspace__Workspace__check["workspace::Workspace::check"]:::core
  spec__workspace__chat["workspace::chat"]:::core
  spec__workspace__converse["workspace::converse"]:::core
  toolchain__Tools__command["toolchain::Tools::command"]:::local
  toolchain__prepare["toolchain::prepare"]:::local
  tui__editor__keymap__Editor__map_key["tui::editor::keymap::Editor::map_key"]:::ui
  tui__editor__keymap__Keys__configured["tui::editor::keymap::Keys::configured"]:::ui
  tui__theme__follow_system["tui::theme::follow_system"]:::ui
  tui__theme__system_is_light["tui::theme::system_is_light"]:::ui
  main --> spec__run
  main --> spec__viverra__run
  spec__Document__declarations --> spec__binding__Binding__target
  spec__Document__save -.-> ext_worktree
  spec__ask --> accounting__append
  spec__ask --> inference__Model__complete
  spec__ask --> nix__check
  spec__ask --> nix__definition
  spec__binding__Document__sync --> spec__Document__declarations
  spec__binding__follow -.-> spec__Document__declarations
  spec__evaluate --> auth__Gateway__open
  spec__evaluate -.-> auth__creds__Store__load
  spec__evaluate --> inference__models
  spec__evaluate --> lean__check
  spec__evaluate --> lean__env_key
  spec__evaluate --> spec__Document__declarations
  spec__evaluate --> spec__ask
  spec__impact__outline --> spec__Document__declarations
  spec__impact__review --> spec__Document__declarations
  spec__project__Project__agree -.-> spec__binding__Document__sync
  spec__project__Project__agree --> spec__commit__recover
  spec__project__Project__agree --> spec__project__Project__perform
  spec__project__Project__amend_typing --> spec__project__Project__perform
  spec__project__Project__checkout -.-> ext_projects
  spec__project__Project__checkout -.-> spec__binding__Document__sync
  spec__project__Project__checkout --> spec__project__Project__perform
  spec__project__Project__export -.-> ext_worktree
  spec__project__Project__export -.-> spec__binding__Document__sync
  spec__project__Project__export --> spec__project__Project__perform
  spec__project__Project__graph -.-> ext_projects
  spec__project__Project__init -.-> ext_projects
  spec__project__Project__init --> spec__project__Project__agree
  spec__project__Project__open --> spec__project__Project__open_in
  spec__project__Project__open_in -.-> ext_projects
  spec__project__Project__open_in --> spec__project__Project__init
  spec__project__Project__perform --> spec__project__Project__steps
  spec__project__Project__record --> spec__project__Project__perform
  spec__project__Project__steps -.-> ext_projects
  spec__project__Project__steps --> spec__commit__step
  spec__rebind__Target__apply --> spec__Document__declarations
  spec__rebind__Target__apply --> spec__binding__Binding__target
  spec__rebind__Target__apply --> spec__binding__Document__sync
  spec__rebind__Target__run --> auth__Gateway__open
  spec__rebind__Target__run -.-> auth__creds__Store__load
  spec__rebind__Target__run --> inference__models
  spec__rebind__Target__run --> lean__check
  spec__rebind__Target__run --> lean__new_failures
  spec__rebind__Target__run --> spec__Document__declarations
  spec__rebind__Target__run --> spec__ask
  spec__rebind__Target__run -.-> spec__impact__review
  spec__rebind__Target__run --> spec__rebind__Target__apply
  spec__run -.-> ext_user
  spec__run -.-> ext_worktree
  spec__run --> spec__Document__declarations
  spec__run --> spec__binding__Document__sync
  spec__run --> spec__evaluate
  spec__run --> spec__sync_file
  spec__run --> spec__view__run
  spec__sync_file -.-> ext_worktree
  spec__sync_file --> spec__Document__save
  spec__sync_file --> spec__binding__Document__sync
  spec__view__Desk__draw -.-> spec__binding__Document__sync
  spec__view__Desk__draw --> spec__decision__suggest
  spec__view__Desk__draw --> spec__view__transcript__Desk__transcript
  spec__view__Desk__draw -.-> tui__theme__system_is_light
  spec__view__Desk__snapshot -.-> spec__binding__Document__sync
  spec__view__Work__commit -.-> spec__Document__declarations
  spec__view__Work__commit -.-> spec__binding__Document__sync
  spec__view__Work__commit --> spec__project__Project__graph
  spec__view__Work__commit --> spec__project__Project__record
  spec__view__Work__commit --> spec__view__Desk__restore
  spec__view__Work__commit --> spec__view__Work__finish
  spec__view__Work__finish --> spec__binding__Document__sync
  spec__view__Work__launch --> spec__evaluate
  spec__view__Work__launch --> spec__rebind__Target__run
  spec__view__Work__launch --> spec__viverra__start
  spec__view__Work__launch --> spec__workspace__chat
  spec__view__feedback -.-> ext_dot_endo
  spec__view__feedback -.-> spec__binding__Document__sync
  spec__view__history__preview__Preview__load -.-> spec__binding__Document__sync
  spec__view__history__preview__Preview__load -.-> tui__theme__system_is_light
  spec__view__interpret__Desk__dialog_event --> tui__editor__keymap__Editor__map_key
  spec__view__panels__Desk__bind --> spec__binding__Binding__target
  spec__view__run --> spec__view__session
  spec__view__run --> tui__theme__follow_system
  spec__view__session -.-> ext_user
  spec__view__session --> spec__Document__declarations
  spec__view__session --> spec__binding__Document__sync
  spec__view__session --> spec__binding__follow
  spec__view__session --> spec__binding__rebase
  spec__view__session --> spec__project__Project__amend_typing
  spec__view__session --> spec__project__Project__checkout
  spec__view__session --> spec__project__Project__export
  spec__view__session --> spec__project__Project__graph
  spec__view__session --> spec__project__Project__open
  spec__view__session --> spec__project__Project__record
  spec__view__session --> spec__view__Desk__draw
  spec__view__session --> spec__view__Desk__restore
  spec__view__session --> spec__view__Desk__snapshot
  spec__view__session --> spec__view__Work__commit
  spec__view__session --> spec__view__Work__launch
  spec__view__session --> spec__view__Work__poll
  spec__view__session --> spec__view__controls__Desk__input
  spec__view__session --> spec__view__feedback
  spec__view__session --> spec__view__history__Desk__graph_event
  spec__view__session -.-> spec__view__history__preview__Preview__load
  spec__view__session --> spec__view__interpret__Desk__dialog_event
  spec__view__session --> spec__view__panels__Desk__bind
  spec__view__session -.-> tui__editor__keymap__Editor__map_key
  spec__view__session -.-> tui__editor__keymap__Keys__configured
  spec__view__session -.-> tui__theme__system_is_light
  spec__view__transcript__Desk__transcript -.-> spec__binding__Document__sync
  spec__view__transcript__Desk__transcript -.-> tui__theme__system_is_light
  spec__viverra__generation__Generator__request --> accounting__append
  spec__viverra__generation__Generator__request -.-> ext_worktree
  spec__viverra__generation__Generator__request --> inference__Model__complete
  spec__viverra__generation__Generator__request --> spec__viverra__write
  spec__viverra__replay -.-> ext_worktree
  spec__viverra__replay --> spec__viverra__replay_at
  spec__viverra__replay_at -.-> ext_worktree
  spec__viverra__replay_at --> spec__viverra__model__Program__order
  spec__viverra__replay_at --> spec__viverra__verify__replay
  spec__viverra__run -.-> ext_worktree
  spec__viverra__run --> spec__viverra__replay
  spec__viverra__run --> spec__viverra__start
  spec__viverra__start -.-> auth__Gateway__open
  spec__viverra__start -.-> auth__creds__Store__load
  spec__viverra__start -.-> ext_worktree
  spec__viverra__start -.-> inference__models
  spec__viverra__start --> spec__Document__save
  spec__viverra__start --> spec__binding__Document__sync
  spec__viverra__start -.-> spec__viverra__generation__Generator__request
  spec__viverra__start --> spec__viverra__model__Program__order
  spec__viverra__start -.-> spec__viverra__verify__Worker__check
  spec__viverra__start --> spec__viverra__verify__Worker__compile
  spec__viverra__start --> spec__viverra__write
  spec__viverra__start --> toolchain__prepare
  spec__viverra__verify__Worker__check -.-> ext_worktree
  spec__viverra__verify__Worker__check --> spec__viverra__verify__Worker__run
  spec__viverra__verify__Worker__compile -.-> ext_worktree
  spec__viverra__verify__Worker__compile --> spec__viverra__verify__Worker__run
  spec__viverra__verify__Worker__run -.-> ext_bounded
  spec__viverra__verify__Worker__run -.-> ext_worktree
  spec__viverra__verify__Worker__run --> toolchain__Tools__command
  spec__viverra__verify__read_verdict -.-> ext_worktree
  spec__viverra__verify__replay -.-> ext_worktree
  spec__viverra__verify__replay --> spec__viverra__verify__read_verdict
  spec__viverra__write -.-> ext_worktree
  spec__workspace__Workspace__call --> lean__check
  spec__workspace__Workspace__call --> nix__check
  spec__workspace__Workspace__call -.-> spec__Document__declarations
  spec__workspace__Workspace__call -.-> spec__binding__Binding__target
  spec__workspace__Workspace__call -.-> spec__binding__Document__sync
  spec__workspace__Workspace__call -.-> spec__binding__follow
  spec__workspace__Workspace__call -.-> spec__binding__rebase
  spec__workspace__Workspace__call -.-> spec__impact__review
  spec__workspace__Workspace__call --> spec__workspace__Workspace__check
  spec__workspace__Workspace__check --> lean__check
  spec__workspace__chat --> auth__Gateway__open
  spec__workspace__chat --> inference__models
  spec__workspace__chat --> spec__workspace__converse
  spec__workspace__converse --> accounting__append
  spec__workspace__converse --> inference__Model__complete
  spec__workspace__converse -.-> nix__definition
  spec__workspace__converse -.-> spec__Document__declarations
  spec__workspace__converse --> spec__binding__Document__sync
  spec__workspace__converse --> spec__impact__outline
  spec__workspace__converse -.-> spec__impact__review
  spec__workspace__converse --> spec__workspace__Workspace__call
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
| [`spec::binding::Origin`](../../../src/spec/binding.rs) | An exact quote, its position and its declaration |
| [`spec::binding::Binding::target`](../../../src/spec/binding.rs) | The declaration it points at, unless that is ambiguous or stale |
| [`spec::binding::Document::sync`](../../../src/spec/binding.rs) | Select the portable format and rebuild links from the intent, Lean and user bindings |
| [`spec::binding::follow`](../../../src/spec/binding.rs) | Carry a reworded phrase into its -- @spec comments |
| [`spec::binding::rebase`](../../../src/spec/binding.rs) | Move bindings with an edit, and flag the ones it touched |
| [`spec::commit::step`](../../../src/spec/commit.rs) | The nth write of an operation |
| [`spec::commit::recover`](../../../src/spec/commit.rs) | Finish or forget an interrupted save, or take in an outside edit |
| [`spec::decision::suggest`](../../../src/spec/decision.rs) | Up to twelve open terms, most important first |
| [`spec::impact::outline`](../../../src/spec/impact.rs) | Index declarations with their phrases and dependencies, for the model |
| [`spec::impact::review`](../../../src/spec/impact.rs) | Compare two documents, and list linked phrases to review |
| [`spec::Document`](../../../src/spec/mod.rs) | Intent, Lean, links and the optional bounded C review |
| [`spec::Decl`](../../../src/spec/mod.rs) | A top-level Lean declaration and the phrases it is linked to |
| [`spec::Document::declarations`](../../../src/spec/mod.rs) | Index the Lean source and resolve links into the intent |
| [`spec::Document::save`](../../../src/spec/mod.rs) | Replace the spec JSON atomically |
| [`spec::ask`](../../../src/spec/mod.rs) | One model request, with auxiliary verifier calls |
| [`spec::Outcome`](../../../src/spec/mod.rs) | A checked candidate and what each claim came to |
| [`spec::evaluate`](../../../src/spec/mod.rs) | Generate Lean if asked, check it, and isolate failing claims |
| [`spec::sync_file`](../../../src/spec/mod.rs) | Write current links into a spec file without opening the editor |
| [`spec::run`](../../../src/spec/mod.rs) | Open the editor, evaluate one document with --batch, or refresh links with --sync |
| [`spec::project::Snapshot`](../../../src/spec/project.rs) | The whole editor state at one revision |
| [`spec::project::Project`](../../../src/spec/project.rs) | A revision tree and its head |
| [`spec::project::Project::open`](../../../src/spec/project.rs) | Find the database for a path |
| [`spec::project::Project::open_in`](../../../src/spec/project.rs) | Create the private folder and file, and open them |
| [`spec::project::Project::init`](../../../src/spec/project.rs) | Resume the head, or record an edit made outside Endo |
| [`spec::project::Project::agree`](../../../src/spec/project.rs) | Bring the history and the spec file back into agreement |
| [`spec::project::Project::perform`](../../../src/spec/project.rs) | Run one operation, and roll it back if a step fails |
| [`spec::project::Project::steps`](../../../src/spec/project.rs) | Carry out the steps of an operation, in the order that is proved atomic |
| [`spec::project::Project::export`](../../../src/spec/project.rs) | Save the document to the spec file and note that it was saved |
| [`spec::project::Project::record`](../../../src/spec/project.rs) | Add a child revision, and perhaps move the head to it |
| [`spec::project::Project::amend_typing`](../../../src/spec/project.rs) | Fold a burst of typing into one revision |
| [`spec::project::Project::checkout`](../../../src/spec/project.rs) | Move the head. No branch is ever deleted |
| [`spec::project::Project::graph`](../../../src/spec/project.rs) | The revision tree as text |
| [`spec::rebind::Target`](../../../src/spec/rebind.rs) | One linked occurrence of a phrase |
| [`spec::rebind::Target::apply`](../../../src/spec/rebind.rs) | Accept `LINK n` or one safe declaration with the same name |
| [`spec::rebind::Target::run`](../../../src/spec/rebind.rs) | Ask for the change, and keep it only if Lean gets no worse |
| [`spec::view::Desk`](../../../src/spec/view.rs) | Three editors, panels, links, the log and the bounded C review |
| [`spec::view::Desk::snapshot`](../../../src/spec/view.rs) | Capture the screen as a revision |
| [`spec::view::Desk::restore`](../../../src/spec/view.rs) | Put a revision on screen |
| [`spec::view::Desk::draw`](../../../src/spec/view.rs) | Lay out and paint one frame |
| [`spec::view::feedback`](../../../src/spec/view.rs) | Save a local training record |
| [`spec::view::run`](../../../src/spec/view.rs) | Take over the terminal, and give it back on any exit |
| [`spec::view::Work`](../../../src/spec/view.rs) | One background job and the revision it started from |
| [`spec::view::Work::launch`](../../../src/spec/view.rs) | Spawn a job on a snapshot, and stream its log back |
| [`spec::view::Work::poll`](../../../src/spec/view.rs) | Drain a job's channel without waiting |
| [`spec::view::Work::commit`](../../../src/spec/view.rs) | Record a result, on a side branch if the person moved on |
| [`spec::view::Work::finish`](../../../src/spec/view.rs) | Fold a result into its snapshot |
| [`spec::view::session`](../../../src/spec/view.rs) | The event loop: draw, poll jobs, apply one event, record the edit |
| [`spec::view::controls::Desk::input`](../../../src/spec/view/controls.rs) | Share keyboard actions with clickable editor controls |
| [`spec::view::history::Desk::graph_event`](../../../src/spec/view/history.rs) | Move through the tree, and return a revision to restore |
| [`spec::view::history::preview::Preview::load`](../../../src/spec/view/history/preview.rs) | Read a revision and its parent, and compare them |
| [`spec::view::interpret::Desk::dialog_event`](../../../src/spec/view/interpret.rs) | Edit the new interpretation, and return it on Enter |
| [`spec::view::panels::Desk::bind`](../../../src/spec/view/panels.rs) | Link the selected phrase to the declaration under the cursor |
| [`spec::view::transcript::Desk::transcript`](../../../src/spec/view/transcript.rs) | Draw the log, with clickable diagnostics |
| [`spec::viverra::generation::Generator::request`](../../../src/spec/viverra/generation.rs) | Cache the complete request and retry invalid candidates with diagnostics |
| [`spec::viverra::start`](../../../src/spec/viverra/mod.rs) | Preserve frozen source, run all checks and publish an inspectable bounded review |
| [`spec::viverra::write`](../../../src/spec/viverra/mod.rs) | Save a JSON evidence artifact |
| [`spec::viverra::replay`](../../../src/spec/viverra/mod.rs) | Rebuild evidence from saved artifacts after checking snapshot hashes |
| [`spec::viverra::replay_at`](../../../src/spec/viverra/mod.rs) | Recompute the order and check both the model and stored review |
| [`spec::viverra::run`](../../../src/spec/viverra/mod.rs) | Drive the same bounded job headlessly and report every selected row |
| [`spec::viverra::model::Program::order`](../../../src/spec/viverra/model.rs) | Visit direct callees once before subsequent assertions |
| [`spec::viverra::verify::Worker::run`](../../../src/spec/viverra/verify.rs) | Bound compiler and checker processes and retain diagnostics |
| [`spec::viverra::verify::Worker::compile`](../../../src/spec/viverra/verify.rs) | Compile the snapshot or extract its Clang syntax tree |
| [`spec::viverra::verify::Worker::check`](../../../src/spec/viverra/verify.rs) | Preprocess the symbolic input model and isolate one property |
| [`spec::viverra::verify::replay`](../../../src/spec/viverra/verify.rs) | Reconstruct both attempts and root closure without a model or solver |
| [`spec::viverra::verify::read_verdict`](../../../src/spec/viverra/verify.rs) | Recover the captured process exit and JSON property table |
| [`spec::workspace::Workspace`](../../../src/spec/workspace.rs) | The working copy, and the document the turn began with |
| [`spec::workspace::Workspace::check`](../../../src/spec/workspace.rs) | Check the working copy and remember the verdict |
| [`spec::workspace::Workspace::call`](../../../src/spec/workspace.rs) | Run one tool call on the working copy |
| [`spec::workspace::chat`](../../../src/spec/workspace.rs) | Answer a chat message, editing the document if asked |
| [`spec::workspace::converse`](../../../src/spec/workspace.rs) | The tool loop: up to 24 rounds that change only the working copy |
<!-- arch:end items -->
