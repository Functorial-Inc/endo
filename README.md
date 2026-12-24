# [⟳ Endo](https://endo.sh)
## by [Functorial ⥤](https://functorial.inc)

Endo is a specification engineering tool, it bundles an intent editor with an agent and a Lean checker, and applies a 
partial co-specification process where you work with the agent to refine your natural language specification into 
properties, then formalize those properties in Lean, and then use that to formally verify the properties. You can 
use that to "lower the Lean to C" and generate correct, running code.

It runs on your machine with [Claude Code](https://code.claude.com) or [Codex](https://developers.openai.com/codex) and a local Lean, or on [Functorial](https://functorial.inc) with nothing to install. You choose each part separately.

```sh
cargo install --locked --path .
endo                        # spec editor, starts a new draft
endo filename.spec.json     # open that file
endo agent                  # standalone chat
endo run 'Prove ∀ n : Nat, n + 0 = n and check it in Lean.'
endo lean < Proof.lean      # check one file, with Mathlib
endo setup                  # choose models and where Lean runs
endo package hello          # run a pinned nixpkgs tool
endo accounting             # local usage totals
```

In a terminal, `endo run` formats the answer: headings, bold text, math and highlighted code, one paragraph at a time. Into a pipe, or with `NO_COLOR` set, it prints the Markdown as the model wrote it.

**The agent can run shell commands with your permissions**, so start in a project you trust.

## Models and Lean

The first start asks what to use. `endo setup` changes it later, and `endo setup --inference claude --lean local` does so without a terminal.

| | On this machine | On Functorial |
| --- | --- | --- |
| Agent | Claude Code or Codex, with the sign-in it already has, or a command you name | Ergo |
| Lean | Lean 4.35.0 and Mathlib in `~/.endo`, about 11 GB | The same versions, with more memory |
| Account | None | A subscription. Sign in with `endo auth login` |

- **Local agents.** Endo starts `claude -p` or `codex exec` for each message, without its tools, settings or project files. Endo runs its own tools and keeps the conversation. Your subscription's limits and terms apply. `ENDO_MODEL` names a model, such as `opus`. `/models` lists the choices in the chat.
- **Option to use our agent.** `/agents` lists the agents in the chat and in the spec editor, and `/agents claude`, `/agents codex` or `/agents endo` switches. The next message goes to the new agent with the same conversation, document and tools. Endo remembers the choice, except while `ENDO_INFERENCE` is set. Each reply is signed, so you can see who wrote what.
- **Local Lean.** Nix supplies elan, Git and curl. elan installs the official Lean release and Mathlib arrives compiled. Z3, Rocq and Dafny come from Nix when the agent first needs them. Nothing is built from source. **Lean runs a file with your permissions and without a sandbox**, so check only code you trust.
- **Memory.** Endo watches how much private memory Lean holds and stops it before your machine runs out. It then offers to check on Functorial instead. A memory stop is never reported as a failed proof. `ENDO_LEAN_MEMORY` sets the limit in MiB.
- **`endo lean` is a shortcut to evaluate Lean code.** `endo lean repl` keeps Lean and its environments in memory between inputs, here or in a session on Functorial, if you pay for a subscription. `endo lean build URL` builds a Lake project from a Git repository and prints a key for `endo lean repl --env KEY`.
- **Local builds.** They run in the background in `~/.endo/builds`, with the Lean version that the project names. `endo lean build` has `status`, `log`, `list` and `cancel` for them. **A build runs the project's own code with your permissions.** Each project that uses Mathlib downloads its own copy, about 7 GB. `--size` is for builds on Functorial. `ENDO_LEAN=functorial endo lean build list` shows the builds there.

### Add your own agent

Name any command that reads text on stdin and writes its answer to stdout in `~/.endo/agents.json`:

```json
{
  "gemini": {"command": ["gemini", "-p", ""], "about": "Gemini CLI"},
  "qwen": {"command": ["ollama", "run", "qwen3-coder"], "window": 32000}
}
```

`/agents gemini` then uses it. Endo sends the instructions, its tools and the conversation as text, and finds tool calls in the answer. If an argument contains `{system}`, Endo replaces it with the path of a file with the instructions and leaves them out of stdin. `window` is the context size in tokens. The command runs with your permissions in an empty folder. Switch off its own tools if it has any. A project cannot add an agent. The two entries above show the format and have not been tested with Endo.

### Where Nix comes from

| System | Nix |
| --- | --- |
| Nix is installed | That one |
| Linux on x86-64 or arm64 | A pinned static Nix with its own store in `~/.endo`. Where user namespaces are blocked, as in many containers, [nix-portable](https://github.com/DavHau/nix-portable) and proot, which is slower |
| macOS on Apple silicon | [Install Nix](https://nixos.org/download) or [elan](https://github.com/leanprover/elan) first: macOS cannot run a private Nix store |
| macOS on Intel | Install elan. Nixpkgs no longer publishes packages for it |

`ENDO_NIX` is `system`, `private` or `portable` to choose one. `ENDO_INFERENCE` and `ENDO_LEAN` replace the saved choice for one run.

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
| Ctrl+U | Next suggestion | Ctrl+K | Link or unlink a phrase |
| Tab in Intent | Accept the picked suggestion | Ctrl+X | Dismiss a proposal |
| Ctrl+Z | Undo | Ctrl+Y | Redo |
| Ctrl+S / Ctrl+Q | Save / quit | Esc | Stop the current job |

**Suggestions** appear from the first letters you type. A small classifier inside Endo recognizes about 35 common subjects of verification, such as sorting, parsers, transfers, locks and access control, and offers requirements worth proving that your intent does not state yet. It runs in microseconds, downloads nothing and sends nothing. The same box shows unclear terms, questions from the proposed properties, properties that cannot be proved, the current Lean failure and wording that the agent proposes. Click a suggested sentence to replace the line your cursor is on with it, or click the agent's wording to replace just the words it quotes. **Ctrl+U** walks through the box without changing anything, and **Tab** accepts the picked one. **Ctrl+Z** undoes either.

**When Lean passes but a claim is blocked**, the top bar says so next to the verdict, such as `● Lean passed  ⊘ 1 blocked  ? 1 question`. Click a count to go to the phrase. The phrase is red in Intent, and the line below Intent gives the reason while the cursor is on it. In Suggestions the phrase heads a tree of wordings that could be proved:

```text
▾ ⊘ always passes audit (2)  No audit checklist is defined
├─ has equal debits and credits in every entry it accepts
╰─ reports every entry whose debits and credits differ
```

Click a wording to replace the phrase, or the phrase to fold the tree. If there are no wordings yet, `/reword` asks the agent. When one line of the Lean shows the problem, a red note stands beside it. The note is not part of the file.

**When Lean fails**, type `/fix`, or press **Ctrl+R**. The agent gets each error with its declaration, source line and the intent it serves, and learns after each edit which errors it fixed or added. During a refinement Endo lets the model repair its new proof twice before it stops. If the failure shows that the intent itself is wrong, the agent proposes new wording instead of weakening the theorem.

Type `/` in the Agent input for the commands:

| Command | Action |
| --- | --- |
| `/fix`, `/suggest`, `/reword`, `/explain` | Ask the agent to repair the Lean, propose changes to the intent, offer wordings for blocked phrases, or say what is proved and what is assumed. Add words to narrow the request |
| `/agents NAME` | Switch the agent |
| `/refine`, `/check`, `/undo`, `/redo`, `/history`, `/chats`, `/workflow`, `/open`, `/save`, `/quit` | The same as their keys |
| `/dismiss`, `/clear`, `/help` | Drop the agent's proposals, start a new conversation, show commands and keys |
| `/update`, `/changelog` | Install the latest release of Endo, or show what the recent ones changed. `endo update` typed here is the same as `/update` |

The inputs edit like a shell prompt: Ctrl+A/E, Alt+B/F, Alt+Backspace and Alt+D work everywhere. While the Agent input holds text, Ctrl+U, Ctrl+K and Ctrl+W cut and Ctrl+Y puts the cut back. When it is empty they are the editor's shortcuts. In Intent and Lean, Ctrl+K always links.

**F10** opens the current project's questions and replies across all branches, newest first. Use ↑ and ↓ to change turns, PgUp and PgDn to scroll, and Esc to close. In the Agent input, ↑ and ↓ move through lines first, then through submitted prompts. Moving past the newest prompt restores your draft. Browsing leaves the current revision and agent context unchanged.

A green check means Lean accepted the file. Review the statements, assumptions and remaining gaps yourself. See [the spec format](docs/spec-format.md) for evidence and save guarantees.

If the model hits its output limit during refinement, Endo discards the cut-off response and splits the task into smaller requests. For a single proof or declaration, one fresh session proposes a strategy and another writes the result. Agent shows recovery progress. Each interrupted generation can use up to eight extra requests, counted as usual. To stop recovery, close the workflow and press **Esc** in the editor.

Try the [example](examples/partial.spec.json). Export checks the file again, audits linked theorems and creates a new Lean source file. Inspect the code before running it with a matching local Lean installation. Endo imports Mathlib for every check, so some programs need additional imports locally.

```sh
endo examples/partial.spec.json --export Main.lean
lean --run Main.lean
```

The example prints 42. Two theorems cover the arithmetic. The output behavior remains open.

### Lower Lean to C and build a native CLI

Open **Ctrl+V** to follow the highlighted stage, inspect obligations and review the last result. After reviewing the source, press **l** to lower the current draft to C or **b** to build a native CLI. Press Esc or Ctrl+V, or click outside the modal, to return to the editor. The job keeps running until it finishes or you press Esc in the editor.

In **Ctrl+V**, **Enter** follows the suggested action. A missing theorem leads back to proof work, a broken link opens the bindings, and a local Lean error opens Agent with the diagnostic. Once the prerequisite passes, Enter offers the requested output again. You can also choose **r** to refine, **d** to check, **j** for Agent, **i** for intent, **s** for source, **k** for links or **p** to reinspect.

Editing intent clears the previous verdict immediately. Press **Ctrl+R** to refresh the properties and look for new phrases to bind. Endo can link them to existing definitions or append new Lean definitions. It preserves code that still has a valid link and can replace or remove declarations that lost their last binding.

Review **Source and bindings** in **Ctrl+V** after the whole-file check. A binding shows how Lean represents a phrase. The proof can still be open. Press **Ctrl+R** again to work on the next eligible proof, or **p** in the workflow to revisit the bindings.

After **Build binary** succeeds, press **x** or click **Run in shell** in the workflow. Endo runs `./app` without arguments and shows its output and exit status. The shell stays open in the build directory so you can try commands like `./app --help`. Type `exit` to return to the workflow.

For a saved spec, try the [retry CLI](examples/retry.spec.json). Endo uses the Lean on your PATH, or installs one in `~/.endo` if there is none or Lean is set to run locally.

```sh
endo examples/retry.spec.json --lower
app=$(endo examples/retry.spec.json --build)
"$app" 2        # retry
"$app" 3        # stop
"$app" --table  # [true,true,true,false]
```

Both commands check the Lean source locally and audit linked theorems. Lower accepts definitions without a main function. Build also links the emitted C against the Lean runtime for the host platform. Only build code you trust. Local elaboration can run code on your machine.

Each build gets its own directory under `<spec>.artifacts/builds/` with Main.lean, Main.c, audit.jsonl, manifest.json and, for Build, app. The manifest lists open proposals. Lean proves statements about definitions. The compiler, runtime and IO behavior remain outside those proofs.

### Prove Rust and build it

A spec can be about Rust that you already have. Save it beside your `Cargo.toml` and name one file in the intent:

> The reader in src/spec/read.rs never crashes on a .spec.json file smaller than 64 MiB.

**Ctrl+R** translates that file to Lean with [Aeneas](https://github.com/AeneasVerif/aeneas) and asks the agent for theorems about the translation. In it a panic, an arithmetic overflow, an index out of bounds and an endless loop are all failures, so a theorem can rule them out. The agent cannot change your Rust. When you do, Endo translates it again and the proofs need another check.

**Build** in **Ctrl+V**, or `endo FILE.spec.json --build`, translates the file afresh, audits the theorems and runs `cargo build --release --locked`. It stops if the Rust is not what was proved or did not go into the program. The manifest beside `app` records the digests of the Rust, its translation and the program.

Endo does this to itself. [`endo.spec.json`](endo.spec.json) says that the reader never crashes, and this proves it and builds the Endo it is about:

```sh
endo endo.spec.json --build
```

- The file has to stand alone, without dependencies, other modules or `cfg`.
- Translation needs [Nix](https://nixos.org/download). The first use builds Aeneas and downloads its own Mathlib, about 8 GB. These proofs are always checked on your machine.
- A proof covers that file, not the code that calls it. It assumes that `rustc`, Charon, Aeneas and Lean are correct, and says nothing about running out of memory.

The [benchmark](benchmarks/viverra/README.md) and partial specification workflow draw on Haoze Wu, Rocky Klopfenstein, Keith Farkas and Nina Narodytska, [*VIVERRA: Text-to-Code with Guarantees*](https://arxiv.org/abs/2605.14972v2).

## Chat

In **Ctrl+J** Agent chat, type `!pwd` or `!git status` and press Enter to run a local command in the active spec’s directory. **Esc** stops it. Each command starts a fresh shell. The command and output stay in project history and can be sent as context with later requests. Avoid printing secrets. Restoring history leaves shell side effects on disk.

**Enter** sends, **Alt+Enter** adds a line and **Esc** stops. Use `@file` to attach text, `!command` to run a shell command, `/spec` to open the editor and `/help` for everything else. Lean abbreviations such as `\forall` expand as you type.

## Settings and data

- `ENDO_THEME` is `light`, `dark` or `term`. `ENDO_KEYMAP=vim` enables Vim keys; put `vim` in `~/.endo/keymap` to keep them.
- `endo` without a file starts a blank draft named `untitled.spec.json`, or the next free number, in the current directory. The file is written when you save. Unsaved drafts stay in **Ctrl+O**, and a draft you never wrote in is forgotten.
- Prompts in `endo agent` are kept per directory in `~/.endo/histories/`. Lean REPL input is in `~/.endo/lean_history`. Set `ENDO_HISTORY=` or `ENDO_LEAN_HISTORY=` to disable it.
- Every spec revision and chat message stays in `~/.endo/projects/` in plaintext until you delete it. Deleting a saved `.spec.json` file hides its project but keeps the history. Move the file and open it from its new place, and the history follows.
- Chat ratings go to the gateway with no automatic expiry. Your prompt and the answer are included only if you press **Tab**, then **y**. Spec editor ratings stay in `~/.endo/reviews/`. `ENDO_FEEDBACK=off` disables both.

- `endo update --staging` replaces the executable with the latest published release. In the chat and in the spec editor's Agent input, `/update --staging` does the same. The chat then switches to it with `/restart`. The editor has to be quit and started again.
- `/changelog` shows what the recent releases changed, and `/changelog all` shows every one.

[Changelog](CHANGELOG.md) · [Architecture](docs/architecture/README.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Apache License 2.0](LICENSE)
