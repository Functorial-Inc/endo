# Viverra in Endo

A bounded review answers one question at a time. Does this C predicate hold at this site in the instrumented, reduced model under the recorded assumptions? The user’s intent, proposed properties, mappings, solver results and human mapping decision stay separate in [endo.spec.json](endo.spec.json). They do not affect the Lean check.

## Run it

From the repository root, with Rust dependencies already cached, the following command exercises frozen replay, synthetic verifier edge cases, the terminal review, spec persistence and native C smoke tests. The smoke tests use the C compiler on the developer’s PATH and run only the checked-in fixture.

```sh
cargo test --locked --offline viverra
```

With Endo installed, replay needs neither a compiler nor a network connection. Inspect a conditional query and its standalone counterexample with the second command.

```sh
export ENDO_VIVERRA=1
endo viverra --replay c6f8159ebf3e2c5bab099ab422a50546
endo viverra --replay 751856bb55c0b3981463c849c1af1d5c --inspect 2
endo viverra --replay 0801fe9e60fabc208d73c7a48806c198
```

For new local checks, run the frozen Bubble Sort and two test-only controls.

```sh
endo viverra bubblesort --spec endo.spec.json
endo viverra control
endo viverra conditional
```

The optional `--spec` creates a file or updates a matching intent after checking that the file stayed unchanged. Every run has a private directory under `.endo/viverra/<run>/` with its own spec on completion. Keep this directory private. The files can contain source, prompts and witness values. Run from a trusted project. Interrupted jobs leave an incomplete manifest. To inspect a new run, use its ID from that project.

Use a signed-in Endo account for generation. Each uncached request uses the configured gateway and normal account billing. The second command attempts all 17 tasks sequentially, so it can take substantially longer. Both write JSON to stdout and progress to stderr. A failed or unsupported task remains in the output and makes the process exit nonzero. A completed benchmark does not certify the whole task.

```sh
endo viverra bubblesort --live --k 5 > bubble.json
endo viverra all --live > suite.json
```

For an editor run, open `endo spec benchmarks/viverra/endo.spec.json`, press **Ctrl+V**, then **F** for the frozen task or **G** for generation from the current intent. Reopen **Ctrl+V** after completion. Scroll with the arrow or page keys. **A** accepts the proposed links as a group and **R** rejects them. Neither changes solver results. **Esc** returns to editing and **Ctrl+S** saves. An intent change makes the old review stale. Use **Ctrl+O** to revisit a previous revision.

## Toolchain

On first use, Endo fetches checksum-pinned tools into `~/.endo/tools`. It does not install a system profile or change shell startup files.

- On Linux x86-64 and arm64, Endo bootstraps static Nix 2.35.6 from the Nix binary cache and uses a [local chroot store](https://nix.dev/manual/nix/2.36/store/types/local-store) in `~/.endo/root`. The host must allow unprivileged user and mount namespaces. Nix resolves GCC, Clang, CBMC and bubblewrap from the pinned nixpkgs revision. The checker runs inside bubblewrap. For an explicit package invocation, try `endo package hello` or `endo package gcc -- gcc --version`. Explicit commands run with your permissions. The chroot store alone does not sandbox them.
- On Apple Silicon macOS, Endo extracts the CBMC 6.11.0 binary from a pinned Nix archive. Zig 0.15.2 supplies Clang and C headers. Endo starts them with a cleared environment and a macOS sandbox profile. The Linux package command is unavailable. Intel macOS has replay only.
- The flake records the nixpkgs baseline for developers. End users need no separate Nix installation. Local checker isolation is distinct from the existing gateway-backed `nix_check` agent tool.

## Interpretation and comparison

[comparison.json](comparison.json) records the actual measurements on Apple Silicon. All recorded checks used a **degraded single-CBMC profile** with the default backend. No ESBMC or Bitwuzla portfolio results are claimed. The Linux VM fetched the private store but refused the namespace mount. The Linux execution path remains unverified. [replay.json.zst](replay.json.zst) contains recorded fixture and benchmark outputs with host paths and unused AST metadata removed. It includes no account data. Replay reconstructs the order and queries and decodes the property tables. It does not rerun solvers.

| Run | Verified | Conditional | Falsified | Unknown |
| --- | ---: | ---: | ---: | ---: |
| Frozen Bubble Sort | 10 | 0 | 0 | 0 |
| Generated Bubble Sort, partly cached | 12 | 0 | 0 | 0 |
| Editor, cached generation and fresh checks | 12 | 0 | 0 | 0 |
| Shared cap reduced to 5 | 1 | 0 | 0 | 0 |
| Same check with cap 100 | 0 | 0 | 1 | 0 |
| Conditional example | 0 | 1 | 1 | 0 |

The model starts at main. Each supported integer read can fail or yield an arbitrary signed int. A failed read returns zero. The model ignores output and returns zero from the output stub. It omits byte-level parsing, EOF distinctions, out-of-range decimal conversion, library errors and actual display. The control uses that same signed-int reader with a positive range guard. For each target Endo neutralizes other candidates and tries the target alone, then under **all** earlier sites if needed. Each target shares 60 seconds across the two attempts. A separate deliberate false assertion must fail to witness reachability before a result appears as a fact. Calibration requires a loop with k iterations to fit and one with k+1 to trigger unwinding. CBMC receives k+1 to include the final guard. The review uses exact predicates and a comment overlay. The original source is preserved.

The frozen model checks adjacent ordering and equal occurrence counts independently. It bounds the number of swaps. It leaves exact swap accounting, pass formatting and the original 6–100 element domain open. The generated model checks only the last pair at the final output site. It does not establish global sortedness or multiset preservation. More verified sites can still mean weaker coverage. The conditional control retains a counterexample to the second check when the first check is absent. The cap control demonstrates why a reduced result cannot transfer automatically.

## Inputs and limitations

The [manifest](manifest.json) contains SHA-256 hashes and reference arrays in the order sites, V, C, U, LLM seconds, verification seconds. The paper combines refuted and unknown sites into U. Endo separates them and counts infrastructure failures separately. Task text comes from Appendix A of [Wu et al., VIVERRA: Text-to-Code with Guarantees, v2](https://arxiv.org/pdf/2605.14972v2). Page numbers and task headings were removed, split words and the UTC offset token rejoined, and the filename sort_time_stamp normalized to sort_timestamp. The printed “rite” typo in log_timestamp_filter is retained. Table 1 numbers never enter prompts.

The live profile uses Ergo, a compact checklist and line-addressed insertions. It accepts a restricted C11 subset with braced insertion sites, direct calls, numeric cap macros and one integer per scanf. It does not cover every Appendix A input format. Mapping is a proposal. The tool does not validate completeness of the English requirements, prove reduction equivalence, or translate predicates into stronger prose. The recorded comparison covers Bubble Sort and controls only. It is not a reproduction of the paper’s 17-task experiment.
