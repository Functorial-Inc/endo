# Endo

Endo is a terminal agent for specification engineering.

```sh
cargo install --locked --path .
endo
```

Start in a trusted project. **The agent can run shell commands with your permissions.** Your first prompt opens Functorial ID if you’re signed out. Sign in or create an account and complete checkout there if you need a subscription. Endo defaults to staging, where both Ergo and Lean run. Production sign-ins stay separate.

## In the editor

- **Enter** sends. **Alt+Enter** adds a line. **Esc** stops work and keeps edits on disk.
- Type `/` for commands, `@file` to attach text, or `!command` to run a shell command. Its output goes with your next message.
- **Tab** completes commands, files and Lean abbreviations. Every abbreviation of the Lean 4 VS Code extension works as you type, such as `\forall` → ∀, `\bbZ` → ℤ, `\^2` → ² and `\<>` → ⟨⟩. **Ctrl+A/E** moves to line start/end. **Alt+Backspace** cuts a word and **Ctrl+Y** pastes it back.

`/models` lists models and prices. `/effort` sets reasoning effort. `/restart` reloads Endo with this conversation. `/clear` forgets the conversation and keeps session spend. `/help` lists keys. `/quit` exits.

The footer shows the latest prompt size (`ctx`), session token counts and estimated spend. The gateway settles actual charges. Set `ENDO_THEME` to `light`, `dark` or `term` to override system appearance.

## Rate an answer

Once per interactive session, Endo asks after a complete gateway answer when the editor is empty.

> How is endo doing?
>
> 0: Bad, 1: Fine, 2: Good, 3: Great!

Press **0**, **1**, **2** or **3** to send the rating immediately. No Enter needed. Press **Esc** to skip or to start a message with a digit. Other typing and pastes go straight into chat. With an empty editor, **Ctrl+G** reopens the question for the latest unrated answer. Set `ENDO_FEEDBACK=off` to disable feedback. Shell commands and `endo run` never ask for ratings.

A rating sends the score, the answer’s request ID and the Endo version to the same signed-in gateway. To contribute an example for future model training, press **Tab** at the question, check both messages for sensitive information, then press **y** followed by your rating. Only that explicit choice includes your prompt as typed and the final answer. Attached file contents, shell notes and tool traces are excluded, though the answer itself may quote them.

The gateway saves one rating per answer and queues it for private S3 storage. Ratings and explicitly shared examples have no automatic expiry in PostgreSQL or S3. The gateway keeps the linked inference record for model identification and erasure requests. Endo needs no AWS credentials. Operators set `ENDO_FEEDBACK_BUCKET` on the gateway to enable delivery.

Each S3 object contains one JSON line on the 0–3 scale. The `rlhf/v1/ratings/` prefix holds ratings without text. The `rlhf/v1/examples/` prefix holds explicitly shared examples with user and assistant messages.

## From the shell

```sh
endo update --staging
endo auth login
endo auth status
endo run 'Prove ∀ n : Nat, n + 0 = n and check it in Lean.'
endo lean < Proof.lean
endo lean repl
endo lean build https://github.com/AxiomMath/CFSG --watch
endo accounting
endo auth logout
```

`endo update --staging` checks `staging.endo.sh` and updates the executable you ran. On older versions without this command, run `curl -fsSL https://staging.endo.sh/install | sh` once.

`endo run` and `endo lean` accept an argument or stdin. Functorial checks a single Lean file with Mathlib available. A reported `sorry` fails the check.

`endo lean repl` runs each input on the environment the last good input left, in a Lean session on the cluster. A failed input changes nothing. The prompt highlights Lean, converts abbreviations, and adds a line while the input is unfinished; an empty line ends an indented block. `:help` lists `:reset`, `:load FILE`, `:env KEY` and `:quit`. Ctrl+C stops a running input. Piped input runs line by line and exits non-zero if any line failed.

`endo lean build URL` builds a Lake project from git on the cluster. `--rev` takes a branch, tag or commit (default: the remote's HEAD), `--target` picks Lake targets, and `--watch` follows it. `endo lean build status|log|cancel ID` and `endo lean build list` manage builds. A finished build prints its environment key, which `endo lean repl --env KEY` opens.

`endo accounting` totals local usage in `~/.local/share/endo/ledger/spend.jsonl` (or `ENDO_LEDGER`). Input history lives in `~/.endo/history`, and the REPL's in `~/.endo/lean_history`. Set `ENDO_HISTORY=` or `ENDO_LEAN_HISTORY=` to disable history on disk.
