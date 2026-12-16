# Asking Ergo to change the spec

Ergo edits a working copy through tools. The editor receives the final document as one revision, so one undo restores the previous draft. Files produced by a requested local build remain beside the spec. `spec::impact::review` compares the copy with the original and names links that may need another look.

The agent can inspect the same recovery action as Ctrl+V, revisit the intent,
refine one proposal, bind a matching lemma and request a local output.
Linking checks the file again. The author still reviews whether the theorem
states the proposed property.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant ext_user as Person
  participant spec__view as spec::view
  participant spec__project as spec::project
  participant spec__workspace as spec::workspace
  participant inference as inference
  participant spec as spec
  participant spec__native as spec::native
  participant lean as lean
  participant nix as nix
  %% spec::view::session
  ext_user->>spec__view: Ctrl+J, a message, Enter
  %% spec::view::session
  spec__view->>spec__project: record the question
  %% spec::view::Work::launch
  spec__view->>spec__workspace: chat in a task, on a snapshot
  loop until Ergo answers without tools, at most 24 tool rounds
  %% spec::workspace::converse
  spec__workspace->>inference: the document, its outline and the conversation
  %% spec::workspace::converse
  inference-->>spec__workspace: text, or tool calls
  alt inspect or advance the workflow
  %% spec::workspace::Workspace::call
  spec__workspace->>spec: inspect, refine or revisit the working copy
  else local output requested
  %% spec::workspace::Workspace::call
  spec__workspace->>spec__native: audit and lower or build
  else lean_edit, lean_check or workflow_link
  %% spec::workspace::Workspace::check
  spec__workspace->>lean: check the whole working copy
  else intent_edit or intent_link
  %% spec::workspace::Workspace::call
  spec__workspace->>spec__workspace: change the copy, and list links to review
  else nix_check
  %% spec::workspace::Workspace::call
  spec__workspace->>nix: check(tool, code)
  end
  end
  %% spec::workspace::converse
  spec__workspace-->>spec__view: Answer with text, document, verdict and links to review
  %% spec::view::Work::commit
  spec__view->>spec__project: record every edit as one revision
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | Person → `spec::view`: Ctrl+J, a message, Enter | [`spec::view::session`](../../../src/spec/view.rs) |
| 2 | `spec::view` → `spec::project`: record the question | [`spec::view::session`](../../../src/spec/view.rs) |
| 3 | `spec::view` → `spec::workspace`: chat in a task, on a snapshot | [`spec::view::Work::launch`](../../../src/spec/view.rs) |
| 4 | `spec::workspace` → `inference`: the document, its outline and the conversation | [`spec::workspace::converse`](../../../src/spec/workspace.rs) |
| 5 | `inference` → `spec::workspace`: text, or tool calls | [`spec::workspace::converse`](../../../src/spec/workspace.rs) |
| 6 | `spec::workspace` → `spec`: inspect, refine or revisit the working copy | [`spec::workspace::Workspace::call`](../../../src/spec/workspace.rs) |
| 7 | `spec::workspace` → `spec::native`: audit and lower or build | [`spec::workspace::Workspace::call`](../../../src/spec/workspace.rs) |
| 8 | `spec::workspace` → `lean`: check the whole working copy | [`spec::workspace::Workspace::check`](../../../src/spec/workspace.rs) |
| 9 | `spec::workspace` → `spec::workspace`: change the copy, and list links to review | [`spec::workspace::Workspace::call`](../../../src/spec/workspace.rs) |
| 10 | `spec::workspace` → `nix`: check(tool, code) | [`spec::workspace::Workspace::call`](../../../src/spec/workspace.rs) |
| 11 | `spec::workspace` → `spec::view`: Answer with text, document, verdict and links to review | [`spec::workspace::converse`](../../../src/spec/workspace.rs) |
| 12 | `spec::view` → `spec::project`: record every edit as one revision | [`spec::view::Work::commit`](../../../src/spec/view.rs) |
<!-- arch:end steps -->
