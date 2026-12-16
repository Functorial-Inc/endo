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

Press **F1 Projects** to start a draft or return to a previous one. Type a name such as `sort` and press Enter to start `sort.spec.json` beside the current spec. Use ↑/↓ and Enter to resume a recent draft, including unsaved edits. **Ctrl+S** writes the selected revision to disk. **Ctrl+O** shows that project's history.

1. Write what you want in **Intent**. Try “Double a natural number. The result must be even. Print the result for 21.”
2. Press **Ctrl+R**. Endo proposes properties, writes a program if Lean is empty, and attempts one theorem. Open **Checks** to compare each phrase with its proposed meaning. Click a theorem row to inspect it.
3. Edit the intent to answer a question, or use **Ctrl+J** to discuss a gap. **Ctrl+D** checks your current Lean. Press **Ctrl+R** again to work on the next property without replacing the program. Link a declaration by ending its first line with `-- @spec exact phrase`.

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| Ctrl+R | Refine | Ctrl+J | Chat with the agent |
| Ctrl+D | Check Lean | Ctrl+T | Cycle the lower tabs |
| Ctrl+U | Next unclear term | Ctrl+K | Link or unlink a phrase |
| Ctrl+Z / Ctrl+Y | Undo / redo | Ctrl+O | History and branches |
| Ctrl+S / Ctrl+Q | Save / quit | Esc | Stop the current job |

A green check means Lean accepted the file. Review the statements, assumptions and remaining gaps yourself. See [the spec format](docs/spec-format.md) for evidence and save guarantees.

Try the [example](examples/partial.spec.json) with a signed-in account. Export checks the file again, audits linked theorems and creates a new Lean source file. Inspect the code before running it with a matching local Lean installation. The gateway provides Mathlib, so some programs need additional imports locally.

```sh
endo spec examples/partial.spec.json --export Main.lean
lean --run Main.lean
```

The example prints 42. Two theorems cover the arithmetic. The output behavior remains open.

The [benchmark](benchmarks/viverra/README.md) and partial specification workflow draw on Haoze Wu, Rocky Klopfenstein, Keith Farkas and Nina Narodytska, [*VIVERRA: Text-to-Code with Guarantees*](https://arxiv.org/abs/2605.14972v2).

## Chat

**Enter** sends, **Alt+Enter** adds a line and **Esc** stops. Use `@file` to attach text, `!command` to run a shell command, `/spec` to open the editor and `/help` for everything else. Lean abbreviations such as `\forall` expand as you type.

## Settings and data

- `ENDO_THEME` is `light`, `dark` or `term`. `ENDO_KEYMAP=vim` enables Vim keys; put `vim` in `~/.endo/keymap` to keep them.
- Input history is in `~/.endo/history` and `~/.endo/lean_history`. Set `ENDO_HISTORY=` or `ENDO_LEAN_HISTORY=` to disable it.
- Every spec revision and chat message stays in `~/.endo/projects/` in plaintext until you delete it.
- Chat ratings go to the gateway with no automatic expiry. Your prompt and the answer are included only if you press **Tab**, then **y**. Spec editor ratings stay in `~/.endo/reviews/`. `ENDO_FEEDBACK=off` disables both.

[Architecture](docs/architecture/README.md) · [Nix service](services/nix/README.md) · [Contributing](AGENTS.md)
