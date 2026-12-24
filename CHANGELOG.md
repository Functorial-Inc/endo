# Changelog

Every release of Endo, newest first. `/changelog` shows the recent ones inside Endo.

## 0.42.0 (2026-12-24)

- The proved reader also refuses a spec file with invalid UTF-8, and names the line. Endo 0.41.1 proved this version's reader and built this version.

## 0.41.1 (2026-12-24)

- An intent about a Rust file gets suggestions about crashes, endless loops and input size.

## 0.41.0 (2026-12-24)

- Endo verifies and builds itself. `endo endo.spec.json --build` proves that the reader never crashes on a file smaller than 64 MiB and refuses every larger one, then compiles Endo from the source it proved.

## 0.36.0 (2026-12-24)

- **Build** on a spec about Rust translates the file afresh, audits the theorems and compiles the same Rust with Cargo. It stops if the file is not the one that was proved or did not go into the program. The manifest records the digests.

## 0.30.0 (2026-12-24)

- Ctrl+R proves properties of a Rust file. The agent sees the Rust and its Lean translation, may add lemmas before each theorem, and repairs a proof up to eight times from Lean's errors. The Agent chat sees both too.

## 0.26.0 (2026-12-24)

- A spec can be about Rust. Name a `.rs` file beside the spec in the intent and press Ctrl+R: Endo translates it to Lean with Aeneas, and **Ctrl+D** checks theorems about it. When the file changes, its proofs need another check. The file may not use dependencies, and the first use builds Aeneas with Nix.

## 0.22.0 (2026-12-24)

- The code that first reads a spec file is proved never to crash: for every input it returns a verdict. `proofs/check` checks the proof, and [the spec format](docs/spec-format.md) says what it covers.

## 0.21.0 (2026-12-24)

- A `.spec.json` file of 64 MiB or more, one that nests more than 64 levels deep and one that is cut short are refused with a sentence that says so and the line, before Endo parses them.

## 0.20.2 (2026-12-22)

- Long replies in `endo agent` start expanded and wrap between words. Ctrl+O or a click on the heading folds them.
- `/update` installs the latest release from the chat and from the Agent input of the spec editor. Typing `endo update` or `endo update --staging` there does the same.
- `/changelog` shows what the recent releases changed, and `/changelog all` shows every one.
- Each release publishes its guide, spec format, architecture and changelog at `/docs/` on the site it installs from. Older versions stay available.

## 0.20.0 (2026-12-17)

- `endo lean repl` and `endo lean build` follow the choice in `endo setup`, so they also work with a local Lean. Local builds run in the background in `~/.endo/builds`.
- `endo run` formats its answer in a terminal: headings, bold text, math and highlighted code. A pipe or `NO_COLOR` still gets the Markdown.

## 0.19.0 (2026-12-17)

- Claude Code, Codex or a command of your own can answer instead of Functorial. `endo setup` chooses, and `/agents` switches during a conversation.
- Lean can run on your machine. Endo installs the toolchain and Mathlib, and stops Lean before it uses up your memory.
- The spec editor suggests requirements as you type the intent, shows blocked claims as a tree of wordings, and has slash commands such as `/fix`, `/reword` and `/explain` in the Agent input.
- Refinement recovers when a model hits its output limit, by splitting the task into smaller requests.
- `endo` without a file starts a new draft.
- Prompts in `endo agent` are kept per directory.

## 0.17.1 (2026-12-15)

- Editing the intent clears the previous verdict at once. The next refinement replaces or removes Lean declarations that lost their last link.
- **Run in shell** in the workflow runs the program you built and leaves a shell open beside it.

## 0.17.0 (2026-12-15)

- `endo` opens the spec editor, and `endo agent` opens the standalone chat.
- Ctrl+O starts a project or returns to an earlier one, with unsaved edits.
- Ctrl+R proposes properties and proves them one at a time. Specifications can stay partial.
- F10 shows the questions and replies of every branch.
- `endo package` runs a pinned nixpkgs tool on Linux.

## 0.16.9 (2026-12-15)

- The spec file format has a version number and a [description](docs/spec-format.md).

## 0.16.8 (2026-12-15)

- Click a Lean diagnostic to open its position in the Lean pane.
- A changed link can be applied to a file that already failed, if it adds no new failures.
- The architecture pages are generated from the source.

## 0.16.7 (2026-12-15)

- Drag the borders to resize panes. The split puts Lean on the left and Agent on the right.

## 0.16.6 (2026-12-15)

- The history view draws its branches more clearly.

## 0.16.5 (2026-12-15)

- Alt+F and Alt+B move by word. `ENDO_KEYMAP=vim` turns on Vim keys.

## 0.16.4 (2026-12-15)

- Lean and Agent share tabs, logs fold, and the history shows a preview of each revision.

## 0.16.3 (2026-12-15)

- The spec editor adds local intent suggestions and links between phrases and declarations.

## 0.16.2 (2026-12-15)

- Spec history is kept on your machine, and the spec chat follows the branch you are on.

## 0.16.1 (2026-12-14)

- The spec editor stays live while jobs run, and records every revision in a branching history.

## 0.16.0 (2026-12-14)

- A spec editor links natural-language intent to Lean.

## 0.15.1 (2026-12-14)

- Press 0 to 3 to rate an answer, or Esc to skip. Text is shared only after a preview and a separate yes.

## 0.15.0 (2026-12-14)

- Answers can be rated.

## 0.14.0 (2026-12-14)

- `endo lean repl` runs each input on the environment that the last one left, with highlighting, abbreviations and history.
- `endo lean build` starts, watches, lists and cancels builds of Lake projects.

## 0.13.2 (2026-12-14)

- The terminal interface shows the version.

## 0.13.1 (2026-12-14)

- `endo update --staging` installs the latest staging release after checking its SHA-256.

## 0.13.0 (2026-12-14)

- First release from this repository.
