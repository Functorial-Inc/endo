# First run and upgrade

The dialog is the same in the spec editor, the chat and `endo setup`. Closing it during a download hides it: the work goes on, and the dialog returns only if it fails. The offer after a memory stop appears once per run. The error itself is shown every time.

<!-- arch:begin diagram -->
```mermaid
stateDiagram-v2
  direction LR
  [*] --> Choose: no account and no saved choice, or endo setup
  [*] --> Upgrade: Lean ran out of memory on this machine
  SignIn --> Download: signed in, and Lean is local
  SignIn --> [*]: signed in
  Download --> [*]: Lean and Mathlib are ready
  SignIn --> Failed: denied, timed out or offline
  Download --> Failed: no space, no network or no Nix
  Choose --> SignIn: Functorial Lean, or Start with any part on Functorial
  Choose --> Download: Lean is local and not here yet
  Choose --> [*]: nothing to fetch
  Upgrade --> SignIn: accept
  Failed --> Choose: try again
  Upgrade --> [*]: not now
  SignIn --> [*]: signed in after the offer, so Lean moves to Functorial
```
<!-- arch:end diagram -->

<!-- arch:begin steps -->
| # | Transition | In the code |
| --- | --- | --- |
| 1 | [*] → Choose: no account and no saved choice, or endo setup | [`tui::setup::Modal::first_run`](../../../src/tui/setup.rs) |
| 2 | [*] → Upgrade: Lean ran out of memory on this machine | [`tui::setup::Modal::tick`](../../../src/tui/setup.rs) |
| 3 | SignIn → Download: signed in, and Lean is local | [`tui::setup::Modal::advance`](../../../src/tui/setup.rs) |
| 4 | SignIn → [*]: signed in | [`tui::setup::Modal::advance`](../../../src/tui/setup.rs) |
| 5 | Download → [*]: Lean and Mathlib are ready | [`tui::setup::Modal::advance`](../../../src/tui/setup.rs) |
| 6 | SignIn → Failed: denied, timed out or offline | [`tui::setup::Modal::advance`](../../../src/tui/setup.rs) |
| 7 | Download → Failed: no space, no network or no Nix | [`tui::setup::Modal::advance`](../../../src/tui/setup.rs) |
| 8 | Choose → SignIn: Functorial Lean, or Start with any part on Functorial | [`tui::setup::Modal::apply`](../../../src/tui/setup.rs) |
| 9 | Choose → Download: Lean is local and not here yet | [`tui::setup::Modal::apply`](../../../src/tui/setup.rs) |
| 10 | Choose → [*]: nothing to fetch | [`tui::setup::Modal::apply`](../../../src/tui/setup.rs) |
| 11 | Upgrade → SignIn: accept | [`tui::setup::Modal::apply`](../../../src/tui/setup.rs) |
| 12 | Failed → Choose: try again | [`tui::setup::Modal::apply`](../../../src/tui/setup.rs) |
| 13 | Upgrade → [*]: not now | [`tui::setup::Modal::apply`](../../../src/tui/setup.rs) |
| 14 | SignIn → [*]: signed in after the offer, so Lean moves to Functorial | [`tui::setup::switched`](../../../src/tui/setup.rs) |
<!-- arch:end steps -->
