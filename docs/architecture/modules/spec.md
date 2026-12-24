# `spec`

The editor and batch mode share a document. Three patterns guide a turn.

- **Keep the author's words.** When several readings fit, attach a question
  to the phrase. A concrete example helps the author choose a reading.
- **Keep a working program.** A proof can become easy if the program changes
  underneath it. Each proof attempt appends at most one theorem.
- **Show the gap.** A green compiler result can hide a missing property.
  Checks pairs each proposed reading with its theorem or question. Its next
  action leads back to the same intent, code or chat editor.

The [workflow](../states/workflow.md) follows worker events. The modal and
agent share the same next action. The modal renders obligations and source
review notes with the chat Markdown renderer.

An intent edit leaves the original Lean visible. On refinement,
`spec::binding::Document::refresh_links` applies replacements in reverse
line order so a multiline edit cannot shift the next target. A declaration
with a surviving link keeps its implementation. Even when no links break,
`spec::binding::Document::unbound_phrases` collects uncovered property quotes
and terms suggested by the editor. `spec::binding::Document::apply_inspection`
validates the proposed links and appends fresh definitions as one edit.
Lean checks the combined file, including callers of changed definitions.

`spec::suggest::ideas` answers while the author types. It is a closed-set
classifier: the topics and their requirements are written by hand in
`intents.txt`, and one pass gives a probability for each topic. A small
model fitted at startup is enough for that, so it needs no download and runs
between two keys. A suggestion replaces the draft only if it repeats every
word of it, and otherwise goes after it.

A local build
runs a fresh axiom audit on the same definitions it gives to Lean's C backend.
The resulting C needs the Lean runtime. The binary receipt identifies its
source and the claims checked locally. It carries no proof of the compiler.

The workflow offers **Run in shell** for a successful binary on the current
revision. Endo checks the manifest and executable digests, gives the program
the terminal, then opens an interactive shell in the build directory. Exiting
the shell restores the workflow. Output stays in the terminal scrollback.

<!-- arch:begin files -->
| File | Layer | Role |
| --- | --- | --- |
| [`spec::artifacts`](../../../src/spec/artifacts.rs) | local | Publish immutable, revision-specific files beside a portable spec |
| [`spec::binding`](../../../src/spec/binding.rs) | core | Links a person confirmed between a phrase and a declaration |
| [`spec::commands`](../../../src/spec/commands.rs) | core | Slash commands of the Agent input in the spec editor |
| [`spec::commit`](../../../src/spec/commit.rs) | core | The order of every write to the history and the spec file, proved atomic |
| [`spec::decision`](../../../src/spec/decision.rs) | core | Rank the phrases worth clarifying, offline |
| [`spec::export`](../../../src/spec/export.rs) | core | Export an executable Lean snapshot after a fresh check of its linked theorems |
| [`spec::impact`](../../../src/spec/impact.rs) | core | Find the intent phrases an edit to Lean may have left behind |
| [`spec`](../../../src/spec/mod.rs) | core | The spec document, and the model and Lean calls that work on it |
| [`spec::native`](../../../src/spec/native.rs) | local | Lower audited Lean definitions to runtime C and optionally link a host executable |
| [`spec::progress`](../../../src/spec/progress.rs) | core | Keep proposed readings of intent separate from the evidence Lean returned |
| [`spec::project`](../../../src/spec/project.rs) | local | Every revision of a spec, in a private SQLite database |
| [`spec::proved`](../../../src/spec/proved.rs) | local | Compile the Rust that a spec proves, and refuse to if it is not the same Rust |
| [`spec::read`](../../../src/spec/read.rs) | core | Decide whether bytes are a spec file worth parsing, proved never to crash |
| [`spec::rebind`](../../../src/spec/rebind.rs) | core | Change what one phrase means, without replacing the file |
| [`spec::recovery`](../../../src/spec/recovery.rs) | core | Recover truncated generations with bounded, independent model requests |
| [`spec::rust`](../../../src/spec/rust.rs) | core | Tie a spec to the Rust file its intent names, and to that file's content |
| [`spec::suggest`](../../../src/spec/suggest.rs) | core | Propose the next line of the intent while it is typed, offline |
| [`spec::terms`](../../../src/spec/terms.rs) | core | A tiny classifier for terms the rules do not know |
| [`spec::view`](../../../src/spec/view.rs) | ui | Edit a spec and browse the selected project’s workflow and conversation |
| [`spec::view::compose`](../../../src/spec/view/compose.rs) | ui | The Agent input of the spec editor: slash commands, their menu and cut and paste |
| [`spec::view::controls`](../../../src/spec/view/controls.rs) | ui | Keys, buttons, tabs and the pane layout |
| [`spec::view::diagram`](../../../src/spec/view/diagram.rs) | ui | Show live stages, recovery actions and formatted obligations over the editor |
| [`spec::view::history`](../../../src/spec/view/history.rs) | ui | The history window: browse revisions without checking them out |
| [`spec::view::history::preview`](../../../src/spec/view/history/preview.rs) | ui | A revision, or its difference from its parent |
| [`spec::view::interpret`](../../../src/spec/view/interpret.rs) | ui | The dialog that changes the binding of a term |
| [`spec::view::panels`](../../../src/spec/view/panels.rs) | ui | Show intent links, suggestions and the next open property in Checks |
| [`spec::view::projects`](../../../src/spec/view/projects.rs) | ui | Start a named draft or return to a project without mixing revision histories |
| [`spec::view::resize`](../../../src/spec/view/resize.rs) | ui | Keep pane proportions separate from transient drag and screen coordinates |
| [`spec::view::transcript`](../../../src/spec/view/transcript.rs) | ui | Browse project conversations and link current checks to source lines |
| [`spec::workflow`](../../../src/spec/workflow.rs) | core | Keep the actual path through a Lean refinement with its revision |
| [`spec::workspace`](../../../src/spec/workspace.rs) | core | Give the agent the editor’s refinement, proof, binding and output actions |
<!-- arch:end files -->

## Calls

Annotated functions, the modules that call them and what they reach. A dashed arrow goes through helpers that are not shown, or leaves the program.

