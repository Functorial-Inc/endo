# The Endo spec format

Versions 1 and 2 · draft

An Endo spec is one JSON file, with a name ending in `.spec.json`. It holds an
intent in natural language, the Lean 4 code that interprets it, and the links between
them. A link says: this phrase of the intent means this declaration. It records
an interpretation to review. It is not evidence that the interpretation is
right, and a file that compiles does not make it so.

Endo owns the links. It rebuilds them on every edit and writes them on every
save. Other programs should read them, and leave writing them to Endo.

## Example

```json
{
  "version": 1,
  "id": "double",
  "spec": "Double a natural number. Check that zero stays zero and prove the result is even.",
  "lean": "def twice (n : Nat) : Nat :=\n  n + n\n\nexample : twice 0 = 0 := by -- @spec zero stays zero\n  rfl\n\ntheorem twice_even (n : Nat) : ∃ k, twice n = k + k := by -- @spec even\n  exact ⟨n, rfl⟩",
  "bindings": [
    {
      "origin": "user",
      "start": 0,
      "end": 6,
      "exact": "Double",
      "interpretation": "Add the number to itself",
      "language": "lean",
      "declaration": "twice",
      "kind": "def",
      "line": 1,
      "review": false
    },
    {
      "origin": "comment",
      "start": 36,
      "end": 51,
      "exact": "zero stays zero",
      "language": "lean",
      "declaration": "example",
      "kind": "example",
      "line": 4,
      "header": "example : twice 0 = 0 := by -- @spec zero stays zero",
      "review": false
    },
    {
      "origin": "comment",
      "start": 76,
      "end": 80,
      "exact": "even",
      "language": "lean",
      "declaration": "twice_even",
      "kind": "theorem",
      "line": 7,
      "review": false
    }
  ]
}
```

## Document

| Field | Type | Meaning |
| --- | --- | --- |
| `version` | integer | 1 for plain documents, 2 with progress, 3 with a workflow. Absent before Endo 0.16.9 |
| `id` | string | A name chosen by the author. May be empty |
| `spec` | string | The intent. Required |
| `lean` | string | One standalone Lean 4 file. May be empty |
| `bindings` | array | The links, ordered by `start`. Absent when there are none |
| `progress` | object | Proposals and last check in versions 2 and 3 |
| `workflow` | object | Last refinement, check, lowering or build in version 3 |

A file has to be smaller than 64 MiB, and its lists and objects may nest 64 deep.
Endo checks both, and that the file is one JSON value, before it parses anything.

Endo refuses a file with a higher `version` than it knows. It drops fields it
does not know when it saves.

## Partial specifications

See [a saved draft](../examples/partial.spec.json). Under `progress`, `intent_hash`
is the SHA-256 digest of the exact UTF-8 intent in lowercase hex. Each entry
in `goals` pairs an exact `phrase` with a proposed `property` and either a
unique `theorem` name or a `question`. Optional `blockers` maps theorem
names to reasons for deferring a proof. Chat can address them while
refinement continues with independent properties. Optional `remedies` maps the
same names to up to three `wordings` that could replace the phrase, and to
`evidence`: text that occurs once in the Lean source, paired with what it shows.

Optional `inspection` pairs the source digest with a review of the existing
program and its bindings. The editor hides these notes when intent or source
changes. Review notes provide guidance and carry no proof evidence.
The optional `bindings_reviewed` flag records whether inspection looked for
new links. The next refinement revisits a saved inspection that lacks this flag.

Optional `evidence` records the SHA-256 `lean_hash`, environment key `env`,
whole-file verdict `compiled` and one-based lines accepted in a `subset`
after a failure. A worker memory stop records `end` as `memory`, `compiled` as
`null` and an empty subset. A changed intent makes the proposals stale. Changed Lean
or a different environment invalidates the verdict. A checked row needs
a unique named theorem or lemma linked to the exact phrase. The author
still decides whether its statement covers the requirement. A cached
verdict is editable data. Export checks the source again, requires
at least one linked theorem and inspects those
theorems' axiom reports for dependencies beyond `propext`, `Quot.sound`
and `Classical.choice`. A native executable also requires `main`. Other proposals can remain open. Export neither
runs the code nor guarantees that the IO wrapper implements the intent.

For one headless refinement, pipe a spec to `endo --batch`. The JSON
report includes derived `goals`, a suggested `next` step, diagnostics and a
complete `document` for the next round. A clarification-only round has no
compiler evidence. A successful process exit indicates a report was produced.

## Specs about Rust

The first line of `lean` can name a Rust file, relative to the spec, and the SHA-256 digest of
its content:

```lean
import Model -- @rust src/spec/read.rs sha256:3f…
```

