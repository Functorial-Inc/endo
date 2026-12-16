# Revisions: open, edit, undo and save

The database keeps every revision, including unsaved ones. The JSON file is an export of the selected one, and Endo notices when something else changes it.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant spec__view as spec::view
  participant spec__project as spec::project
  participant ext_projects as Project database
  participant spec as spec
  participant ext_worktree as Working directory
  %% spec::view::session
  spec__view->>spec__project: open(path, document)
  %% spec::project::Project::init
  spec__project->>ext_projects: compare the file with the last export
  Note over ext_projects: A file changed outside Endo becomes a new revision
  loop each edit
  %% spec::view::session
  spec__view->>spec__project: record, or amend_typing within 750 ms
  end
  opt Ctrl+Z, Ctrl+Y or a pick in Ctrl+O
  %% spec::view::session
  spec__view->>spec__project: checkout(revision)
  %% spec::project::Project::checkout
  spec__project->>ext_projects: move the head, and keep every branch
  end
  opt Ctrl+S
  %% spec::Document::save
  spec->>ext_worktree: replace the JSON file
  %% spec::view::session
  spec__view->>spec__project: remember what was exported
  end
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `spec::view` → `spec::project`: open(path, document) | [`spec::view::session`](../../../src/spec/view.rs) |
| 2 | `spec::project` → Project database: compare the file with the last export | [`spec::project::Project::init`](../../../src/spec/project.rs) |
| 3 | `spec::view` → `spec::project`: record, or amend_typing within 750 ms | [`spec::view::session`](../../../src/spec/view.rs) |
| 4 | `spec::view` → `spec::project`: checkout(revision) | [`spec::view::session`](../../../src/spec/view.rs) |
| 5 | `spec::project` → Project database: move the head, and keep every branch | [`spec::project::Project::checkout`](../../../src/spec/project.rs) |
| 6 | `spec` → Working directory: replace the JSON file | [`spec::Document::save`](../../../src/spec/mod.rs) |
| 7 | `spec::view` → `spec::project`: remember what was exported | [`spec::view::session`](../../../src/spec/view.rs) |
<!-- arch:end steps -->
