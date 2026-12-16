# Endo

Endo is a terminal agent for specification engineering.

```sh
cargo install --locked --path .
endo
```

Start in a trusted project. **The agent can run shell commands with your permissions.** Your first prompt opens Functorial ID if you’re signed out. Sign in or create an account and complete checkout there if you need a subscription. Endo defaults to staging, where both Ergo and Lean run. Production sign-ins stay separate.

`endo` opens the spec editor in `endo.spec.json`. Press **Ctrl+J** to ask about your spec, or run `endo agent` for standalone chat. In both views, click **▸** to expand tool activity or a long reply.

## Standalone chat

- **Enter** sends. **Alt+Enter** adds a line. **Esc** stops work and keeps edits on disk.
- Type `/` for commands, `@file` to attach text, or `!command` to run a shell command. Its output goes with your next message.
- **Tab** completes commands, files and Lean abbreviations. Every abbreviation of the Lean 4 VS Code extension works as you type, such as `\forall` → ∀, `\bbZ` → ℤ, `\^2` → ² and `\<>` → ⟨⟩. **Ctrl+A/E** moves to line start/end. **Alt+Backspace** cuts a word and **Ctrl+Y** pastes it back.

`/models` lists models and prices. `/effort` sets reasoning effort. `/restart` reloads Endo with this conversation. `/clear` forgets the conversation and keeps session spend. `/help` lists keys. `/quit` exits.

The footer shows the latest prompt size (`ctx`), session token counts and estimated spend. The gateway settles actual charges. Set `ENDO_THEME` to `light`, `dark` or `term` to override system appearance.

### Keybindings

**Alt+F** moves forward to the end of a word. **Alt+B** moves back to
the start of a word. Both work in chat, the spec editor and the Lean REPL.
On macOS, configure your terminal to send Option as Alt/Meta.

Emacs-style editing is the default. Try `ENDO_KEYMAP=vim endo spec` for
one session. To make Vim bindings persistent, put the single word `vim`
in `~/.endo/keymap`. The `ENDO_KEYMAP` environment variable takes precedence.
Set it to `emacs` to override a saved Vim preference.

Vim bindings start in **Insert** mode. Press **Esc** for **Normal** mode.
A second **Esc** stops a running job. Each editor shows its own mode.
The supported subset includes

- **h j k l**, **w b e**, **0 ^ $**, **gg** and **G** for movement
- **i I a A o O** for insertion
- **x**, **dd**, **dw**, **D**, **cc**, **cw**, **C**, **yy**, **yw**, **p P** and **u** for editing

In the spec editor, **u** restores the previous project revision when
editing intent or Lean. Chat and REPL undo apply to the current draft.
Endo keeps its own Ctrl shortcuts, Tab navigation and Enter behavior.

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

`endo accounting` totals local usage in `~/.local/share/endo/ledger/spend.jsonl` (or `ENDO_LEDGER`). Input history lives in `~/.endo/history`, and the REPL's in `~/.endo/lean_history`. Both files append every submission without the old 500-entry limit. Set `ENDO_HISTORY=` or `ENDO_LEAN_HISTORY=` to disable history on disk.

## Linked Lean specifications in v0.16.5

From chat, enter `/spec` for the editor or `/lean repl` for the Lean REPL.
Exit either to return to chat. Run `endo spec examples/double.spec.json` for an offline walkthrough or
`endo spec` to start in `endo.spec.json`. Use a dedicated JSON file. Saving
replaces it with the document fields `version`, `id`, `spec`, `lean` and `bindings`.
[The spec format](docs/spec-format.md) describes each field.

- Type a task in **Intent**. **Ctrl+R** sends the task to Ergo for property
  elicitation, then sends the task, properties and current Lean for synthesis.
  Each stage includes up to 16 KiB of recent logs from the selected revision.
  Inference calls, including tool follow-ups, count toward usage.
- Click anywhere in Intent to focus it. Click a colored link between panes
  or press **Tab** on an underlined phrase to jump to Lean. Click a triangle or press **Tab** in a declaration
  to toggle its body. **Shift+Tab** switches editors. Use **Ctrl+Z** for undo.
- Write a top-level declaration at column zero, indent continuations and end
  its first line with `-- @spec exact phrase`. The index uses literal,
  case-sensitive matches, falling back to the declaration name. It is a
  line-based outline and can miss attributes, nested syntax and multiline
  comments. Links express an interpretation for review.
