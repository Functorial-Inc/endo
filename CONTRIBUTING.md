# Contributing

You need a current stable Rust toolchain. `cargo run` starts Endo, and `endo setup` picks Claude Code, Codex or Functorial.

Before you open a pull request:

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo run --example architecture        # refresh the architecture pages
cargo run --example architecture -- --check
```

- Describe what a user will notice under `## Unreleased` at the top of [CHANGELOG.md](CHANGELOG.md). Add that heading if it is missing. A release needs it.
- [AGENTS.md](AGENTS.md) explains the `// @arch` comments. Every Rust file needs one.
- After changing `src/spec/commit.rs` or `src/spec/read.rs`, run `proofs/check --update`.
- `expect -f scripts/spec-smoke.exp` drives the editor in a real terminal after `cargo build`.
- Tests never need an account. The ignored ones say what they need, such as Nix or Lean on the PATH.

Contributions are accepted under the [Apache License 2.0](LICENSE).
