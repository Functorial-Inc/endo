# Working on Endo

README.md describes what Endo does. This file describes how to keep its architecture documentation true.

## Proofs

`proofs/` proves that the write order in `src/spec/commit.rs` is atomic. After changing that file, run `proofs/check --update`. After changing how `src/spec/project.rs` performs a step, compare it with `exec` in `proofs/SpecCommit/Atomic.lean`, which the proof assumes. `proofs/check` fails if the Lean model is out of date, a proof breaks, or a theorem uses an axiom beyond Lean's standard three.

## Architecture documentation

It is built in one direction. Change the first stage that is wrong and let the rest follow.

1. `// @arch` comments in `src/**/*.rs` and `services/nix/main.rs` say what the code is for and what it talks to.
2. `docs/architecture/**/*.md` is generated from them, with prose written by hand around the generated blocks.
3. `docs/architecture.html` is compiled from those pages. Never edit it.

### When you change Rust code

1. Read the `// @arch` comments in the code you touch. Update them in the same change.
2. Run `cargo run --example architecture`. It validates the comments, refreshes the pages and compiles the HTML.
3. Fix what it reports. Each error names a file and a line.
4. Read the diff of `docs/architecture/`. If the behavior changed, update the prose around the blocks too.
5. Before you finish, run `cargo run --example architecture -- --check`. It changes nothing, and fails if any stage is out of date.

Line numbers in the HTML move with the code, so step 2 is needed even when no comment changed.

### What to annotate

| Change | Annotation |
| --- | --- |
| New Rust file | `module`, on line 1. Required |
| Function that opens a file, starts a process, listens, or names a gateway route | `node` and `io`. Required |
| Function or type that another module relies on, or that explains the design | `node` |
| New service, program or file that Endo depends on | `external`, once, beside the code that owns it |
| New or reordered exchange with something outside | `step`, beside each call |
| New state, or a new way between states | `state`, beside the assignment |

Leave small helpers alone. The call graph finds them anyway, and draws a path through them as a dashed arrow.

### Annotation grammar

One annotation per line, as a plain `//` comment. Never use `///`: clap prints doc comments in `--help`. Put an annotation for an item above its doc comment and attributes. Put `step` and `state` inside the function, directly above the line that does it.

```text
// @arch module LAYER: ROLE
// @arch node: PURPOSE
// @arch external ID: NAME · WHAT IT IS
// @arch io EXTERNAL: WHAT CROSSES
// @arch calls: path::one, Type::two · WHY THE SCANNER MISSES THEM
// @arch sequence ID: TITLE
// @arch step ID NUMBER: FROM -> TO: MESSAGE
// @arch step ID NUMBER: FROM --> TO: REPLY
// @arch step ID NUMBER: loop|opt|alt|else CONDITION
// @arch step ID NUMBER: end
// @arch step ID NUMBER: note WHO: TEXT
// @arch states ID: TITLE
// @arch state ID: FROM -> TO: EVENT
```

- `LAYER` is one of
  - `entry`: parses the command line
  - `ui`: draws the terminal and reads keys
  - `core`: decides what happens
  - `remote`: talks to a network service
  - `local`: touches files, processes or the ledger on this machine
  - `service`: runs as a separate program
- `FROM`, `TO` and `WHO` are a module path such as `spec::view`, or an `external` ID. One end of every arrow must be the module the comment is in, or a parent of it.
- Steps are sorted by `NUMBER` across files. Leave gaps of 10 so that one can be added later.
- `sequence` and `states` go above the function that owns the flow. The start of a state machine is `[*]`.
- Call edges, environment variables and source locations are found by scanning. Do not write them down. Use `calls` only for an edge that is missing, such as a value bound by a `match`.

Write a purpose as one short sentence with no final period. Say what the code is for, or what would surprise a reader. Do not repeat its name. Describe what the code does now, not what changed.

### Writing the pages

- Write outside the `<!-- arch:begin … -->` and `<!-- arch:end … -->` markers. Text between them is replaced.
- Put Rust names in backticks with enough of the path to be unique, such as `Agent::turn` or `auth::clean`. The compiler links them to the line that defines them, and rejects a `::` name that no longer exists.
- Tag a code block `rust` or `lean` to colour it. Keep blocks short, and prefer a link to copied Rust: nothing checks that a block still matches the code.
- A new sequence, state machine or module gets its page on the next run. Add a paragraph above the diagram that says what the diagram cannot.
- When a page loses its last annotation, the compiler asks you to delete the file.
- A page with no markers is yours alone. It is compiled into the HTML as it is.

### Compiling the HTML

`cargo run --example architecture` does this after it refreshes the pages. The result is one file with no network access, so it opens from disk. The compiler is in `examples/architecture/`:

- `source.rs` scans Rust for items, types and calls.
- `notes.rs` parses and validates the annotations.
- `pages.rs` writes the generated blocks.
- `html.rs` turns the pages into HTML and links the code spans.
- `code.rs` colours Rust and Lean. Lean goes through Endo's own `src/tui/highlight.rs`, and both use the palette in `src/tui/theme.rs`, which `tui.rs` compiles in. Change a colour or a Lean keyword there and the pages follow.
- `template.html` holds the styles and draws the diagrams. It reads only the Mermaid that `pages.rs` writes, so extend both together.

Run `cargo test --example architecture` after changing any of them.
