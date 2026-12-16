# Endo

Endo is a terminal editor for specifications, with a built-in agent. It links plain-English intent to Lean and checks the Lean remotely.

```sh
cargo install --locked --path .
endo                        # spec editor, opens endo.spec.json
endo agent                  # standalone chat
endo run 'Prove ∀ n : Nat, n + 0 = n and check it in Lean.'
endo lean < Proof.lean      # check one file, with Mathlib
endo lean repl              # Lean session on the cluster
endo lean build URL --watch # build a Lake project from git
endo package hello          # run a pinned nixpkgs tool (Linux only)
endo accounting             # local usage totals
endo update --staging
```

**The agent can run shell commands with your permissions**, so start in a project you trust. Your first prompt opens sign-in, or use `endo auth login`. Endo defaults to staging.

## Spec editor

Press **Ctrl+O (Open/New Projects)** to start a draft or return to a previous one. Type a name such as `sort` and press Enter to start `sort.spec.json` beside the current spec. Use ↑/↓ and Enter to resume a recent draft, including unsaved edits. **Ctrl+S** writes the selected revision to disk. **Ctrl+H** shows that project's history. Each revision remembers the active tab, focus, **Ctrl+L** split and pane sizes locally.

1. Write what you want in **Intent**. Try “Double a natural number. The result must be even. Print the result for 21.”
2. Press **Ctrl+R**. Endo proposes properties, writes a program if Lean is empty, and attempts one theorem. The workflow opens automatically. Press Esc to return to the editor, then open **Checks** to compare each phrase with its proposed meaning. Click a theorem row to inspect it.
3. Edit the intent to answer a question, or use **Ctrl+J** to discuss a gap. **Ctrl+D** checks your current Lean. Press **Ctrl+R** again to work on the next property without replacing the program. Link a declaration by ending its first line with `-- @spec exact phrase`.

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| Ctrl+O | Open/new project | Ctrl+H | History and branches |
| Ctrl+V | Workflow | Esc | Close workflow |
| F10 | Project chat history | ↑ / ↓ in Agent | Recall prompts |
| Ctrl+R | Refine | Ctrl+J | Chat with the agent |
| Ctrl+D | Check Lean | Ctrl+T | Cycle the lower tabs |
| Ctrl+U | Next unclear term | Ctrl+K | Link or unlink a phrase |
| Ctrl+Z | Undo | Ctrl+Y | Redo |
| Ctrl+S / Ctrl+Q | Save / quit | Esc | Stop the current job |

**F10** opens the current project's questions and replies across all branches, newest first. Use ↑ and ↓ to change turns, PgUp and PgDn to scroll, and Esc to close. In the Agent input, ↑ and ↓ move through lines first, then through submitted prompts. Moving past the newest prompt restores your draft. Browsing leaves the current revision and agent context unchanged.

A green check means Lean accepted the file. Review the statements, assumptions and remaining gaps yourself. See [the spec format](docs/spec-format.md) for evidence and save guarantees.

Try the [example](examples/partial.spec.json) with a signed-in account. Export checks the file again, audits linked theorems and creates a new Lean source file. Inspect the code before running it with a matching local Lean installation. The gateway provides Mathlib, so some programs need additional imports locally.

```sh
endo spec examples/partial.spec.json --export Main.lean
lean --run Main.lean
```

The example prints 42. Two theorems cover the arithmetic. The output behavior remains open.

### Lower Lean to C and build a native CLI

Open **Ctrl+V** to follow the highlighted stage, inspect obligations and review the last result. After reviewing the source, press **l** to lower the current draft to C or **b** to build a native CLI. Press Esc or Ctrl+V, or click outside the modal, to return to the editor. The job keeps running until it finishes or you press Esc in the editor.

In **Ctrl+V**, **Enter** follows the suggested action. A missing theorem leads back to proof work, a broken link opens the bindings, and a local Lean error opens Agent with the diagnostic. Once the prerequisite passes, Enter offers the requested output again. You can also choose **r** to refine, **d** to check, **j** for Agent, **i** for intent, **s** for source, **k** for links or **p** to reinspect.

Editing intent clears the previous verdict immediately. Press **Ctrl+R** to refresh the properties and replace or remove Lean declarations that lost their last binding. Endo preserves code that still has a valid link, rebuilds the links, and checks the whole file. Review the result in **Ctrl+V** before starting the next proof. In Agent, you can ask to link an existing lemma, prove a named proposal, or repair the local error and retry lowering.

After **Build binary** succeeds, press **x** or click **Run in shell** in the workflow. Endo runs `./app` without arguments and shows its output and exit status. The shell stays open in the build directory so you can try commands like `./app --help`. Type `exit` to return to the workflow.

For a saved spec, try the [retry CLI](examples/retry.spec.json) with Lean and leanc on PATH.

```sh
endo spec examples/retry.spec.json --lower
app=$(endo spec examples/retry.spec.json --build)
"$app" 2        # retry
"$app" 3        # stop
"$app" --table  # [true,true,true,false]
```

Both commands check the Lean source locally and audit linked theorems. Lower accepts definitions without a main function. Build also links the emitted C against the Lean runtime for the host platform. Only build code you trust. Local elaboration can run code on your machine.

Each build gets its own directory under `<spec>.artifacts/builds/` with Main.lean, Main.c, audit.jsonl, manifest.json and, for Build, app. The manifest lists open proposals. Lean proves statements about definitions. The compiler, runtime and IO behavior remain outside those proofs.

The [benchmark](benchmarks/viverra/README.md) and partial specification workflow draw on Haoze Wu, Rocky Klopfenstein, Keith Farkas and Nina Narodytska, [*VIVERRA: Text-to-Code with Guarantees*](https://arxiv.org/abs/2605.14972v2).

## Chat

In **Ctrl+J** Agent chat, type `!pwd` or `!git status` and press Enter to run a local command in the active spec’s directory. **Esc** stops it. Each command starts a fresh shell. The command and output stay in project history and can be sent as context with later requests. Avoid printing secrets. Restoring history leaves shell side effects on disk.

**Enter** sends, **Alt+Enter** adds a line and **Esc** stops. Use `@file` to attach text, `!command` to run a shell command, `/spec` to open the editor and `/help` for everything else. Lean abbreviations such as `\forall` expand as you type.

## Settings and data

- `ENDO_THEME` is `light`, `dark` or `term`. `ENDO_KEYMAP=vim` enables Vim keys; put `vim` in `~/.endo/keymap` to keep them.
- Input history is in `~/.endo/history` and `~/.endo/lean_history`. Set `ENDO_HISTORY=` or `ENDO_LEAN_HISTORY=` to disable it.
- Every spec revision and chat message stays in `~/.endo/projects/` in plaintext until you delete it. Deleting a saved `.spec.json` file hides its project but keeps the history. Move the file and open it from its new place, and the history follows.
- Chat ratings go to the gateway with no automatic expiry. Your prompt and the answer are included only if you press **Tab**, then **y**. Spec editor ratings stay in `~/.endo/reviews/`. `ENDO_FEEDBACK=off` disables both.

[Architecture](docs/architecture/README.md) · [Nix service](services/nix/README.md) · [Contributing](AGENTS.md)
