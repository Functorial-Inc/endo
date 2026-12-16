# Running a local command from Spec chat

A leading `!` in the Agent composer runs a command in the directory containing
the selected spec. Only an explicit submission starts a process. Esc drops the
job and stops its pipeline. Success and failure both record a transcript entry
on the originating branch. Later prompts can include the command and output
in recent context. Undo restores the transcript and leaves filesystem changes
in place. No shell result changes the Lean verdict.

<!-- arch:begin diagram -->
```mermaid
sequenceDiagram
  autonumber
  participant ext_user as Person
  participant spec__view as spec::view
  participant shell as shell
  participant spec__project as spec::project
  %% spec::view::session
  ext_user->>spec__view: enter !command in Agent
  %% spec::view::Work::launch
  spec__view->>shell: run the explicit command beside the active spec
  %% spec::view::Work::launch
  shell-->>spec__view: clipped output or an error
  %% spec::view::Work::commit
  spec__view->>spec__project: record command and output in the transcript
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Step | In the code |
| --- | --- | --- |
| 1 | Person → `spec::view`: enter !command in Agent | [`spec::view::session`](../../../src/spec/view.rs) |
| 2 | `spec::view` → `shell`: run the explicit command beside the active spec | [`spec::view::Work::launch`](../../../src/spec/view.rs) |
| 3 | `shell` → `spec::view`: clipped output or an error | [`spec::view::Work::launch`](../../../src/spec/view.rs) |
| 4 | `spec::view` → `spec::project`: record command and output in the transcript | [`spec::view::Work::commit`](../../../src/spec/view.rs) |
<!-- arch:end steps -->
