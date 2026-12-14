# Endo

Endo is a terminal agent for Lean 4. It reads and edits files in the current directory and checks proofs through Functorial. You don’t need Lean installed.

```sh
cargo install --locked --path .
endo
```

Start in a trusted project. **The agent can run shell commands with your permissions.** Your first prompt opens Functorial ID if you’re signed out. Sign in or create an account and complete checkout there if you need a subscription. Endo defaults to staging, where both Ergo and Lean run. Production sign-ins stay separate.

## In the editor

- **Enter** sends. **Alt+Enter** adds a line. **Esc** stops work and keeps edits on disk.
- Type `/` for commands, `@file` to attach text, or `!command` to run a shell command. Its output goes with your next message.
- **Tab** completes commands, files and Lean abbreviations such as `\forall` → ∀ and `\N` → ℕ. **Ctrl+A/E** moves to line start/end. **Alt+Backspace** cuts a word and **Ctrl+Y** pastes it back.

`/models` lists models and prices. `/effort` sets reasoning effort. `/restart` reloads Endo with this conversation. `/clear` forgets the conversation and keeps session spend. `/help` lists keys. `/quit` exits.

The footer shows the latest prompt size (`ctx`), session token counts and estimated spend. The gateway settles actual charges. Set `ENDO_THEME` to `light`, `dark` or `term` to override system appearance.

## From the shell

```sh
endo update --staging
endo auth login
endo auth status
endo run 'Prove ∀ n : Nat, n + 0 = n and check it in Lean.'
endo lean < Proof.lean
endo accounting
endo auth logout
```

`endo update --staging` checks `staging.endo.sh` and updates the executable you ran. On older versions without this command, run `curl -fsSL https://staging.endo.sh/install | sh` once.

`endo run` and `endo lean` accept an argument or stdin. Functorial checks a single Lean file with Mathlib available. A reported `sorry` fails the check.

`endo accounting` totals local usage in `~/.local/share/endo/ledger/spend.jsonl` (or `ENDO_LEDGER`). Input history lives in `~/.endo/history`. Set `ENDO_HISTORY=` to disable history on disk.