- **Ctrl+D** sends just the Lean file to Functorial's compiler. Green indicates
  successful compilation, red a failed check and gray an unchecked draft.
  Scroll over each pane independently. **Page Up/Down** scroll the log.
  **Esc** stops waiting for the newest job. **Ctrl+S** saves. **Ctrl+Q** quits.

### Clarifying intent

The Suggestions pane ranks up to twelve open terms. For example, in
“Always return exit code 0”, select **exit code 0** to review the observable
result or **Always** to clarify which states are covered. English-language
rules prioritize quantifiers, conditions, numbers and platforms. A small
logistic classifier fitted to bundled examples ranks other words using their
context. Suggestions run locally without placing inference calls. They can
miss important terms or suggest irrelevant ones.

1. Click a suggestion or press **Ctrl+U** to cycle through terms.
2. Click a Lean declaration or use **Shift+Tab** and the arrow keys.
3. Press **Ctrl+K** to bind the selected phrase. **Tab** on a bound phrase
   jumps to the declaration. **Ctrl+K** on the bound text removes a manual link.

The lower pane opens on **Agent**. Click a tab or use **Ctrl+T** to cycle
through **Agent**, **Lean** code, **Checks** and **Links**. **Tab** on a
bound term opens Lean at its declaration. Click **▶ Split** or press
**Ctrl+L** for Lean on the left and Agent on the right. **◀ Join** returns
to a single pane. Drag the **↔** and **↕** borders to resize panes, including
the chat box and the history preview. Sizes are remembered for the session.
Use **Ctrl+P/N** for previous/next line, **Ctrl+A/E** for line boundaries
and **Ctrl+B/F** to move one character. **Alt+B/F** moves by word.

**Ctrl+J** opens chat. The agent streams its reply while you edit.
Click a stage summary to inspect the tools, results and diagnostics
or use **Ctrl+W** to toggle the latest group. Click an underlined Lean
diagnostic, such as `88:2: error: …`, to open that position in **Lean**. Folding is local to the view.
The mouse wheel scrolls the pane under it. The buttons along the bottom
also accept clicks. In regular chat the wheel scrolls the transcript,
clicking the prompt positions the cursor, and **Ctrl+O** toggles the latest summary.

The Links tab flags unresolved bindings. **Ctrl+X** there removes stale links
from the current revision. **Ctrl+Z** undoes that edit.

Right-click a bound term in Intent or its link above the tabs to **Change
binding of term**. Use **Tab** to choose among matching declarations. Type a
new interpretation and press **Enter** to apply it, or **Esc** to cancel.
Ergo can redirect the link or edit the selected declaration. The change
applies if Lean accepts the file or, when the file already failed, if it adds
no new errors. A rejected change leaves its errors in **Agent**. One
**Ctrl+Z** undoes the binding, code and log together.
If you edit while it runs, the result appears on a separate history branch.

**Ctrl+S** writes every link to the spec JSON: the ones you made, the ones from
`-- @spec` comments and the ones from matching names. Endo rebuilds them after
each edit, and each revision in the project history keeps its own. Run
`endo spec FILE --sync` to update the links in a file without opening it, for
example after editing it elsewhere or to migrate an older file. Each link stores
its origin, the declaration's current line,
the exact quote, start and end positions in Unicode scalars (end excluded),
language, declaration name and kind. Anonymous examples also use the header.
Edits before a phrase move its offsets. Rewording a phrase updates the
`-- @spec` comments that name it, in the same revision. A link you made by hand
is flagged for review instead.
Ambiguous or missing targets stay out of the bindings sent to Ergo.
The declaration index is line based and only supports Lean for now.
Compiler success does not establish that a link captures your intent.

### Project history

