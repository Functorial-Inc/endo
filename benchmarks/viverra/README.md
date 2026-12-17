# Partial specification benchmark

These 17 tasks come from Appendix A of [Wu et al., VIVERRA, v2](https://arxiv.org/pdf/2605.14972v2).
Use Node for the development runner. The first command checks fixture hashes offline.
The next two use the models and the Lean that `endo setup` chose, and count
against that account or subscription.

```sh
node benchmarks/viverra/run.mjs --check
ENDO=target/debug/endo node benchmarks/viverra/run.mjs bubblesort 2 > target/bubblesort.jsonl
ENDO=target/debug/endo node benchmarks/viverra/run.mjs all 3 > target/suite.jsonl
```

Each task starts with the text alone. Each round sends the previous document
to `endo --batch`, up to the specified limit (default one). The runner
checks that intent and earlier code survive, records counts by state and
retains each report for inspection. A failed check, exhausted goals or lack
of progress ends the task. Infrastructure errors set a failing exit status.
The runner never executes generated programs.

Compare runs at the same round limit. Count tasks with a compiling file
and a linked theorem, inspect open questions, and review the actual statements.
For bubble sort, check ordering and preservation separately. A constant empty
array can be sorted while losing the input. A model that proposes fewer goals
can inflate a percentage, so inspect missing requirements too.

The manifest preserves Table 1 reference data in order of sites, verified,
conditional, unresolved, model seconds and verification seconds. These are
bounded C results and cannot be compared directly to Lean theorem counts.
Only task text enters prompts. Page numbers and headings were removed,
line breaks in split words and the UTC offset were repaired, and
`sort_time_stamp` became `sort_timestamp`. The printed “rite” typo remains.

## License of the tasks

The task texts in `tasks/`, and the copy in `bubblesort.spec.json`, are adapted from
Haoze Wu, Rocky Klopfenstein, Keith Farkas and Nina Narodytska,
[*VIVERRA: Text-to-Code with Guarantees*](https://arxiv.org/abs/2605.14972v2), under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). The edits are listed
above. They and the reference data in `manifest.json` stay under that license. The
rest of this repository is under the Apache License 2.0.

## Worked example

[Bubble sort](bubblesort.spec.json) is a manually repaired draft from a live
run. The unassisted run failed on a parser type mismatch and exhausted the
proof output limit. The example fixes the parser and adds proofs that every
result is a permutation of its input and that the sample yields the expected
list and four swaps. General ordering and seven other proposals remain open.
The runner never feeds the worked example to the model.

```sh
endo benchmarks/viverra/bubblesort.spec.json --export Bubble.lean
printf '5 5 1 4 2 8\n' | lean --run Bubble.lean
```
