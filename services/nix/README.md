# Nix verification service

Endo submits standalone verification jobs through the Functorial gateway.
The client needs no Nix installation or Docker daemon. The gateway change
lives in the infrastructure repository on `tobi/fun-74-nix-service`.

## Local service

Use a dedicated Docker daemon with Linux containers on arm64 or amd64,
volume subpath support, and working memory and PID limits. The host needs
a POSIX shell and curl. From the Endo repository, run

```sh
umask 077
mkdir -p target
export GATEWAY_NIX_TOKEN="$PWD/target/nix-service.token"
test -e "$GATEWAY_NIX_TOKEN" || openssl rand -hex 32 > "$GATEWAY_NIX_TOKEN"
cargo run --locked --release --example nix-service
```

The default bind address is `127.0.0.1:8892`. Configure the gateway with
`NIX_UPSTREAM=http://127.0.0.1:8892` on the same host and mount the same
dedicated secret file at its `GATEWAY_NIX_TOKEN` path. The gateway requires
its usual account and passport configuration. Requests use Lean eval
entitlements and rate limits. A gateway without the upstream returns 404.
Rotate the token by replacing the file on both sides.

Keep this internal listener private. It authenticates the gateway's bearer
secret and relies on the gateway for user authentication and billing access.
Use a protected transport between hosts if overriding `NIX_LISTEN`. The
service controls its Docker daemon. Use isolated worker hosts for untrusted
jobs and keep production credentials off them. Container limits alone do
not provide a hardened multi-tenant compute boundary. Review isolation,
quotas and network policy before enabling shared production traffic.

## Contract

`POST /lean/v1/nix/check` on the gateway forwards to `POST /v1/nix/check`.
The JSON request has two fields, for example
`{"tool":"z3","code":"(assert false) (check-sat)"}`. The other choices are
`rocq` (Coq-compatible source) and `dafny`. The limit is 64 KiB of code
and 128 KiB of JSON. Arbitrary commands, package URLs and flags are rejected.

- HTTP 202 means the worker is preparing a package. Endo retries with the
  same input. Only the package is queued. Source is discarded between tries.
- HTTP 200 returns `success` (checker exit status) and `output`. For Z3
  read the actual satisfiability result. No auxiliary result is a Lean proof.
- HTTP 503 indicates a busy worker or recent package resolution failure.
  HTTP 502 indicates a worker failure, timeout or excessive output.

The resolver checks Linux architecture, available memory and disk before
using [nix-portable](https://github.com/DavHau/nix-portable) v012. It pins
the binary hash, Debian image digest and nixpkgs revision. Set
`ENDO_NIX_PORTABLE` to an existing release file for an offline bootstrap
source. A cold package still requires network access. The service keeps
the shared package store in Docker volume `endo-nix-v012`. Run one resolver
per daemon. The first pull may take several minutes.

Only the resolver writes the store. Checks use an offline, unprivileged
container with a read-only store, a 128 MiB temporary filesystem, 1 CPU,
2 GiB of memory, 128 processes, a 35-second deadline and 32 KiB of output.
No project directory or gateway secret is mounted into the checker.

Run `cargo test --locked --example nix-service -- --ignored` to download
the three closures and exercise successful and unsuccessful checks.