Endo keeps a private SQLite database per spec path in `~/.endo/projects/` (override with `ENDO_PROJECTS_DIR`). **Ctrl+Z**
and **Ctrl+Y** restore the intent, Lean, logs, feedback candidate and check
state together. Every change and every save is [atomic](docs/spec-format.md#atomic-changes),
with a machine-checked proof of the write order. **Ctrl+O** opens a history modal. Click or use **Ctrl+P/N**
to preview a revision. Green **+** and red **−** lines show changes from
its parent across intent, Lean, bindings and agent logs. Lean keeps its syntax
colors. Press **D** to switch between the diff and the full revision.
**Left/Right** follow the parent or preferred child.
Scroll the preview with the wheel or **Shift+↑/↓**. Press **Enter** or
click **Restore** to check out a revision. **Esc** dismisses the modal
without moving the active revision. Editing an earlier revision creates a
branch and leaves the other branches available.

One generation and one compiler check can run concurrently while you
edit. A result belongs to its starting revision. If you move on, find
the result in Ctrl+O. It cannot overwrite your draft or enter inference on
another branch. Saving writes the selected document to JSON. Reopen the same path to resume the selected revision, including unexported edits.
Changes made to the JSON outside Endo appear as a new revision.
All branches, submitted messages, replies and diagnostics stay on disk in
plaintext until you remove the database. History can include sensitive code.

Click the chatbox below the agent log or press **Ctrl+J**. **Enter** sends
Ergo a question or a request with the current intent, Lean code, links and
recent logs from the selected branch. **Tab** returns to Intent. Questions and
replies have their own entries in **Ctrl+O**.

Ask for a fix or a change and Ergo edits the Lean file in place. It replaces
exact text, checks the whole file after each edit and continues from the
diagnostics. It can also reword the intent to match a change you asked for and
repair the links between the two. Edits that add `sorry`, `admit`, `axiom` or
`unsafe` are refused. The whole turn is one revision, so one **Ctrl+Z** undoes
it. **Esc** discards it. A question alone changes nothing.

When an edit changes a linked statement or definition, or a definition that one
depends on, Endo adds **⚠ Review intent** below the reply with each affected
phrase. Endo makes this comparison itself, whatever the reply says. It also
runs after **Change binding of term**. Proof and comment edits do not trigger
it. The comparison is textual. It can flag a phrase that still holds, and it
does not judge whether the intent and Lean agree.

Ergo can request auxiliary Z3, Rocq or Dafny checks in chat and during
Ctrl+R generation when the gateway has the [Nix service](services/nix/README.md)
enabled. Endo sends the requested checker source to that service. Package
resolution and execution happen remotely. Ctrl+D uses Lean directly.

Use `endo auth login` before remote work. The spec harness uses no shell
or file expansion. A successful check means the Lean service accepted the
file. Read the statements, assumptions, axioms and bounds yourself. Lean
cannot certify that the statements capture the English task. If a file fails
with multiple claims, Endo tries up to six checks in source order, retaining
definitions and earlier successful claims. The log distinguishes compilation
in that subset from compilation of the original file. Unknown claims may
depend on omitted claims or errors elsewhere.

**Local feedback** is separate from chat feedback. After generation,
**Ctrl+G** offers to save a training record. Rate Ergo and then the editor
from 0 to 3. The second score writes a private JSON file in
`~/.endo/reviews/`. Esc cancels before that point. Records include the full
input, proposed Lean, properties, request ID when present, diagnostics,
current revision and check state, edit and fold counts, versions and ratings.
These can contain sensitive code. Nothing uploads these records. Delete the
files to discard them or set `ENDO_FEEDBACK=off` to disable collection.
Review revisions before using them as training targets.

## Local Nix packages

On Linux x86-64 and arm64, `endo package` runs a tool from a pinned nixpkgs
revision. You do not need to install Nix.

```sh
endo package hello
endo package gcc -- gcc --version
```

The first run downloads static Nix 2.35.6, checks its digest and keeps it in
`~/.endo/tools`. Packages go into a
[local chroot store](https://nix.dev/manual/nix/2.36/store/types/local-store)
in `~/.endo/root`. The host must allow unprivileged user and mount namespaces.
Ubuntu 23.10 and later can block them with the
`kernel.apparmor_restrict_unprivileged_userns` setting.
The command runs with your permissions: the store does not sandbox it. This is
separate from the agent's `nix_check` tool, which runs on the gateway.

## Viverra bounded C reviews

Press **Ctrl+V** with `ENDO_VIVERRA=1` to review a partial C specification.
**G** generates with Ergo, **F** runs the frozen Bubble Sort example and
**Ctrl+S** after closing the review saves the result in the open spec.
The labels apply to individual predicates in a reduced model. Check the
changed constants and any unresolved assumptions before relying on them.

```sh
export ENDO_VIVERRA=1
endo spec benchmarks/viverra/endo.spec.json
endo viverra bubblesort --spec endo.spec.json
endo viverra bubblesort --live
endo viverra --replay c6f8159ebf3e2c5bab099ab422a50546
```

See the [benchmark guide](benchmarks/viverra/README.md) for offline tests,
platform requirements, automatic tool downloads and coverage limits.

Based on Haoze Wu, Rocky Klopfenstein, Keith Farkas and Nina Narodytska,
[VIVERRA: Text-to-Code with Guarantees](https://arxiv.org/abs/2605.14972v2),
arXiv:2605.14972v2 (2026).