<!-- arch:begin calls -->
```mermaid
flowchart LR
  accounting__append["accounting::append"]:::local
  auth__Gateway__open["auth::Gateway::open"]:::remote
  backend__agents["backend::agents"]:::core
  backend__current["backend::current"]:::core
  backend__find["backend::find"]:::core
  backend__ready["backend::ready"]:::core
  backend__switch["backend::switch"]:::core
  changelog__show["changelog::show"]:::core
  ext_build_shell(["Build shell"]):::external
  ext_cargo(["Cargo"]):::external
  ext_dot_endo(["~/.endo"]):::external
  ext_lean_tools(["Lean toolchain"]):::external
  ext_projects(["Project database"]):::external
  ext_user(["Person"]):::external
  ext_worktree(["Working directory"]):::external
  inference__Model__complete["inference::Model::complete"]:::remote
  inference__label["inference::label"]:::remote
  inference__preferred["inference::preferred"]:::remote
  lean__check["lean::check"]:::core
  lean__environment["lean::environment"]:::core
  lean__local__check["lean::local::check"]:::local
  lean__local__finish["lean::local::finish"]:::local
  lean__local__tool["lean::local::tool"]:::local
  lean__new_failures["lean::new_failures"]:::core
  main["main"]:::entry
  nix__check["nix::check"]:::core
  nix__definition["nix::definition"]:::core
  shell__run["shell::run"]:::local
  spec__Document__declarations["Document::declarations"]:::core
  spec__Document__read["Document::read"]:::core
  spec__Document__save["Document::save"]:::core
  spec__admit["admit"]:::core
  spec__artifacts__Document__publish["artifacts::Document::publish"]:::local
  spec__artifacts__directory["artifacts::directory"]:::local
  spec__ask["ask"]:::core
  spec__binding__Binding__target["binding::Binding::target"]:::core
  spec__binding__Document__apply_inspection["binding::Document::apply_inspection"]:::core
  spec__binding__Document__follow_renames["binding::Document::follow_renames"]:::core
  spec__binding__Document__refresh_links["binding::Document::refresh_links"]:::core
  spec__binding__Document__revise_intent["binding::Document::revise_intent"]:::core
  spec__binding__Document__stale_declarations["binding::Document::stale_declarations"]:::core
  spec__binding__Document__sync["binding::Document::sync"]:::core
  spec__binding__Document__unbound_phrases["binding::Document::unbound_phrases"]:::core
  spec__binding__rebase["binding::rebase"]:::core
  spec__commands__expand["commands::expand"]:::core
  spec__commands__menu["commands::menu"]:::core
  spec__commit__recover["commit::recover"]:::core
  spec__commit__step["commit::step"]:::core
  spec__decision__suggest["decision::suggest"]:::core
  spec__evaluate["evaluate"]:::core
  spec__evaluate_with["evaluate_with"]:::core
  spec__export__run["export::run"]:::core
  spec__impact__failures["impact::failures"]:::core
  spec__impact__outline["impact::outline"]:::core
  spec__impact__review["impact::review"]:::core
  spec__native__Receipt__verified_directory["native::Receipt::verified_directory"]:::local
  spec__native__build["native::build"]:::local
  spec__native__invoke["native::invoke"]:::local
  spec__native__keep["native::keep"]:::local
  spec__native__run["native::run"]:::local
  spec__progress__Document__issues["progress::Document::issues"]:::core
  spec__progress__Document__rows["progress::Document::rows"]:::core
  spec__progress__Progress__block["progress::Progress::block"]:::core
  spec__progress__Progress__record_result["progress::Progress::record_result"]:::core
  spec__project__Project__adopt["project::Project::adopt"]:::local
  spec__project__Project__agree["project::Project::agree"]:::local
  spec__project__Project__amend_typing["project::Project::amend_typing"]:::local
  spec__project__Project__archived["project::Project::archived"]:::local
  spec__project__Project__chat_prompts["project::Project::chat_prompts"]:::local
  spec__project__Project__chat_reply["project::Project::chat_reply"]:::local
  spec__project__Project__checkout["project::Project::checkout"]:::local
  spec__project__Project__discard_blank["project::Project::discard_blank"]:::local
  spec__project__Project__draft["project::Project::draft"]:::local
  spec__project__Project__draft_in["project::Project::draft_in"]:::local
  spec__project__Project__export["project::Project::export"]:::local
  spec__project__Project__graph["project::Project::graph"]:::local
  spec__project__Project__histories["project::Project::histories"]:::local
  spec__project__Project__init["project::Project::init"]:::local
  spec__project__Project__open["project::Project::open"]:::local
  spec__project__Project__open_in["project::Project::open_in"]:::local
  spec__project__Project__perform["project::Project::perform"]:::local
  spec__project__Project__preview["project::Project::preview"]:::local
  spec__project__Project__private["project::Project::private"]:::local
  spec__project__Project__recent["project::Project::recent"]:::local
  spec__project__Project__recent_in["project::Project::recent_in"]:::local
  spec__project__Project__record["project::Project::record"]:::local
  spec__project__Project__remember_view["project::Project::remember_view"]:::local
  spec__project__Project__steps["project::Project::steps"]:::local
  spec__project__Snapshot__last_failure["project::Snapshot::last_failure"]:::local
  spec__prove["prove"]:::core
  spec__proved__build["proved::build"]:::local
  spec__proved__compile["proved::compile"]:::local
  spec__read__check["read::check"]:::core
  spec__read__step["read::step"]:::core
  spec__read_file["read_file"]:::core
  spec__rebind__Target__apply["rebind::Target::apply"]:::core
  spec__rebind__Target__run["rebind::Target::run"]:::core
  spec__recovery__Workers__focused["recovery::Workers::focused"]:::core
  spec__recovery__Workers__run["recovery::Workers::run"]:::core
  spec__recovery__recover["recovery::recover"]:::core
  spec__request["request"]:::core
  spec__run["run"]:::core
  spec__rust__Document__follow_rust["rust::Document::follow_rust"]:::core
  spec__rust__Document__with_rust["rust::Document::with_rust"]:::core
  spec__signed["signed"]:::core
  spec__suggest__Model__fit["suggest::Model::fit"]:::core
  spec__suggest__advise["suggest::advise"]:::core
  spec__suggest__ideas["suggest::ideas"]:::core
  spec__suggest__warm["suggest::warm"]:::core
  spec__sync_file["sync_file"]:::core
  spec__view__Desk__draw["view::Desk::draw"]:::ui
  spec__view__Desk__modal_frame["view::Desk::modal_frame"]:::ui
  spec__view__Desk__restore["view::Desk::restore"]:::ui
  spec__view__Desk__snapshot["view::Desk::snapshot"]:::ui
  spec__view__Work__commit["view::Work::commit"]:::ui
  spec__view__Work__finish["view::Work::finish"]:::ui
  spec__view__Work__launch["view::Work::launch"]:::ui
  spec__view__Work__poll["view::Work::poll"]:::ui
  spec__view__Work__shell["view::Work::shell"]:::ui
  spec__view__ask_agent["view::ask_agent"]:::ui
  spec__view__compose__Desk__compose["view::compose::Desk::compose"]:::ui
  spec__view__compose__Desk__run_command["view::compose::Desk::run_command"]:::ui
  spec__view__diagram__Desk__workflow_key["view::diagram::Desk::workflow_key"]:::ui
  spec__view__diagram__Diagram__draw["view::diagram::Diagram::draw"]:::ui
  spec__view__diagram__Diagram__run_binary["view::diagram::Diagram::run_binary"]:::ui
  spec__view__feedback["view::feedback"]:::ui
  spec__view__history__Desk__graph_event["view::history::Desk::graph_event"]:::ui
  spec__view__history__preview__Preview__load["view::history::preview::Preview::load"]:::ui
  spec__view__interpret__Desk__dialog_event["view::interpret::Desk::dialog_event"]:::ui
  spec__view__open_project["view::open_project"]:::ui
  spec__view__panels__Desk__accept["view::panels::Desk::accept"]:::ui
  spec__view__panels__Desk__bind["view::panels::Desk::bind"]:::ui
  spec__view__panels__Desk__refresh_suggestions["view::panels::Desk::refresh_suggestions"]:::ui
  spec__view__projects__Picker__choose["view::projects::Picker::choose"]:::ui
  spec__view__projects__Picker__new["view::projects::Picker::new"]:::ui
  spec__view__run["view::run"]:::ui
  spec__view__session["view::session"]:::ui
  spec__view__transcript__Desk__transcript["view::transcript::Desk::transcript"]:::ui
  spec__workflow__Document__action["workflow::Document::action"]:::core
  spec__workflow__Workflow__enter["workflow::Workflow::enter"]:::core
  spec__workspace__Workspace__call["workspace::Workspace::call"]:::core
  spec__workspace__Workspace__check["workspace::Workspace::check"]:::core
  spec__workspace__Workspace__link_goal["workspace::Workspace::link_goal"]:::core
  spec__workspace__Workspace__propose["workspace::Workspace::propose"]:::core
  spec__workspace__chat["workspace::chat"]:::core
  spec__workspace__converse["workspace::converse"]:::core
  toolchain__attach_screen["toolchain::attach_screen"]:::local
  toolchain__finish["toolchain::finish"]:::local
  toolchain__progress["toolchain::progress"]:::local
  tui__editor__keymap__Editor__map_key["tui::editor::keymap::Editor::map_key"]:::ui
  tui__editor__keymap__Editor__readline["tui::editor::keymap::Editor::readline"]:::ui
  tui__editor__keymap__Keys__configured["tui::editor::keymap::Keys::configured"]:::ui
  tui__input__agent_rows["tui::input::agent_rows"]:::ui
  tui__screen__menu["tui::screen::menu"]:::ui
  tui__screen__top_bar["tui::screen::top_bar"]:::ui
  tui__setup__Modal__draw["tui::setup::Modal::draw"]:::ui
  tui__setup__Modal__first_run["tui::setup::Modal::first_run"]:::ui
  tui__setup__Modal__input["tui::setup::Modal::input"]:::ui
  tui__setup__Modal__tick["tui::setup::Modal::tick"]:::ui
  tui__theme__follow_system["tui::theme::follow_system"]:::ui
  tui__theme__system_is_light["tui::theme::system_is_light"]:::ui
  update__request["update::request"]:::remote
  update__run["update::run"]:::remote
  main --> spec__run
  spec__Document__declarations --> spec__binding__Binding__target
  spec__Document__read -.-> ext_worktree
  spec__Document__read -.-> spec__admit
  spec__Document__read --> spec__read_file
  spec__Document__save -.-> ext_worktree
  spec__Document__save --> spec__artifacts__Document__publish
  spec__admit --> spec__read__check
  spec__artifacts__Document__publish -.-> ext_worktree
  spec__artifacts__Document__publish --> lean__environment
  spec__artifacts__Document__publish --> spec__Document__declarations
  spec__artifacts__Document__publish --> spec__artifacts__directory
  spec__artifacts__Document__publish --> spec__progress__Document__rows
  spec__artifacts__directory -.-> ext_worktree
  spec__ask --> spec__recovery__recover
  spec__ask --> spec__request
  spec__binding__Document__apply_inspection --> spec__Document__declarations
  spec__binding__Document__apply_inspection --> spec__binding__Binding__target
  spec__binding__Document__apply_inspection --> spec__binding__Document__sync
  spec__binding__Document__follow_renames --> spec__Document__declarations
  spec__binding__Document__refresh_links --> spec__Document__declarations
  spec__binding__Document__refresh_links --> spec__binding__Document__sync
  spec__binding__Document__revise_intent --> spec__binding__Document__sync
  spec__binding__Document__revise_intent --> spec__binding__rebase
  spec__binding__Document__stale_declarations --> spec__Document__declarations
  spec__binding__Document__sync --> spec__Document__declarations
  spec__binding__Document__unbound_phrases --> spec__Document__declarations
  spec__binding__Document__unbound_phrases --> spec__decision__suggest
  spec__commands__menu --> tui__input__agent_rows
  spec__evaluate --> auth__Gateway__open
  spec__evaluate --> backend__ready
  spec__evaluate --> inference__preferred
  spec__evaluate -.-> lean__environment
  spec__evaluate --> spec__evaluate_with
  spec__evaluate -.-> spec__progress__Document__rows
  spec__evaluate_with --> lean__check
  spec__evaluate_with --> lean__environment
  spec__evaluate_with --> spec__Document__declarations
  spec__evaluate_with --> spec__ask
  spec__evaluate_with --> spec__binding__Document__apply_inspection
  spec__evaluate_with --> spec__binding__Document__refresh_links
  spec__evaluate_with --> spec__binding__Document__stale_declarations
  spec__evaluate_with --> spec__binding__Document__sync
  spec__evaluate_with --> spec__binding__Document__unbound_phrases
  spec__evaluate_with --> spec__impact__outline
  spec__evaluate_with -.-> spec__progress__Document__rows
  spec__evaluate_with --> spec__progress__Progress__block
  spec__evaluate_with --> spec__progress__Progress__record_result
  spec__evaluate_with --> spec__prove
  spec__evaluate_with --> spec__rust__Document__follow_rust
  spec__evaluate_with --> spec__rust__Document__with_rust
  spec__export__run --> auth__Gateway__open
  spec__export__run -.-> ext_worktree
  spec__export__run --> lean__check
  spec__export__run --> lean__environment
  spec__export__run -.-> spec__Document__declarations
  spec__export__run -.-> spec__admit
  spec__export__run -.-> spec__progress__Document__rows
  spec__export__run --> spec__read_file
  spec__impact__failures --> spec__Document__declarations
  spec__impact__outline --> spec__Document__declarations
  spec__impact__review --> spec__Document__declarations
  spec__native__Receipt__verified_directory -.-> ext_worktree
  spec__native__build -.-> ext_lean_tools
  spec__native__build -.-> ext_worktree
  spec__native__build -.-> lean__environment
  spec__native__build -.-> spec__Document__declarations
  spec__native__build --> spec__native__invoke
  spec__native__build --> spec__native__keep
  spec__native__build -.-> spec__progress__Document__rows
  spec__native__build --> spec__proved__build
  spec__native__invoke --> backend__current
  spec__native__invoke --> backend__find
  spec__native__invoke -.-> ext_lean_tools
  spec__native__invoke --> lean__local__finish
  spec__native__invoke --> lean__local__tool
  spec__native__keep -.-> ext_worktree
  spec__native__keep -.-> lean__environment
  spec__native__keep --> spec__artifacts__Document__publish
  spec__native__keep --> spec__artifacts__directory
  spec__native__run -.-> ext_worktree
  spec__native__run -.-> spec__admit
  spec__native__run --> spec__binding__Document__sync
  spec__native__run --> spec__native__build
  spec__native__run --> spec__read_file
  spec__progress__Document__issues --> spec__progress__Document__rows
  spec__progress__Document__rows -.-> lean__environment
  spec__progress__Document__rows --> spec__Document__declarations
  spec__progress__Progress__record_result --> lean__environment
  spec__project__Project__adopt -.-> ext_projects
  spec__project__Project__adopt -.-> spec__admit
  spec__project__Project__adopt -.-> spec__binding__Document__sync
  spec__project__Project__adopt --> spec__project__Project__archived
  spec__project__Project__adopt --> spec__project__Project__histories
  spec__project__Project__agree -.-> spec__admit
  spec__project__Project__agree -.-> spec__binding__Document__sync
  spec__project__Project__agree --> spec__commit__recover
  spec__project__Project__agree --> spec__project__Project__perform
  spec__project__Project__amend_typing --> spec__project__Project__perform
  spec__project__Project__archived -.-> ext_worktree
  spec__project__Project__archived -.-> spec__admit
  spec__project__Project__archived -.-> spec__binding__Document__sync
  spec__project__Project__chat_prompts -.-> ext_projects
  spec__project__Project__chat_reply -.-> ext_projects
  spec__project__Project__checkout -.-> ext_projects
  spec__project__Project__checkout --> spec__project__Project__perform
  spec__project__Project__checkout --> spec__project__Project__preview
  spec__project__Project__discard_blank -.-> ext_projects
  spec__project__Project__discard_blank -.-> spec__admit
  spec__project__Project__discard_blank -.-> spec__binding__Document__sync
  spec__project__Project__draft --> spec__project__Project__draft_in
  spec__project__Project__draft_in -.-> ext_projects
  spec__project__Project__draft_in -.-> ext_worktree
  spec__project__Project__draft_in --> spec__project__Project__private
  spec__project__Project__export -.-> ext_worktree
  spec__project__Project__export -.-> spec__admit
  spec__project__Project__export -.-> spec__binding__Document__sync
  spec__project__Project__export --> spec__project__Project__perform
  spec__project__Project__export --> spec__read_file
  spec__project__Project__graph -.-> ext_projects
  spec__project__Project__histories -.-> ext_projects
  spec__project__Project__histories -.-> spec__admit
  spec__project__Project__histories -.-> spec__binding__Document__sync
  spec__project__Project__init -.-> ext_projects
  spec__project__Project__init --> spec__project__Project__agree
  spec__project__Project__open --> spec__project__Project__open_in
  spec__project__Project__open_in -.-> ext_projects
  spec__project__Project__open_in --> spec__project__Project__adopt
  spec__project__Project__open_in --> spec__project__Project__init
  spec__project__Project__open_in --> spec__project__Project__private
  spec__project__Project__perform --> spec__project__Project__steps
  spec__project__Project__preview -.-> ext_projects
  spec__project__Project__preview -.-> spec__binding__Document__sync
  spec__project__Project__private -.-> ext_projects
  spec__project__Project__recent -.-> ext_projects
  spec__project__Project__recent --> spec__project__Project__recent_in
  spec__project__Project__recent_in --> spec__project__Project__archived
  spec__project__Project__recent_in --> spec__project__Project__histories
  spec__project__Project__record --> spec__project__Project__perform
  spec__project__Project__remember_view -.-> ext_projects
  spec__project__Project__steps -.-> ext_projects
  spec__project__Project__steps --> spec__commit__step
  spec__prove --> lean__check
  spec__prove -.-> spec__Document__declarations
  spec__prove --> spec__ask
  spec__prove --> spec__impact__failures
  spec__prove --> spec__progress__Progress__block
  spec__prove --> spec__rust__Document__with_rust
  spec__proved__build -.-> ext_worktree
  spec__proved__build -.-> lean__environment
  spec__proved__build --> lean__local__check
  spec__proved__build -.-> spec__Document__declarations
  spec__proved__build --> spec__native__keep
  spec__proved__build -.-> spec__progress__Document__rows
  spec__proved__build --> spec__proved__compile
  spec__proved__compile -.-> ext_cargo
  spec__proved__compile --> toolchain__finish
  spec__read__check --> spec__read__step
  spec__read_file -.-> ext_worktree
  spec__rebind__Target__apply --> spec__Document__declarations
  spec__rebind__Target__apply --> spec__binding__Binding__target
  spec__rebind__Target__apply --> spec__binding__Document__sync
  spec__rebind__Target__run --> auth__Gateway__open
  spec__rebind__Target__run --> backend__ready
  spec__rebind__Target__run --> inference__preferred
  spec__rebind__Target__run --> lean__check
  spec__rebind__Target__run --> lean__new_failures
  spec__rebind__Target__run --> spec__Document__declarations
  spec__rebind__Target__run --> spec__ask
  spec__rebind__Target__run -.-> spec__impact__review
  spec__rebind__Target__run --> spec__rebind__Target__apply
  spec__recovery__Workers__focused --> spec__recovery__Workers__run
  spec__recovery__Workers__run --> spec__request
  spec__recovery__recover -.-> spec__Document__declarations
  spec__recovery__recover --> spec__recovery__Workers__focused
  spec__recovery__recover --> spec__recovery__Workers__run
  spec__request --> accounting__append
  spec__request --> inference__Model__complete
  spec__request --> nix__check
  spec__request --> nix__definition
  spec__run -.-> ext_user
  spec__run -.-> ext_worktree
  spec__run --> inference__label
  spec__run -.-> lean__environment
  spec__run -.-> spec__Document__declarations
  spec__run -.-> spec__admit
  spec__run -.-> spec__binding__Document__sync
  spec__run --> spec__evaluate
  spec__run --> spec__export__run
  spec__run --> spec__native__run
  spec__run -.-> spec__progress__Document__rows
  spec__run --> spec__sync_file
  spec__run --> spec__view__run
  spec__run -.-> spec__workflow__Document__action
  spec__run --> spec__workflow__Workflow__enter
  spec__rust__Document__follow_rust -.-> ext_worktree
  spec__suggest__advise --> spec__decision__suggest
  spec__suggest__advise --> spec__suggest__ideas
  spec__suggest__ideas -.-> spec__suggest__Model__fit
  spec__suggest__warm -.-> spec__suggest__Model__fit
  spec__sync_file -.-> ext_worktree
  spec__sync_file --> spec__Document__save
  spec__sync_file -.-> spec__admit
  spec__sync_file --> spec__artifacts__Document__publish
  spec__sync_file --> spec__binding__Document__sync
  spec__sync_file --> spec__read_file
  spec__view__Desk__draw -.-> spec__commands__menu
  spec__view__Desk__draw -.-> spec__view__Desk__modal_frame
  spec__view__Desk__draw --> spec__view__panels__Desk__refresh_suggestions
  spec__view__Desk__draw --> spec__view__transcript__Desk__transcript
  spec__view__Desk__draw -.-> tui__screen__menu
  spec__view__Desk__draw --> tui__screen__top_bar
  spec__view__Desk__draw -.-> tui__theme__system_is_light
  spec__view__Desk__modal_frame -.-> tui__theme__system_is_light
  spec__view__Desk__restore -.-> lean__environment
  spec__view__Desk__snapshot -.-> spec__binding__Document__sync
  spec__view__Work__commit -.-> lean__environment
  spec__view__Work__commit -.-> spec__Document__declarations
  spec__view__Work__commit --> spec__artifacts__Document__publish
  spec__view__Work__commit -.-> spec__binding__Document__sync
  spec__view__Work__commit --> spec__project__Project__graph
  spec__view__Work__commit --> spec__project__Project__record
  spec__view__Work__commit --> spec__view__Desk__restore
  spec__view__Work__commit --> spec__view__Work__finish
  spec__view__Work__commit -.-> spec__workflow__Workflow__enter
  spec__view__Work__finish -.-> lean__environment
  spec__view__Work__finish -.-> spec__binding__Document__sync
  spec__view__Work__finish -.-> spec__progress__Document__rows
  spec__view__Work__finish --> spec__signed
  spec__view__Work__launch --> backend__current
  spec__view__Work__launch --> shell__run
  spec__view__Work__launch --> spec__evaluate
  spec__view__Work__launch --> spec__native__build
  spec__view__Work__launch --> spec__project__Snapshot__last_failure
  spec__view__Work__launch --> spec__rebind__Target__run
  spec__view__Work__launch --> spec__workspace__chat
  spec__view__Work__launch --> update__run
  spec__view__Work__shell --> spec__view__Work__launch
  spec__view__ask_agent --> spec__project__Project__record
  spec__view__ask_agent --> spec__view__Desk__snapshot
  spec__view__ask_agent -.-> spec__view__Work__launch
  spec__view__compose__Desk__compose -.-> backend__agents
  spec__view__compose__Desk__compose -.-> spec__commands__menu
  spec__view__compose__Desk__compose --> spec__view__compose__Desk__run_command
  spec__view__compose__Desk__compose --> tui__editor__keymap__Editor__map_key
  spec__view__compose__Desk__compose --> tui__editor__keymap__Editor__readline
  spec__view__compose__Desk__run_command --> backend__switch
  spec__view__compose__Desk__run_command --> changelog__show
  spec__view__compose__Desk__run_command --> spec__commands__expand
  spec__view__compose__Desk__run_command --> spec__project__Snapshot__last_failure
  spec__view__compose__Desk__run_command --> update__request
  spec__view__diagram__Desk__workflow_key --> spec__workflow__Document__action
  spec__view__diagram__Diagram__draw -.-> lean__environment
  spec__view__diagram__Diagram__draw --> spec__progress__Document__rows
  spec__view__diagram__Diagram__draw --> spec__workflow__Document__action
  spec__view__diagram__Diagram__draw -.-> tui__theme__system_is_light
  spec__view__diagram__Diagram__run_binary -.-> ext_build_shell
  spec__view__diagram__Diagram__run_binary -.-> lean__environment
  spec__view__diagram__Diagram__run_binary --> spec__native__Receipt__verified_directory
  spec__view__feedback -.-> ext_dot_endo
  spec__view__feedback -.-> spec__binding__Document__sync
  spec__view__history__preview__Preview__load --> spec__project__Project__preview
  spec__view__history__preview__Preview__load -.-> tui__theme__system_is_light
  spec__view__interpret__Desk__dialog_event --> tui__editor__keymap__Editor__map_key
  spec__view__interpret__Desk__dialog_event --> tui__editor__keymap__Editor__readline
  spec__view__open_project -.-> lean__environment
  spec__view__open_project --> spec__binding__Document__sync
  spec__view__open_project -.-> spec__project__Project__chat_prompts
  spec__view__open_project --> spec__project__Project__checkout
  spec__view__open_project --> spec__project__Project__open
  spec__view__open_project --> spec__view__Desk__restore
  spec__view__open_project --> spec__view__Desk__snapshot
  spec__view__open_project -.-> tui__editor__keymap__Keys__configured
  spec__view__panels__Desk__accept -.-> spec__binding__Document__sync
  spec__view__panels__Desk__bind --> spec__binding__Binding__target
  spec__view__panels__Desk__refresh_suggestions -.-> spec__binding__Document__sync
  spec__view__panels__Desk__refresh_suggestions --> spec__impact__failures
  spec__view__panels__Desk__refresh_suggestions --> spec__progress__Document__issues
  spec__view__panels__Desk__refresh_suggestions --> spec__project__Snapshot__last_failure
  spec__view__panels__Desk__refresh_suggestions --> spec__suggest__advise
  spec__view__projects__Picker__choose -.-> ext_worktree
  spec__view__projects__Picker__new -.-> ext_worktree
  spec__view__projects__Picker__new --> spec__project__Project__recent
  spec__view__run --> spec__Document__read
  spec__view__run --> spec__view__session
  spec__view__run --> toolchain__attach_screen
  spec__view__run --> tui__theme__follow_system
  spec__view__session -.-> ext_user
  spec__view__session --> inference__label
  spec__view__session -.-> lean__environment
  spec__view__session --> spec__Document__read
  spec__view__session --> spec__binding__Document__revise_intent
  spec__view__session --> spec__project__Project__amend_typing
  spec__view__session -.-> spec__project__Project__chat_prompts
  spec__view__session -.-> spec__project__Project__chat_reply
  spec__view__session --> spec__project__Project__discard_blank
  spec__view__session --> spec__project__Project__draft
  spec__view__session --> spec__project__Project__remember_view
  spec__view__session --> spec__signed
  spec__view__session --> spec__suggest__warm
  spec__view__session -.-> spec__view__Desk__modal_frame
  spec__view__session --> spec__view__Work__commit
  spec__view__session --> spec__view__Work__launch
  spec__view__session --> spec__view__Work__poll
  spec__view__session --> spec__view__Work__shell
  spec__view__session --> spec__view__ask_agent
  spec__view__session --> spec__view__diagram__Desk__workflow_key
  spec__view__session -.-> spec__view__diagram__Diagram__draw
  spec__view__session --> spec__view__diagram__Diagram__run_binary
  spec__view__session --> spec__view__feedback
  spec__view__session --> spec__view__history__Desk__graph_event
  spec__view__session -.-> spec__view__history__preview__Preview__load
  spec__view__session --> spec__view__interpret__Desk__dialog_event
  spec__view__session --> spec__view__open_project
  spec__view__session --> spec__view__projects__Picker__choose
  spec__view__session --> spec__view__projects__Picker__new
  spec__view__session -.-> spec__workflow__Document__action
  spec__view__session --> toolchain__progress
  spec__view__session -.-> tui__editor__keymap__Editor__map_key
  spec__view__session -.-> tui__editor__keymap__Keys__configured
  spec__view__session --> tui__setup__Modal__draw
  spec__view__session --> tui__setup__Modal__first_run
  spec__view__session --> tui__setup__Modal__input
  spec__view__session --> tui__setup__Modal__tick
  spec__view__session -.-> tui__theme__system_is_light
  spec__view__transcript__Desk__transcript -.-> lean__environment
  spec__view__transcript__Desk__transcript -.-> spec__binding__Document__sync
  spec__view__transcript__Desk__transcript -.-> spec__progress__Document__rows
  spec__view__transcript__Desk__transcript -.-> tui__theme__system_is_light
  spec__workflow__Document__action -.-> lean__environment
  spec__workflow__Document__action -.-> spec__Document__declarations
  spec__workflow__Document__action --> spec__progress__Document__rows
  spec__workspace__Workspace__call --> lean__check
  spec__workspace__Workspace__call -.-> lean__environment
  spec__workspace__Workspace__call --> nix__check
  spec__workspace__Workspace__call -.-> spec__Document__declarations
  spec__workspace__Workspace__call -.-> spec__binding__Binding__target
  spec__workspace__Workspace__call -.-> spec__binding__Document__follow_renames
  spec__workspace__Workspace__call -.-> spec__binding__Document__revise_intent
  spec__workspace__Workspace__call -.-> spec__binding__Document__sync
  spec__workspace__Workspace__call --> spec__evaluate_with
  spec__workspace__Workspace__call -.-> spec__impact__review
  spec__workspace__Workspace__call --> spec__native__build
  spec__workspace__Workspace__call --> spec__progress__Document__rows
  spec__workspace__Workspace__call -.-> spec__workflow__Document__action
  spec__workspace__Workspace__call --> spec__workflow__Workflow__enter
  spec__workspace__Workspace__call --> spec__workspace__Workspace__check
  spec__workspace__Workspace__call --> spec__workspace__Workspace__link_goal
  spec__workspace__Workspace__call --> spec__workspace__Workspace__propose
  spec__workspace__Workspace__check --> lean__check
  spec__workspace__Workspace__check -.-> lean__environment
  spec__workspace__Workspace__check --> lean__new_failures
  spec__workspace__Workspace__check -.-> spec__binding__Document__sync
  spec__workspace__Workspace__check --> spec__impact__failures
  spec__workspace__Workspace__check --> spec__progress__Progress__record_result
  spec__workspace__Workspace__check --> spec__workflow__Workflow__enter
  spec__workspace__Workspace__link_goal --> spec__Document__declarations
  spec__workspace__Workspace__link_goal -.-> spec__binding__Binding__target
  spec__workspace__Workspace__link_goal -.-> spec__binding__Document__sync
  spec__workspace__Workspace__link_goal --> spec__progress__Document__rows
  spec__workspace__chat --> auth__Gateway__open
  spec__workspace__chat --> backend__ready
  spec__workspace__chat --> inference__preferred
  spec__workspace__chat --> spec__workspace__converse
  spec__workspace__converse --> accounting__append
  spec__workspace__converse --> inference__Model__complete
  spec__workspace__converse -.-> lean__environment
  spec__workspace__converse -.-> nix__definition
  spec__workspace__converse -.-> spec__Document__declarations
  spec__workspace__converse --> spec__binding__Document__sync
  spec__workspace__converse --> spec__commands__expand
  spec__workspace__converse --> spec__impact__failures
  spec__workspace__converse --> spec__impact__outline
  spec__workspace__converse --> spec__impact__review
  spec__workspace__converse --> spec__progress__Document__rows
  spec__workspace__converse --> spec__rust__Document__with_rust
  spec__workspace__converse --> spec__signed
  spec__workspace__converse -.-> spec__workflow__Document__action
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
| [`spec::artifacts::directory`](../../../src/spec/artifacts.rs) | Keep generated files inside a private directory beside the selected spec |
| [`spec::artifacts::Document::publish`](../../../src/spec/artifacts.rs) | Publish source, obligations and evidence together before saving their spec |
| [`spec::binding::Origin`](../../../src/spec/binding.rs) | An exact quote, its position and its declaration |
| [`spec::binding::Binding::target`](../../../src/spec/binding.rs) | The declaration it points at, unless that is ambiguous or stale |
| [`spec::binding::Document::unbound_phrases`](../../../src/spec/binding.rs) | Find uncovered requirements and suggested terms even when every prior link survives |
| [`spec::binding::Document::apply_inspection`](../../../src/spec/binding.rs) | Bind existing definitions or append new ones without editing the original program |
| [`spec::binding::Document::follow_renames`](../../../src/spec/binding.rs) | Keep links and goals attached when only a declaration's name changed |
| [`spec::binding::Document::revise_intent`](../../../src/spec/binding.rs) | Invalidate the old verdict without relabelling the Lean as a new requirement |
| [`spec::binding::Document::sync`](../../../src/spec/binding.rs) | Rebuild derived links and remember formerly linked names until intent review |
| [`spec::binding::Document::stale_declarations`](../../../src/spec/binding.rs) | Limit regeneration to declarations that lost their last intact intent link |
| [`spec::binding::Document::refresh_links`](../../../src/spec/binding.rs) | Splice validated replacements at their original lines and retain shared declarations |
| [`spec::binding::rebase`](../../../src/spec/binding.rs) | Move bindings with an edit, and flag the ones it touched |
| [`spec::commands::COMMANDS`](../../../src/spec/commands.rs) | The commands, in the order of the menu |
| [`spec::commands::expand`](../../../src/spec/commands.rs) | The question an agent command stands for. Words after the command narrow it |
| [`spec::commands::menu`](../../../src/spec/commands.rs) | Rows of the completion menu for what is typed |
| [`spec::commit::step`](../../../src/spec/commit.rs) | The nth write of an operation |
| [`spec::commit::recover`](../../../src/spec/commit.rs) | Finish or forget an interrupted save, or take in an outside edit |
| [`spec::decision::suggest`](../../../src/spec/decision.rs) | Up to twelve open terms, most important first |
| [`spec::export::run`](../../../src/spec/export.rs) | Recheck the exact source and audit assumptions before creating a new Lean file |
| [`spec::impact::outline`](../../../src/spec/impact.rs) | Index declarations with their phrases and dependencies, for the model |
| [`spec::impact::failures`](../../../src/spec/impact.rs) | Tie each Lean failure to its declaration, its source line and the phrases it serves |
| [`spec::impact::review`](../../../src/spec/impact.rs) | Compare two documents, and list linked phrases to review |
| [`spec::signed`](../../../src/spec/mod.rs) | Sign a reply in the transcript, so that a mixed conversation stays readable |
| [`spec::Document`](../../../src/spec/mod.rs) | Intent, Lean, workflow and the evidence for this revision |
| [`spec::read_file`](../../../src/spec/mod.rs) | Read no more of a spec file than the reader will accept |
| [`spec::admit`](../../../src/spec/mod.rs) | Refuse bytes that are not one JSON value of bounded size and depth |
| [`spec::Decl`](../../../src/spec/mod.rs) | A top-level Lean declaration and the phrases it is linked to |
| [`spec::Document::declarations`](../../../src/spec/mod.rs) | Index the Lean source and resolve links into the intent |
| [`spec::Document::read`](../../../src/spec/mod.rs) | Load the saved file or the starting state of an unexported draft |
| [`spec::Document::save`](../../../src/spec/mod.rs) | Replace the spec JSON atomically |
| [`spec::ask`](../../../src/spec/mod.rs) | Split only requests that ended at the model output limit |
| [`spec::request`](../../../src/spec/mod.rs) | Account for every model call and restrict auxiliary checks to the original request |
| [`spec::Outcome`](../../../src/spec/mod.rs) | A checked candidate and what each claim came to |
| [`spec::evaluate`](../../../src/spec/mod.rs) | Advance one open property or check the current Lean without generation |
| [`spec::evaluate_with`](../../../src/spec/mod.rs) | Share the refinement and checking pipeline between agent tools and the editor |
| [`spec::prove`](../../../src/spec/mod.rs) | Check a new proof, and give its failures back to the model that wrote it |
| [`spec::sync_file`](../../../src/spec/mod.rs) | Write current links into a spec file without opening the editor |
| [`spec::run`](../../../src/spec/mod.rs) | Open, refine, synchronize, build or export the same revisioned document |
| [`spec::native::Receipt`](../../../src/spec/native.rs) | Connect a build directory to the declarations Lean audited |
| [`spec::native::Receipt::verified_directory`](../../../src/spec/native.rs) | Check the saved manifest and executable against the selected revision before launch |
| [`spec::native::invoke`](../../../src/spec/native.rs) | Bound the local compiler job and keep failures visible |
| [`spec::native::build`](../../../src/spec/native.rs) | Check a reviewed snapshot, lower it to C and record the source and output digests |
| [`spec::native::keep`](../../../src/spec/native.rs) | Store a build in its own directory with a manifest of what it was made from |
| [`spec::native::run`](../../../src/spec/native.rs) | Compile the saved revision and report any concurrent edits |
| [`spec::progress::Goal`](../../../src/spec/progress.rs) | One exact phrase and either a proposed theorem or a question for the author |
| [`spec::progress::Remedy`](../../../src/spec/progress.rs) | What would unblock a property: wordings that can be proved, and the Lean line that shows why |
| [`spec::progress::Issue`](../../../src/spec/progress.rs) | A phrase that needs the author: a question to answer or a property that cannot be proved |
| [`spec::progress::Progress::block`](../../../src/spec/progress.rs) | Keep the reason a property is blocked, and only the wordings and evidence that fit this draft |
| [`spec::progress::Progress::record_result`](../../../src/spec/progress.rs) | A worker memory stop belongs to this source and environment and carries no verdict |
| [`spec::progress::Document::issues`](../../../src/spec/progress.rs) | Place every blocker and open question on its phrase, blockers first |
| [`spec::progress::Document::rows`](../../../src/spec/progress.rs) | Match an obligation to one named theorem and its exact intent link |
| [`spec::project::PaneSizes`](../../../src/spec/project.rs) | Pane proportions survive terminal resizes without storing screen coordinates |
| [`spec::project::ViewState`](../../../src/spec/project.rs) | The last layout used to view a revision |
| [`spec::project::Snapshot`](../../../src/spec/project.rs) | The whole editor state at one revision |
| [`spec::project::Snapshot::last_failure`](../../../src/spec/project.rs) | The last Lean failure in the transcript, unless a later check passed |
| [`spec::project::Project`](../../../src/spec/project.rs) | A revision tree and its head |
| [`spec::project::Project::recent`](../../../src/spec/project.rs) | List recently edited paths without checking out any revisions |
| [`spec::project::Project::recent_in`](../../../src/spec/project.rs) | Hide a project while its saved spec file is missing, and keep its history |
| [`spec::project::Project::histories`](../../../src/spec/project.rs) | The spec path and last export of every history, ignoring unrelated, unreadable or blank ones |
| [`spec::project::Project::archived`](../../../src/spec/project.rs) | Tell a missing spec from a draft that was never saved, whose export is still blank |
| [`spec::project::Project::adopt`](../../../src/spec/project.rs) | Let a moved spec keep its history, recognized by the content of its last export |
| [`spec::project::Project::draft`](../../../src/spec/project.rs) | Claim an unused name for a new draft, so that it never opens another project's history |
| [`spec::project::Project::draft_in`](../../../src/spec/project.rs) | Take the first name with neither a file nor a history, even when two windows ask at once |
| [`spec::project::Project::discard_blank`](../../../src/spec/project.rs) | Forget a draft that was closed before anything was written in it |
| [`spec::project::Project::open`](../../../src/spec/project.rs) | Find the database for a path |
| [`spec::project::Project::private`](../../../src/spec/project.rs) | Create the folder, and say how to open a file in it that only its owner can read |
| [`spec::project::Project::open_in`](../../../src/spec/project.rs) | Create the private folder and file, and open them |
| [`spec::project::Project::init`](../../../src/spec/project.rs) | Resume the head, or record an edit made outside Endo |
| [`spec::project::Project::agree`](../../../src/spec/project.rs) | Bring the history and the spec file back into agreement |
| [`spec::project::Project::perform`](../../../src/spec/project.rs) | Run one operation, and roll it back if a step fails |
| [`spec::project::Project::steps`](../../../src/spec/project.rs) | Carry out the steps of an operation, in the order that is proved atomic |
| [`spec::project::Project::export`](../../../src/spec/project.rs) | Save the document to the spec file and note that it was saved |
| [`spec::project::Project::record`](../../../src/spec/project.rs) | Add a child revision, and perhaps move the head to it |
| [`spec::project::Project::amend_typing`](../../../src/spec/project.rs) | Fold a burst of typing into one revision |
| [`spec::project::Project::remember_view`](../../../src/spec/project.rs) | Remember navigation without rewriting the document or adding an undo step |
| [`spec::project::Project::chat_prompts`](../../../src/spec/project.rs) | Read submitted prompts across this project's branches in submission order |
| [`spec::project::Project::chat_reply`](../../../src/spec/project.rs) | Read a submitted question's reply without checking out its branch |
| [`spec::project::Project::preview`](../../../src/spec/project.rs) | Overlay the last view on the layout captured when the revision was created |
| [`spec::project::Project::checkout`](../../../src/spec/project.rs) | Move the head. No branch is ever deleted |
| [`spec::project::Project::graph`](../../../src/spec/project.rs) | The revision tree as text |
| [`spec::proved::compile`](../../../src/spec/proved.rs) | Build the package in release mode and find the program that contains the file |
| [`spec::proved::build`](../../../src/spec/proved.rs) | Translate afresh, audit the theorems, then compile the same bytes and record every digest |
| [`spec::read::step`](../../../src/spec/read.rs) | Take one byte of a JSON value |
| [`spec::read::check`](../../../src/spec/read.rs) | Judge a whole file before anything else reads it |
| [`spec::rebind::Target`](../../../src/spec/rebind.rs) | One linked occurrence of a phrase |
| [`spec::rebind::Target::apply`](../../../src/spec/rebind.rs) | Accept `LINK n` or one safe declaration with the same name |
| [`spec::rebind::Target::run`](../../../src/spec/rebind.rs) | Ask for the change, and keep it only if Lean gets no worse |
| [`spec::recovery::Workers::run`](../../../src/spec/recovery.rs) | Give one fresh worker only its instructions and explicit task data |
| [`spec::recovery::Workers::focused`](../../../src/spec/recovery.rs) | Separate strategy from generation when the remaining task cannot be divided |
| [`spec::recovery::recover`](../../../src/spec/recovery.rs) | Bisect only failed batches and pass a complete merged reply through the normal validators |
| [`spec::rust::Document::with_rust`](../../../src/spec/rust.rs) | What the model needs to write about the Rust: its source and its translation |
| [`spec::rust::Document::follow_rust`](../../../src/spec/rust.rs) | Translate the Rust a spec is about, and write its digest into the Lean |
| [`spec::suggest::Topic`](../../../src/spec/suggest.rs) | One topic: how an author might phrase it, a first sentence and requirements worth proving |
| [`spec::suggest::Proposal`](../../../src/spec/suggest.rs) | A wording the agent offers and does not apply. The author accepts or drops it |
| [`spec::suggest::Act`](../../../src/spec/suggest.rs) | What picking a suggestion does |
| [`spec::suggest::Tree`](../../../src/spec/suggest.rs) | Where a row stands in the tree of suggestions |
| [`spec::suggest::Advice`](../../../src/spec/suggest.rs) | One row of the suggestions box |
| [`spec::suggest::Model::fit`](../../../src/spec/suggest.rs) | Fit a softmax over the topics by gradient descent, in milliseconds |
| [`spec::suggest::warm`](../../../src/spec/suggest.rs) | Train before the first key, off the drawing thread |
| [`spec::suggest::ideas`](../../../src/spec/suggest.rs) | Rank sentences that fit the draft at the cursor, then requirements the intent does not state yet |
| [`spec::suggest::advise`](../../../src/spec/suggest.rs) | Everything that could move the spec forward, most urgent first |
| [`spec::view::Desk`](../../../src/spec/view.rs) | Intent, Lean, Agent and the revision’s verification workflow |
| [`spec::view::Desk::snapshot`](../../../src/spec/view.rs) | Capture the document and current pane layout as a revision |
| [`spec::view::Desk::restore`](../../../src/spec/view.rs) | Restore the selected revision and its panes, inferring the tab for older histories |
| [`spec::view::Desk::modal_frame`](../../../src/spec/view.rs) | Dim the editor and reserve the same inset frame and button row for history and workflow |
| [`spec::view::Desk::draw`](../../../src/spec/view.rs) | Lay out and paint one frame |
| [`spec::view::feedback`](../../../src/spec/view.rs) | Save a local training record |
| [`spec::view::run`](../../../src/spec/view.rs) | Take over the terminal, and give it back on any exit |
| [`spec::view::Work`](../../../src/spec/view.rs) | One background job and the revision it started from |
| [`spec::view::Work::shell`](../../../src/spec/view.rs) | Run an explicit chat command in the selected spec directory without calling the model |
| [`spec::view::Work::launch`](../../../src/spec/view.rs) | Dispatch local shell jobs and remote work on the submitting revision |
| [`spec::view::Work::poll`](../../../src/spec/view.rs) | Drain a job's channel without waiting |
| [`spec::view::Work::commit`](../../../src/spec/view.rs) | Record a result, on a side branch if the person moved on |
| [`spec::view::Work::finish`](../../../src/spec/view.rs) | Preserve shell output as transcript data and apply other results to their snapshots |
| [`spec::view::open_project`](../../../src/spec/view.rs) | Start each project with its own editors, history, evidence and agent context |
| [`spec::view::ask_agent`](../../../src/spec/view.rs) | Put a question in the history, then start the agent on that revision |
| [`spec::view::session`](../../../src/spec/view.rs) | The event loop: draw, poll jobs, apply one event, record the edit |
| [`spec::view::compose::Desk::compose`](../../../src/spec/view/compose.rs) | Use a key in the Agent input before the editor's own shortcuts see it |
| [`spec::view::compose::Desk::run_command`](../../../src/spec/view/compose.rs) | Run a command the editor can do alone. Questions for the agent pass through |
| [`spec::view::controls::Desk::input`](../../../src/spec/view/controls.rs) | Share refinement and navigation actions between keyboard and mouse |
| [`spec::view::diagram::Diagram::run_binary`](../../../src/spec/view/diagram.rs) | Lend the terminal to the built app and an interactive shell until the user exits |
| [`spec::view::diagram::Diagram::draw`](../../../src/spec/view/diagram.rs) | Keep the active operation visible while scrolling evidence in the workflow modal |
| [`spec::view::diagram::Desk::workflow_key`](../../../src/spec/view/diagram.rs) | Follow the suggested transition or select another operation without leaving the workflow |
| [`spec::view::history::Desk::graph_event`](../../../src/spec/view/history.rs) | Move through the tree, and return a revision to restore |
| [`spec::view::history::preview::Preview::load`](../../../src/spec/view/history/preview.rs) | Show the saved pane layout beside the verdict and compare revisions |
| [`spec::view::interpret::Desk::dialog_event`](../../../src/spec/view/interpret.rs) | Edit the new interpretation, and return it on Enter |
| [`spec::view::panels::Desk::refresh_suggestions`](../../../src/spec/view/panels.rs) | Work out what to suggest for the text on screen |
| [`spec::view::panels::Desk::toggle_branch`](../../../src/spec/view/panels.rs) | Fold or unfold the wordings under a phrase, and go to the phrase |
| [`spec::view::panels::Desk::show_issue`](../../../src/spec/view/panels.rs) | Go from the status or a Lean note to the phrase and its wordings |
| [`spec::view::panels::Desk::accept`](../../../src/spec/view/panels.rs) | Write a suggestion into the intent. The session records it as one revision |
| [`spec::view::panels::Desk::bind`](../../../src/spec/view/panels.rs) | Link the selected phrase to the declaration under the cursor |
| [`spec::view::projects::Picker::new`](../../../src/spec/view/projects.rs) | Offer a new spec next to the active one and previously edited projects |
| [`spec::view::projects::Picker::choose`](../../../src/spec/view/projects.rs) | Prevent a new name from replacing a file or reopening a draft by accident |
| [`spec::view::transcript::Conversation`](../../../src/spec/view/transcript.rs) | Browse saved questions across branches without adding them to the current model context |
| [`spec::view::transcript::Desk::transcript`](../../../src/spec/view/transcript.rs) | Draw the log, with clickable diagnostics |
| [`spec::workflow::Stage`](../../../src/spec/workflow.rs) | Operations reported by the worker independently of transcript wording |
| [`spec::workflow::Workflow::enter`](../../../src/spec/workflow.rs) | Record stages as the worker enters them and collapse repeated subset checks |
| [`spec::workflow::Action`](../../../src/spec/workflow.rs) | Select the next action from current obligations independently of the last job |
| [`spec::workflow::Document::action`](../../../src/spec/workflow.rs) | Return to the first unmet prerequisite and offer a pending output only after recovery |
| [`spec::workspace::Question`](../../../src/spec/workspace.rs) | A question with everything in the editor that bears on it |
| [`spec::workspace::Workspace`](../../../src/spec/workspace.rs) | The working copy, and the document the turn began with |
| [`spec::workspace::Workspace::propose`](../../../src/spec/workspace.rs) | Keep an offered wording for the author, who decides in the suggestions box |
| [`spec::workspace::Workspace::link_goal`](../../../src/spec/workspace.rs) | Connect a proposal to one existing theorem without changing its statement |
| [`spec::workspace::Workspace::check`](../../../src/spec/workspace.rs) | Record only a whole-file Lean check as evidence on this draft |
| [`spec::workspace::Workspace::call`](../../../src/spec/workspace.rs) | Run one tool call on the working copy |
| [`spec::workspace::chat`](../../../src/spec/workspace.rs) | Answer a chat message, editing the document if asked |
| [`spec::workspace::converse`](../../../src/spec/workspace.rs) | The tool loop: up to 24 rounds that change only the working copy |
<!-- arch:end items -->
