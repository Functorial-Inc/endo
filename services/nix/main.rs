// @arch module service: Run Z3, Rocq and Dafny in locked-down containers for the gateway
//! Private upstream for the gateway. Never expose this listener directly to clients.
use anyhow::{ensure, Context, Result};
use axum::{
    body::Bytes,
    extract::DefaultBodyLimit,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, path::PathBuf, process::Stdio, sync::Arc, time::Duration};
use subtle::ConstantTimeEq;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::{Mutex, Semaphore},
    time::timeout,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    tool: String,
    code: String,
}

// @arch node: A resolved store path, or when resolving failed
// @arch states verifier-package: Checker package in the Nix service
enum Package {
    Ready(String),
    Failed(std::time::Instant),
}

struct Service {
    packages: Mutex<HashMap<&'static str, Package>>,
    resolver: Arc<Mutex<()>>,
    checks: Semaphore,
    token: PathBuf,
}

fn verifier(name: &str) -> Option<(&'static str, &'static str)> {
    match name {
        "z3" => Some(("z3", r#"exec "$1/bin/z3" -in -smt2"#)),
        "rocq" => Some(("coq", r#"cat > Main.v && exec "$1/bin/coqc" Main.v"#)),
        "dafny" => Some((
            "dafny",
            r#"cat > Main.dfy && exec "$1/bin/dafny" verify Main.dfy"#,
        )),
        _ => None,
    }
}

// @arch node: Build or download a checker into the Nix store
// @arch external docker: Docker · Runs the resolver, and every checker without a network
// @arch io docker: resolve.sh, the only step with a network or a writable store
async fn resolve(package: &str) -> Result<String> {
    // @arch step nix-check 50: nix_service -> docker: resolve.sh, in the background
    let output = Command::new("sh")
        .args(["-ec", include_str!("resolve.sh"), "resolve", package])
        .kill_on_drop(true)
        .output()
        .await?;
    ensure!(output.status.success(), "package unavailable");
    let path = String::from_utf8(output.stdout)?.trim().to_owned();
    let leaf = path
        .strip_prefix("/nix/store/")
        .context("missing store path")?;
    ensure!(
        !leaf.is_empty() && !leaf.contains('/') && !leaf.contains(char::is_whitespace),
        "invalid store path"
    );
    Ok(path)
}

// @arch node: Run one checker, offline, read-only and with limits
// @arch io docker: docker run --network=none --read-only, source on stdin
async fn run(path: &str, script: &str, code: String) -> Result<Value> {
    // No Docker socket, network, resolver home, client flags, or writable store.
    // Both the container and its caller impose deadlines, even on cancellation.
    // @arch step nix-check 90: nix_service -> docker: run the checker, source on stdin
    let mut child = Command::new("docker")
        .args([
            "run",
            "--rm",
            "-i",
            "--network=none",
            "--read-only",
            "--cap-drop=ALL",
            "--security-opt=no-new-privileges",
            "--user=65534:65534",
            "--memory=2g",
            "--memory-swap=2g",
            "--cpus=1",
            "--pids-limit=128",
            "--log-driver=none",
            "--tmpfs=/tmp:rw,nosuid,nodev,size=128m,mode=1777",
            "--workdir=/tmp",
            "-e",
            "HOME=/tmp",
            "-e",
            "DOTNET_CLI_TELEMETRY_OPTOUT=1",
            "--mount",
            "type=volume,src=endo-nix-v012,dst=/nix,volume-subpath=.nix-portable/nix,readonly",
            "debian@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e",
            "timeout",
            "-k",
            "2",
            "35",
            "sh",
            "-ec",
            &format!("exec 2>&1; {script}"),
            "check",
            path,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap().take(32769);
    let mut buf = Vec::new();
    let write = async move { stdin.write_all(code.as_bytes()).await };
    tokio::try_join!(write, stdout.read_to_end(&mut buf))?;
    ensure!(buf.len() <= 32768, "too much output");
    // @arch step nix-check 100: docker --> nix_service: exit status and output
    let status = child.wait().await?;
    ensure!(
        !matches!(status.code(), None | Some(124..=127 | 137)),
        "worker unavailable"
    );
    Ok(json!({"success":status.success(),"output":String::from_utf8_lossy(&buf)}))
}

fn response(status: StatusCode, body: Value) -> Response {
    (
        status,
        [
            ("content-type", "application/json"),
            ("cache-control", "no-store"),
        ],
        body.to_string(),
    )
        .into_response()
}

// @arch node: Authenticate the gateway, then run the checker or start preparing it
// @arch io gateway: Serves POST /v1/nix/check to the gateway
async fn check(service: Arc<Service>, headers: HeaderMap, body: Bytes) -> Response {
    let token = tokio::fs::read_to_string(&service.token)
        .await
        .unwrap_or_default();
    let token = token.trim();
    let bearer = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .unwrap_or("");
    if token.len() < 32 || !bool::from(token.as_bytes().ct_eq(bearer.as_bytes())) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    // @arch step nix-check 20: gateway -> nix_service: POST /v1/nix/check with the service token
    let Ok(req) = serde_json::from_slice::<Request>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some((pkg, script)) = verifier(&req.tool) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if req.code.trim().is_empty() || req.code.len() > 65536 {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let path = match service.packages.lock().await.get(pkg) {
        Some(Package::Ready(path)) => Some(path.clone()),
        Some(Package::Failed(at)) if at.elapsed() < Duration::from_secs(60) => {
            return StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
        _ => None,
    };
    let Some(path) = path else {
        // A cold pull can outlast the gateway timeout. Only resolve a package,
        // never queue the submitted code or run it after the client leaves.
        // @arch step nix-check 40: alt the package is not ready
        // @arch state verifier-package: Unknown -> Resolving: first request
        let owner = service.clone();
        if let Ok(permit) = service.resolver.clone().try_lock_owned() {
            tokio::spawn(async move {
                let _lock = permit;
                if matches!(
                    owner.packages.lock().await.get(pkg),
                    Some(Package::Ready(_))
                ) {
                    return;
                }
                let package = match resolve(pkg).await {
                    // @arch state verifier-package: Resolving -> Ready: store path found
                    Ok(path) => Package::Ready(path),
                    Err(e) => {
                        eprintln!("Resolver failed for {pkg}: {e}");
                        // @arch state verifier-package: Resolving -> Failed: resolver error
                        // @arch state verifier-package: Failed -> Resolving: a request after 60 s
                        Package::Failed(std::time::Instant::now())
                    }
                };
                owner.packages.lock().await.insert(pkg, package);
            });
        }
        // @arch step nix-check 60: nix_service --> gateway: 202 preparing
        return response(StatusCode::ACCEPTED, json!({"preparing":true}));
    };
    // @arch step nix-check 80: else the package is ready
    let Ok(_slot) = service.checks.try_acquire() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    match timeout(Duration::from_secs(50), run(&path, script, req.code)).await {
        // @arch step nix-check 110: nix_service --> gateway: 200 with success and output
        // @arch step nix-check 120: end
        Ok(Ok(result)) => response(StatusCode::OK, result),
        _ => response(
            StatusCode::BAD_GATEWAY,
            json!({"error":"checker unavailable"}),
        ),
    }
}

// @arch node: Listen for the gateway on a private address
// @arch io gateway: Listens on NIX_LISTEN
#[tokio::main]
async fn main() -> Result<()> {
    let token = PathBuf::from(std::env::var("GATEWAY_NIX_TOKEN")?);
    ensure!(
        std::fs::read_to_string(&token)?.trim().len() >= 32,
        "service token too short"
    );
    let service = Arc::new(Service {
        checks: Semaphore::new(1),
        token,
        packages: Default::default(),
        resolver: Default::default(),
    });
    let app = Router::new()
        .route(
            "/v1/nix/check",
            post(move |headers, body| check(service, headers, body)),
        )
        .layer(DefaultBodyLimit::max(128 * 1024));
    let listener = tokio::net::TcpListener::bind(
        std::env::var("NIX_LISTEN").unwrap_or_else(|_| "127.0.0.1:8892".into()),
    )
    .await?;
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn reject_unauthorized_and_non_catalog_input_before_resolution() {
        let dir = tempfile::tempdir().unwrap();
        let token = dir.path().join("token");
        let secret = "x".repeat(32);
        std::fs::write(&token, &secret).unwrap();
        let s = Arc::new(Service {
            token,
            packages: Default::default(),
            resolver: Default::default(),
            checks: Semaphore::new(1),
        });
        let mut h = HeaderMap::new();
        assert_eq!(
            check(s.clone(), h.clone(), Bytes::new()).await.status(),
            401
        );
        h.insert("authorization", format!("Bearer {secret}").parse().unwrap());
        for body in [
            json!({"tool":"shell","code":"x"}),
            json!({"tool":"z3","args":[],"code":"x"}),
            json!({"tool":"rocq","code":""}),
        ] {
            assert_eq!(
                check(s.clone(), h.clone(), Bytes::from(body.to_string()))
                    .await
                    .status(),
                400
            );
        }
    }

    #[tokio::test]
    #[ignore = "uses Docker and downloads the pinned Nix closures"]
    async fn real_verifiers() {
        for (tool, valid, invalid) in [
            ("z3", "(assert false) (check-sat)", "(assert 1)"),
            (
                "rocq",
                "Theorem demo : 1=1. Proof. reflexivity. Qed.",
                "Theorem demo : 1=2. Proof. reflexivity. Qed.",
            ),
            (
                "dafny",
                "method Test() { assert true; }",
                "method Test() { assert false; }",
            ),
        ] {
            let (pkg, script) = verifier(tool).unwrap();
            let path = resolve(pkg).await.unwrap();
            for (code, want) in [(valid, true), (invalid, false)] {
                let report = run(&path, script, code.into()).await.unwrap();
                assert_eq!(report["success"], want, "{tool}: {report}");
            }
        }
    }
}