`Model` is the translation of that file by Charon and
[Aeneas](https://github.com/AeneasVerif/aeneas), at a pinned commit. In it a panic, an arithmetic
overflow and an index out of bounds are values other than `ok`, and so is a loop that does not end.
Endo writes the line when the intent names a `.rs` file that exists and `lean` is empty, and
updates the digest before each refinement and check. The digest is part of the Lean, so the rules
above make earlier verdicts stale when the Rust changes.

The file has to be a complete crate by itself, without dependencies. Translations are kept in
`~/.endo/aeneas/`, and these specs are always checked on this machine, with Lean 4.36.0. The proofs
assume that `rustc`, Charon and Aeneas are correct.

## Workflow and local files

The workflow records stages visited, a snapshot digest, claim outcomes, diagnostics
and an optional error. Optional `pending` records a requested `C` or `Binary`
output during recovery. A successful build or an intent edit clears it.
The digest covers intent, source, bindings, progress and
Lean environment. A changed digest hides earlier results in the diagram. A local
build also records the relative directory name, audited theorems, binary flag
and manifest digest. The checker, local or remote, keeps its own evidence.

Saving or synchronizing a spec and completing a refinement publish a snapshot
in `<spec>.artifacts/<digest>/`. The digest covers the document and environment.
Each directory contains intent.md, obligations.json, manifest.json and Main.lean
when source exists. Treat these files as private. Edit the spec itself. Endo
refuses to overwrite modified copies. The portable JSON remains authoritative.
The history proof covers JSON replacement and database writes. A failed save
can leave a complete unreferenced artifact directory.

Local builds under `<spec>.artifacts/builds/` retain exact source, emitted C,
axiom diagnostics and a manifest with hashes and open obligations. Keep the
directory beside the spec when moving it. Build accepts partial coverage.
Check the statements and remaining obligations before relying on a result.

For a spec about Rust the build directory holds `app`, the Rust as `source.rs`, its translation as
`Model.lean`, the spec's `Main.lean`, the axiom report and the manifest. Its `rust` object has the
`file`, its `sha256` and the `model_sha256`. Endo translates the file again for each build and
compares the result with the saved translation. It reads Cargo's dep-info to see that the file went
into the program.

## Link

| Field | Type | Meaning |
| --- | --- | --- |
| `origin` | string | Who made the link: `user`, `comment` or `name`. Absent means `user` |
| `start`, `end` | integer | The phrase's range in `spec`, with `end` excluded |
| `exact` | string | The phrase itself |
| `interpretation` | string | What the user said the phrase means. Optional |
| `language` | string | Always `lean` for now |
| `declaration` | string | The declaration's name as written, or its kind if it has none |
| `kind` | string | `def`, `theorem`, `lemma`, `example`, `structure`, `class`, `inductive`, `instance`, `abbrev`, `opaque` or `axiom` |
| `line` | integer | The 1-based line in `lean` where the declaration starts. Present only while the link holds |
| `header` | string | The declaration's first line, if it has no name. Optional |
| `review` | boolean | The phrase changed or is missing, so a person should look again |

Offsets count Unicode scalar values, not bytes or UTF-16 units. `∀` counts as
one. In Python, `spec[start:end] == exact`. In JavaScript, index
`Array.from(spec)`.

A phrase may link to several declarations, and a declaration to several phrases.
Each pair is a separate link.

**A link holds if and only if `line` is present.** Then these are all true:

- `review` is false.
- The text of `spec` from `start` to `end` equals `exact`.
- A declaration with that `kind` and `declaration` starts at `line`.

## Origins

**`comment`** links come from the Lean file. A declaration's first line may end
with `-- @spec` and a phrase. Every literal, case-sensitive occurrence of that
phrase in the intent gets a link. If the intent does not contain the phrase,
Endo writes one link with `start` and `end` 0, `review` true and no `line`.

**`name`** links cover declarations without such a comment. Every mention of the
declaration's name as a whole word in the intent gets a link.

**`user`** links are made by a person in the editor, or by the agent through its
linking tool. They follow a declaration that is only renamed. They are the only links that the text does not determine, so
they cannot be recovered if they are deleted from the file.

A `user` link takes the place of a derived link with the same phrase range and
declaration. One with an `interpretation` also takes the place of every other
link on that range.

## Keeping links current

Endo recomputes active `comment` and `name` links from the text. Editing intent
leaves Lean untouched until refinement. A comment remains linked while its
quote occurs anywhere. If the last occurrence disappears, the old comment
identifies the stale declaration. For a previously linked name with no
remaining links, Endo keeps one `name` record with `review` true, zero offsets
and no `line` so review can find it after reopening the draft.

Refine and Reinspect refresh changed intent. They replace or remove declarations
whose links all went stale, then derive fresh links from the new Lean and
check the file. If another binding still holds, Endo keeps the declaration
and removes only the stale link or obsolete comment. Unlinked helpers stay
in place. Editing a comment changes its link without changing intent.

When intent grows, inspection considers uncovered property quotes and the
editor's suggested terms. A new link to an existing definition uses a unique
quote and a `user` record, as with Agent links. A new definition gets a
`comment` link. Neither action marks a proposed theorem checked.

`user` links follow edits:

| Change | Result |
| --- | --- |
| Intent edited before the phrase | `start` and `end` move |
| A single edit changes both sides of a unique intact phrase | The link moves with the phrase |
| Intent edited inside the phrase | `review` becomes true and `line` is removed |
| Lean edited elsewhere | `line` moves |
| Declaration renamed or removed, or its name is now ambiguous | `line` is removed |

Endo never assigns a user's interpretation to a different phrase. Stale
links appear in **Links** until repaired or removed. Refresh retires stale
quotes when their declaration can be identified unambiguously. Missing
or ambiguous targets still need manual review.

A program that edits `spec` or `lean` itself leaves the links out of date. Run
this afterwards:

```sh
endo endo.spec.json --sync
```

It recomputes the links without changing `spec` or `lean`, needs no network, and
does nothing if they are current. It cannot move `user` links across an edit it
did not see: one whose phrase is no longer at its offsets loses its `line`.

## History

The JSON file holds the current version only. The project database, one SQLite
file per spec path in `~/.endo/projects/`, holds every revision. Each revision
stores the whole document, so undo and checkout restore the links with the text
they belong to. The history preview in **Ctrl+H** shows how links changed.
The database also remembers each revision’s last tab, focused editor, Lean
split and pane sizes. Adjusting the layout leaves the JSON and undo stack unchanged.

If a saved JSON file is missing, **Ctrl+O** hides its project and the database
stays. If you open a file at a path with no history, and its content matches the
last export of a hidden project, Endo moves that history to the new path. A file
edited outside Endo after it was moved does not match and starts a new history.
Neither does a copy, while the original is still in place.

Revisions recorded before version 1 contain only `user` links. Endo derives the
others from that revision's own text when it reads it, and leaves the stored row
as it was.

When Endo opens a file, it compares it with its last export, ignoring
differences in derived links. If `spec`, `lean`, `id` or a `user` link differs,
the file becomes a new revision named **External edit**.

### Atomic changes

A change to the intent, the Lean, the links and the history happens whole or not
at all, whenever Endo stops:

- **An edit** is one database transaction. It stores the whole document in one
  revision and moves the head.
- **A save** touches the database and the JSON file. Endo first records in the
  database what it is about to write, then renames a complete file over the old
  one, then records that it was saved. If it stops in between, the next open
  finishes the save or forgets it, depending on whether the file was replaced.

`src/spec/commit.rs` decides the order of these writes and the repair.
[`proofs/`](../proofs/SpecCommit/Atomic.lean) translates that file to Lean with
[Aeneas](https://github.com/AeneasVerif/aeneas) and proves, for a stop after any
step:

| Theorem | Says |
| --- | --- |
| `history_atomic` | A change to the history leaves the old state or the new one |
| `export_atomic` | So does a save, once the project is opened again |
| `recovery_restarts` | The repair can itself be interrupted |
| `never_torn` | No revision mixes the intent, Lean or links of two versions |
| `revisions_kept` | Earlier revisions survive every operation. Only amending replaces one, the revision being typed |
| `outside_edit_kept` | A file that another program changed becomes a revision |

The proof assumes what it cannot see:

- SQLite commits a transaction whole, and the file system renames a file whole.
- `src/spec/project.rs` does what each step says. A test stops it before every
  step, with a real database and file, and compares the result.
- Writes reach the disk in order. This holds when the process dies. When the power
  fails, it depends on the drive: SQLite does not force macOS drives to flush.
- Charon, Aeneas, `rustc` and the Lean kernel are correct.

It says nothing about whether the links in a document are the right ones. Tests
cover how they are computed. Run `proofs/check` to check the proof.

## The reader

[`src/spec/read.rs`](../src/spec/read.rs) decides whether a file is one JSON value within the
limits. [`proofs/`](../proofs/SpecRead/Reader.lean) translates it to Lean and proves:

| Theorem | Says |
| --- | --- |
| `never_crashes` | Every input gets a verdict. The reader never panics, overflows, reads out of bounds or runs forever |
| `accepted_is_small` | An accepted file is smaller than 64 MiB |
| `check_spec` | A refusal names a position inside the file |

The proof covers the reader alone. `serde_json` and the code that computes links run after it, and
tests cover those. It does not cover memory or time: a file with a million links takes minutes.
A test compares the reader with `serde_json` on tens of thousands of altered files.

## Older files

A file without `version` is valid. Its links are all `user` links. Endo adds the
others when it opens the file, marks the document unsaved, and writes them on the
next **Ctrl+S**. `--sync` does the same without opening the editor.

Endo 0.16.8 and earlier ignore `version`, `origin` and `line`. If one of them
saves a version 1 file, it drops those fields, and the derived links then read as
`user` links.

## Limits and open questions

- The declaration index reads lines, not Lean syntax. It sees declarations that
  start at column zero, and misses those behind an attribute on the same line.
- An `-- @spec` comment on any other line, such as `namespace X`, makes no link and
  is not reported.
- Names are compared as written. Two namespaces that each declare `x` make a
  `user` link to `x` ambiguous.
- Links point at whole declarations, not at a hypothesis or a subterm.
- Should a link record whether its declaration compiled, and with which Lean
  environment? Today only the project database knows that.
- Should `user` links also follow a rewording? Today they are flagged for review.
