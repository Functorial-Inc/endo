# `spec`

The editor and batch mode share a document. Three patterns guide a turn.

- **Keep the author's words.** When several readings fit, attach a question
  to the phrase. A concrete example helps the author choose a reading.
- **Keep a working program.** A proof can become easy if the program changes
  underneath it. Refine appends one theorem. Chat handles intentional edits.
- **Show the gap.** A green compiler result can hide a missing property.
  Checks pairs each proposed reading with its theorem or question. Its next
  action leads back to the same intent, code or chat editor.

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`spec::binding`](../../../src/spec/binding.rs) | core | Links a person confirmed between a phrase and a declaration |
| [`spec::commit`](../../../src/spec/commit.rs) | core | The order of every write to the history and the spec file, proved atomic |
| [`spec::decision`](../../../src/spec/decision.rs) | core | Rank the phrases worth clarifying, offline |
| [`spec::export`](../../../src/spec/export.rs) | core | Export an executable Lean snapshot after a fresh check of its linked theorems |
| [`spec::impact`](../../../src/spec/impact.rs) | core | Find the intent phrases an edit to Lean may have left behind |
| [`spec`](../../../src/spec/mod.rs) | core | The spec document, and the model and Lean calls that work on it |
| [`spec::progress`](../../../src/spec/progress.rs) | core | Keep proposed readings of intent separate from the evidence Lean returned |
| [`spec::project`](../../../src/spec/project.rs) | local | Every revision of a spec, in a private SQLite database |
| [`spec::rebind`](../../../src/spec/rebind.rs) | core | Change what one phrase means, without replacing the file |
| [`spec::terms`](../../../src/spec/terms.rs) | core | A tiny classifier for terms the rules do not know |
| [`spec::view`](../../../src/spec/view.rs) | ui | The spec editor: its state, drawing and event loop |
| [`spec::view::controls`](../../../src/spec/view/controls.rs) | ui | Keys, buttons, tabs and the pane layout |
| [`spec::view::history`](../../../src/spec/view/history.rs) | ui | The history window: browse revisions without checking them out |
| [`spec::view::history::preview`](../../../src/spec/view/history/preview.rs) | ui | A revision, or its difference from its parent |
| [`spec::view::interpret`](../../../src/spec/view/interpret.rs) | ui | The dialog that changes the binding of a term |
| [`spec::view::panels`](../../../src/spec/view/panels.rs) | ui | Show intent links, suggestions and the next open property in Checks |
| [`spec::view::projects`](../../../src/spec/view/projects.rs) | ui | Start a named draft or return to a project without mixing revision histories |
| [`spec::view::resize`](../../../src/spec/view/resize.rs) | ui | Draggable borders between panes |
| [`spec::view::transcript`](../../../src/spec/view/transcript.rs) | ui | Fold agent stages and link current checks to source lines |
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
  spec__Document__read["Document::read"]:::core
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
  spec__export__run["export::run"]:::core
  spec__impact__outline["impact::outline"]:::core
  spec__impact__review["impact::review"]:::core
  spec__progress__Document__rows["progress::Document::rows"]:::core
  spec__project__Project__agree["project::Project::agree"]:::local
  spec__project__Project__amend_typing["project::Project::amend_typing"]:::local
  spec__project__Project__checkout["project::Project::checkout"]:::local
  spec__project__Project__export["project::Project::export"]:::local
  spec__project__Project__graph["project::Project::graph"]:::local
  spec__project__Project__init["project::Project::init"]:::local
  spec__project__Project__open["project::Project::open"]:::local
  spec__project__Project__open_in["project::Project::open_in"]:::local
  spec__project__Project__perform["project::Project::perform"]:::local
  spec__project__Project__recent["project::Project::recent"]:::local
  spec__project__Project__recent_in["project::Project::recent_in"]:::local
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
  spec__view__feedback["view::feedback"]:::ui
  spec__view__history__Desk__graph_event["view::history::Desk::graph_event"]:::ui
  spec__view__history__preview__Preview__load["view::history::preview::Preview::load"]:::ui
  spec__view__interpret__Desk__dialog_event["view::interpret::Desk::dialog_event"]:::ui
  spec__view__open_project["view::open_project"]:::ui
  spec__view__panels__Desk__bind["view::panels::Desk::bind"]:::ui
  spec__view__projects__Picker__choose["view::projects::Picker::choose"]:::ui
  spec__view__projects__Picker__new["view::projects::Picker::new"]:::ui
  spec__view__run["view::run"]:::ui
  spec__view__session["view::session"]:::ui
  spec__view__transcript__Desk__transcript["view::transcript::Desk::transcript"]:::ui
  spec__workspace__Workspace__call["workspace::Workspace::call"]:::core
  spec__workspace__Workspace__check["workspace::Workspace::check"]:::core
  spec__workspace__chat["workspace::chat"]:::core
  spec__workspace__converse["workspace::converse"]:::core
  tui__editor__keymap__Editor__map_key["tui::editor::keymap::Editor::map_key"]:::ui
  tui__editor__keymap__Keys__configured["tui::editor::keymap::Keys::configured"]:::ui
  tui__theme__follow_system["tui::theme::follow_system"]:::ui
  tui__theme__system_is_light["tui::theme::system_is_light"]:::ui
  main --> spec__run
  spec__Document__declarations --> spec__binding__Binding__target
  spec__Document__read -.-> ext_worktree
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
  spec__evaluate -.-> spec__progress__Document__rows
  spec__export__run --> auth__Gateway__open
  spec__export__run -.-> ext_worktree
  spec__export__run --> lean__check
  spec__export__run --> lean__env_key
  spec__export__run -.-> spec__Document__declarations
  spec__export__run -.-> spec__progress__Document__rows
  spec__impact__outline --> spec__Document__declarations
  spec__impact__review --> spec__Document__declarations
  spec__progress__Document__rows -.-> lean__env_key
  spec__progress__Document__rows --> spec__Document__declarations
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
  spec__project__Project__recent -.-> ext_projects
  spec__project__Project__recent --> spec__project__Project__recent_in
  spec__project__Project__recent_in -.-> ext_projects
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
  spec__run -.-> lean__env_key
  spec__run --> spec__Document__declarations
  spec__run --> spec__Document__read
  spec__run -.-> spec__binding__Document__sync
  spec__run --> spec__evaluate
  spec__run --> spec__export__run
  spec__run --> spec__progress__Document__rows
  spec__run --> spec__sync_file
  spec__run --> spec__view__run
  spec__sync_file -.-> ext_worktree
  spec__sync_file --> spec__Document__save
  spec__sync_file --> spec__binding__Document__sync
  spec__view__Desk__draw --> spec__decision__suggest
  spec__view__Desk__draw --> spec__view__transcript__Desk__transcript
  spec__view__Desk__draw -.-> tui__theme__system_is_light
  spec__view__Desk__restore -.-> lean__env_key
  spec__view__Desk__snapshot -.-> spec__binding__Document__sync
  spec__view__Work__commit -.-> spec__Document__declarations
  spec__view__Work__commit -.-> spec__binding__Document__sync
  spec__view__Work__commit --> spec__project__Project__graph
  spec__view__Work__commit --> spec__project__Project__record
  spec__view__Work__commit --> spec__view__Desk__restore
  spec__view__Work__commit --> spec__view__Work__finish
  spec__view__Work__finish -.-> lean__env_key
  spec__view__Work__finish -.-> spec__binding__Document__sync
  spec__view__Work__finish -.-> spec__progress__Document__rows
  spec__view__Work__launch --> spec__evaluate
  spec__view__Work__launch --> spec__rebind__Target__run
  spec__view__Work__launch --> spec__workspace__chat
  spec__view__feedback -.-> ext_dot_endo
  spec__view__feedback -.-> spec__binding__Document__sync
  spec__view__history__preview__Preview__load -.-> spec__binding__Document__sync
  spec__view__history__preview__Preview__load -.-> tui__theme__system_is_light
  spec__view__interpret__Desk__dialog_event --> tui__editor__keymap__Editor__map_key
  spec__view__open_project -.-> lean__env_key
  spec__view__open_project --> spec__binding__Document__sync
  spec__view__open_project --> spec__project__Project__checkout
  spec__view__open_project --> spec__project__Project__open
  spec__view__open_project --> spec__view__Desk__restore
  spec__view__open_project --> spec__view__Desk__snapshot
  spec__view__open_project -.-> tui__editor__keymap__Keys__configured
  spec__view__panels__Desk__bind --> spec__binding__Binding__target
  spec__view__projects__Picker__choose -.-> ext_worktree
  spec__view__projects__Picker__new -.-> ext_worktree
  spec__view__projects__Picker__new --> spec__project__Project__recent
  spec__view__run --> spec__view__session
  spec__view__run --> tui__theme__follow_system
  spec__view__session -.-> ext_user
  spec__view__session --> spec__Document__read
  spec__view__session --> spec__binding__follow
  spec__view__session --> spec__binding__rebase
  spec__view__session --> spec__project__Project__amend_typing
  spec__view__session --> spec__view__Work__commit
  spec__view__session --> spec__view__Work__launch
  spec__view__session --> spec__view__Work__poll
  spec__view__session --> spec__view__feedback
  spec__view__session --> spec__view__history__Desk__graph_event
  spec__view__session -.-> spec__view__history__preview__Preview__load
  spec__view__session --> spec__view__interpret__Desk__dialog_event
  spec__view__session --> spec__view__open_project
  spec__view__session --> spec__view__projects__Picker__choose
  spec__view__session --> spec__view__projects__Picker__new
  spec__view__session -.-> tui__editor__keymap__Editor__map_key
  spec__view__session -.-> tui__editor__keymap__Keys__configured
  spec__view__session -.-> tui__theme__system_is_light
  spec__view__transcript__Desk__transcript -.-> lean__env_key
  spec__view__transcript__Desk__transcript -.-> spec__binding__Document__sync
  spec__view__transcript__Desk__transcript -.-> spec__progress__Document__rows
  spec__view__transcript__Desk__transcript -.-> tui__theme__system_is_light
  spec__workspace__Workspace__call --> lean__check
  spec__workspace__Workspace__call -.-> lean__env_key
  spec__workspace__Workspace__call --> nix__check
  spec__workspace__Workspace__call -.-> spec__Document__declarations
  spec__workspace__Workspace__call -.-> spec__binding__Binding__target
  spec__workspace__Workspace__call -.-> spec__binding__Document__sync
  spec__workspace__Workspace__call -.-> spec__binding__follow
  spec__workspace__Workspace__call -.-> spec__binding__rebase
  spec__workspace__Workspace__call -.-> spec__impact__review
  spec__workspace__Workspace__call -.-> spec__progress__Document__rows
  spec__workspace__Workspace__call --> spec__workspace__Workspace__check
  spec__workspace__Workspace__check --> lean__check
  spec__workspace__Workspace__check -.-> lean__env_key
  spec__workspace__chat --> auth__Gateway__open
  spec__workspace__chat --> inference__models
  spec__workspace__chat --> spec__workspace__converse
  spec__workspace__converse --> accounting__append
  spec__workspace__converse --> inference__Model__complete
  spec__workspace__converse -.-> lean__env_key
  spec__workspace__converse -.-> nix__definition
  spec__workspace__converse -.-> spec__Document__declarations
  spec__workspace__converse --> spec__binding__Document__sync
  spec__workspace__converse --> spec__impact__outline
  spec__workspace__converse -.-> spec__impact__review
  spec__workspace__converse --> spec__progress__Document__rows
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
| [`spec::binding::Document::sync`](../../../src/spec/binding.rs) | Select the document format and rebuild derived intent links |
| [`spec::binding::follow`](../../../src/spec/binding.rs) | Carry a reworded phrase into its -- @spec comments |
| [`spec::binding::rebase`](../../../src/spec/binding.rs) | Move bindings with an edit, and flag the ones it touched |
| [`spec::commit::step`](../../../src/spec/commit.rs) | The nth write of an operation |
| [`spec::commit::recover`](../../../src/spec/commit.rs) | Finish or forget an interrupted save, or take in an outside edit |
| [`spec::decision::suggest`](../../../src/spec/decision.rs) | Up to twelve open terms, most important first |
| [`spec::export::run`](../../../src/spec/export.rs) | Recheck the exact source and audit assumptions before creating a new Lean file |
| [`spec::impact::outline`](../../../src/spec/impact.rs) | Index declarations with their phrases and dependencies, for the model |
| [`spec::impact::review`](../../../src/spec/impact.rs) | Compare two documents, and list linked phrases to review |
| [`spec::Document`](../../../src/spec/mod.rs) | Intent, Lean, proposed properties and the evidence for this revision |
| [`spec::Decl`](../../../src/spec/mod.rs) | A top-level Lean declaration and the phrases it is linked to |
| [`spec::Document::declarations`](../../../src/spec/mod.rs) | Index the Lean source and resolve links into the intent |
| [`spec::Document::read`](../../../src/spec/mod.rs) | Load the saved file or the starting state of an unexported draft |
| [`spec::Document::save`](../../../src/spec/mod.rs) | Replace the spec JSON atomically |
| [`spec::ask`](../../../src/spec/mod.rs) | One model request, with auxiliary verifier calls |
| [`spec::Outcome`](../../../src/spec/mod.rs) | A checked candidate and what each claim came to |
| [`spec::evaluate`](../../../src/spec/mod.rs) | Advance one open property or check the current Lean without generation |
| [`spec::sync_file`](../../../src/spec/mod.rs) | Write current links into a spec file without opening the editor |
| [`spec::run`](../../../src/spec/mod.rs) | Open, refine, synchronize or export the same revisioned document |
| [`spec::progress::Goal`](../../../src/spec/progress.rs) | One exact phrase and either a proposed theorem or a question for the author |
| [`spec::progress::Document::rows`](../../../src/spec/progress.rs) | Match an obligation to one named theorem and its exact intent link |
| [`spec::project::Snapshot`](../../../src/spec/project.rs) | The whole editor state at one revision |
| [`spec::project::Project`](../../../src/spec/project.rs) | A revision tree and its head |
| [`spec::project::Project::recent`](../../../src/spec/project.rs) | List recently edited paths without checking out any revisions |
| [`spec::project::Project::recent_in`](../../../src/spec/project.rs) | Ignore unrelated or unreadable databases in the history folder |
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
| [`spec::view::Desk`](../../../src/spec/view.rs) | Intent, Lean, Agent and the current revision’s open properties |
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
| [`spec::view::open_project`](../../../src/spec/view.rs) | Start each project with its own editors, history, evidence and agent context |
| [`spec::view::session`](../../../src/spec/view.rs) | The event loop: draw, poll jobs, apply one event, record the edit |
| [`spec::view::controls::Desk::input`](../../../src/spec/view/controls.rs) | Share refinement and navigation actions between keyboard and mouse |
| [`spec::view::history::Desk::graph_event`](../../../src/spec/view/history.rs) | Move through the tree, and return a revision to restore |
| [`spec::view::history::preview::Preview::load`](../../../src/spec/view/history/preview.rs) | Read a revision and its parent, and compare them |
| [`spec::view::interpret::Desk::dialog_event`](../../../src/spec/view/interpret.rs) | Edit the new interpretation, and return it on Enter |
| [`spec::view::panels::Desk::bind`](../../../src/spec/view/panels.rs) | Link the selected phrase to the declaration under the cursor |
| [`spec::view::projects::Picker::new`](../../../src/spec/view/projects.rs) | Offer a new spec next to the active one and previously edited projects |
| [`spec::view::projects::Picker::choose`](../../../src/spec/view/projects.rs) | Prevent a new name from replacing a file or reopening a draft by accident |
| [`spec::view::transcript::Desk::transcript`](../../../src/spec/view/transcript.rs) | Draw the log, with clickable diagnostics |
| [`spec::workspace::Workspace`](../../../src/spec/workspace.rs) | The working copy, and the document the turn began with |
| [`spec::workspace::Workspace::check`](../../../src/spec/workspace.rs) | Record only a whole-file Lean check as evidence on this draft |
| [`spec::workspace::Workspace::call`](../../../src/spec/workspace.rs) | Run one tool call on the working copy |
| [`spec::workspace::chat`](../../../src/spec/workspace.rs) | Answer a chat message, editing the document if asked |
| [`spec::workspace::converse`](../../../src/spec/workspace.rs) | The tool loop: up to 24 rounds that change only the working copy |
<!-- arch:end items -->
