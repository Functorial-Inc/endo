// @arch module remote: PKCE values, and the local listener that receives the redirect
//! The pieces of the browser sign-in that need no network: PKCE (RFC 7636), the authorize address,
//! and the listener on `127.0.0.1` that waits for the redirect (RFC 8252).

use super::creds::Secret;
use anyhow::{anyhow, Result};
use axum::extract::{Request, State};
use axum::http::{header, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Router;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use subtle::ConstantTimeEq;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

pub const CLIENT_ID: &str = "endo";

fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b)
        .map_err(|e| anyhow!("no random bytes from the operating system: {e}"))?;
    Ok(b)
}

/// 32 random bytes, base64url: 43 characters.
pub fn new_verifier() -> Result<Secret> {
    Ok(Secret::new(URL_SAFE_NO_PAD.encode(random_bytes::<32>()?)))
}

/// 24 random bytes, base64url: 32 characters of `[A-Za-z0-9_-]`.
pub fn new_state() -> Result<String> {
    Ok(URL_SAFE_NO_PAD.encode(random_bytes::<24>()?))
}

/// `BASE64URL(SHA256(verifier))`
pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub fn redirect_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}/callback")
}

// @arch node: The address the browser opens
// @arch io gateway: Builds the /oauth/authorize URL
pub fn authorize_url(base: &str, redirect_uri: &str, challenge: &str, state: &str) -> String {
    let mut u =
        url::Url::parse(&format!("{base}/oauth/authorize")).expect("the base was validated");
    u.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", CLIENT_ID)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", state);
    u.to_string()
}

// @arch node: How the browser came back: a code, a denial or an error
#[derive(Debug)]
pub enum Callback {
    Code(Secret),
    Denied,
    /// Another `error=` value from the gateway, reduced to safe characters.
    Error(String),
}

struct Shared {
    state: String,
    tx: Mutex<Option<oneshot::Sender<Callback>>>,
}

fn page(status: StatusCode, text: &'static str) -> Response {
    (
        status,
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
        ],
        text,
    )
        .into_response()
}

// @arch node: Answer one callback, and only with the right state
// @arch io browser: GET /callback on 127.0.0.1
async fn handle(State(s): State<Arc<Shared>>, req: Request) -> Response {
    if req.uri().path() != "/callback" || req.method() != Method::GET {
        return page(StatusCode::NOT_FOUND, "Not found.");
    }
    // @arch step login 50: browser -> auth::loopback: GET /callback with code and state
    let q: HashMap<String, String> =
        url::form_urlencoded::parse(req.uri().query().unwrap_or("").as_bytes())
            .into_owned()
            .collect();
    let good_state = q
        .get("state")
        .map(|g| bool::from(g.as_bytes().ct_eq(s.state.as_bytes())))
        .unwrap_or(false);
    if !good_state {
        return page(
            StatusCode::BAD_REQUEST,
            "This request does not belong to the sign-in that endo started. Nothing was changed.",
        );
    }
    let outcome = if let Some(e) = q.get("error") {
        if e == "access_denied" {
            Callback::Denied
        } else {
            Callback::Error(
                e.chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .take(40)
                    .collect(),
            )
        }
    } else if let Some(c) = q.get("code").filter(|c| !c.is_empty()) {
        Callback::Code(Secret::new(c.clone()))
    } else {
        return page(
            StatusCode::BAD_REQUEST,
            "This request has no code. Nothing was changed.",
        );
    };
    let text = match &outcome {
        Callback::Code(_) => "Return to Endo to finish signing in. You can close this tab.",
        Callback::Denied => "The sign-in was denied. You can close this tab.",
        Callback::Error(_) => {
            "The sign-in failed. You can close this tab and look at the terminal."
        }
    };
    match s.tx.lock().unwrap().take() {
        Some(tx) => {
            let _ = tx.send(outcome);
            page(StatusCode::OK, text)
        }
        None => page(StatusCode::NOT_FOUND, "Not found."),
    }
}

