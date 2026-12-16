# Revisions: open, edit, undo and save

F1 lists projects by history modification time. A new name selects a sibling
spec path. Switching loads a fresh desk from that path's history. Pending jobs
and unsent messages stay with the current project until resolved.

The database keeps every revision, including unsaved ones. The JSON file is an export of the selected one, and Endo notices when something else changes it.

`commit::step` decides the order of every write below, and `commit::recover` decides how opening a project repairs an interrupted save. `proofs/` proves that stopping anywhere leaves the old state or the new one. The [spec format](../../spec-format.md) lists the theorems and what they assume.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant spec__view as spec::view
  participant spec__project as spec::project
  participant ext_projects as Project database
  participant spec as spec
  participant ext_worktree as Working directory
  %% spec::view::open_project
  spec__view->>spec__project: open(path, document)
  %% spec::project::Project::agree
  spec__project->>ext_projects: compare the file with the last export
  Note over ext_projects: An interrupted save is finished or forgotten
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
  %% spec::view::session
  spec__view->>spec__project: export(document, path)
  %% spec::project::Project::steps
  spec__project->>ext_projects: note the document about to be written
  %% spec::Document::save
  spec->>ext_worktree: replace the JSON file
  %% spec::project::Project::steps
  spec__project->>ext_projects: note that it was written
  end
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | `spec::view` → `spec::project`: open(path, document) | [`spec::view::open_project`](../../../src/spec/view.rs) |
| 2 | `spec::project` → Project database: compare the file with the last export | [`spec::project::Project::agree`](../../../src/spec/project.rs) |
| 3 | `spec::view` → `spec::project`: record, or amend_typing within 750 ms | [`spec::view::session`](../../../src/spec/view.rs) |
| 4 | `spec::view` → `spec::project`: checkout(revision) | [`spec::view::session`](../../../src/spec/view.rs) |
| 5 | `spec::project` → Project database: move the head, and keep every branch | [`spec::project::Project::checkout`](../../../src/spec/project.rs) |
| 6 | `spec::view` → `spec::project`: export(document, path) | [`spec::view::session`](../../../src/spec/view.rs) |
| 7 | `spec::project` → Project database: note the document about to be written | [`spec::project::Project::steps`](../../../src/spec/project.rs) |
| 8 | `spec` → Working directory: replace the JSON file | [`spec::Document::save`](../../../src/spec/mod.rs) |
| 9 | `spec::project` → Project database: note that it was written | [`spec::project::Project::steps`](../../../src/spec/project.rs) |
<!-- arch:end steps -->