// @arch node: Serve the callback until it arrives or 15 minutes pass
/// Serve `/callback` on the listener until one valid callback arrives or `timeout` passes.
/// A wrong or missing `state` gets a 400 page and the wait goes on. `None` is a timeout.
pub async fn wait_for_callback(
    listener: TcpListener,
    state: &str,
    timeout: Duration,
) -> Option<Callback> {
    let (tx, rx) = oneshot::channel();
    let shared = Arc::new(Shared {
        state: state.to_string(),
        tx: Mutex::new(Some(tx)),
    });
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let app = Router::new().fallback(handle).with_state(shared);
    let mut server = tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = stop_rx.await;
            })
            .await;
    });
    // @arch step login 60: auth::loopback --> auth: the code
    let got = tokio::time::timeout(timeout, rx)
        .await
        .ok()
        .and_then(|r| r.ok());
    let _ = stop_tx.send(());
    // A keep-alive connection can hold a graceful shutdown open: give it a moment, then drop the server.
    if tokio::time::timeout(Duration::from_secs(2), &mut server)
        .await
        .is_err()
    {
        server.abort();
    }
    got
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn rfc7636_appendix_b() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn verifier_and_state_shapes() {
        let v = new_verifier().unwrap();
        assert_eq!(v.expose().len(), 43);
        let s = new_state().unwrap();
        assert!(
            s.len() >= 32
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        );
        assert_ne!(new_state().unwrap(), s);
    }

    #[test]
    fn authorize_url_has_every_parameter() {
        let u = url::Url::parse(&authorize_url(
            "https://id.example",
            "http://127.0.0.1:5555/callback",
            "CH",
            "ST",
        ))
        .unwrap();
        assert_eq!(u.path(), "/oauth/authorize");
        let q: HashMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(q["response_type"], "code");
        assert_eq!(q["client_id"], "endo");
        assert_eq!(q["redirect_uri"], "http://127.0.0.1:5555/callback");
        assert_eq!(q["code_challenge"], "CH");
        assert_eq!(q["code_challenge_method"], "S256");
        assert_eq!(q["state"], "ST");
        assert_eq!(q.len(), 6);
    }

    async fn get(port: u16, target: &str) -> (u16, String) {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        s.write_all(
            format!("GET {target} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes(),
        )
        .await
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        (out[9..12].parse().unwrap(), out)
    }

    async fn listener() -> (TcpListener, u16) {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let p = l.local_addr().unwrap().port();
        (l, p)
    }

    #[tokio::test]
    async fn good_code_after_wrong_state_and_unknown_path() {
        let (l, port) = listener().await;
        let h = tokio::spawn(wait_for_callback(l, "goodstate", Duration::from_secs(10)));
        assert_eq!(get(port, "/other").await.0, 404);
        assert_eq!(get(port, "/callback?code=c1&state=bad").await.0, 400);
        assert_eq!(get(port, "/callback?code=c1").await.0, 400);
        assert_eq!(get(port, "/callback?state=goodstate").await.0, 400);
        let (st, body) = get(port, "/callback?code=functorial_code_x&state=goodstate").await;
        assert_eq!(st, 200);
        assert!(body.contains("Return to Endo to finish signing in. You can close this tab."));
        match h.await.unwrap() {
            Some(Callback::Code(c)) => assert_eq!(c.expose(), "functorial_code_x"),
            o => panic!("{o:?}"),
        }
        // Shut down: nothing listens now.
        let mut closed = false;
        for _ in 0..50 {
            if tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .is_err()
            {
                closed = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(closed, "the listener is still open");
    }

    #[tokio::test]
    async fn denied_and_timeout() {
        let (l, port) = listener().await;
        let h = tokio::spawn(wait_for_callback(l, "s1", Duration::from_secs(10)));
        // A denial with the wrong state does not end the wait.
        assert_eq!(
            get(port, "/callback?error=access_denied&state=nope")
                .await
                .0,
            400
        );
        assert_eq!(
            get(port, "/callback?error=access_denied&state=s1").await.0,
            200
        );
        assert!(matches!(h.await.unwrap(), Some(Callback::Denied)));
        let (l, _) = listener().await;
        assert!(wait_for_callback(l, "s", Duration::from_millis(100))
            .await
            .is_none());
    }
}
