// @arch module remote: Browser sign-in and every authenticated request to the gateway
//! Browser login and authenticated requests to the Functorial gateway.
mod creds;
mod loopback;

use anyhow::{bail, ensure, Context, Result};
use creds::{Entry, Secret, Store};
use loopback::{Callback, CLIENT_ID};
use reqwest::{header, Client, Method, RequestBuilder, Response, Url};
use serde::Deserialize;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PRODUCTION: &str = "https://id.functorial.inc";
const STAGING: &str = "https://id.staging.functorial.inc";
const TIMEOUT: Duration = Duration::from_secs(30);
// First sign-in can include email verification and Stripe Checkout.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const SMALL_BODY: usize = 64 * 1024;

// A refresh spends a single-use credential. Keep the runtime alive just long
// enough to save its replacement, even on Ctrl+C. No other request survives.
static ROTATING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

// @arch node: Wait for a token rotation to be saved before the process ends
pub async fn finish_refresh() {
    drop(ROTATING.lock().await);
}

// @arch node: One gateway origin, its credential store and an HTTP client
// @arch external gateway: Functorial gateway · One origin for OAuth, inference, Lean and feedback: id.functorial.inc or its staging twin
#[derive(Clone)]
pub struct Gateway {
    origin: String,
    store: Store,
    http: Client,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: Secret,
    refresh_token: Secret,
    expires_in: Option<u64>,
}

impl Tokens {
    fn entry(self, email: String) -> Entry {
        let ttl = self
            .expires_in
            .filter(|s| (1..=86_400).contains(s))
            .unwrap_or(3600);
        Entry {
            access_token: self.access_token,
            refresh_token: self.refresh_token,
            expires_at: now() + ttl as i64,
            email,
        }
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn origin(s: &str) -> Result<String> {
    let url = Url::parse(s.trim()).context("invalid FUNCTORIAL_ID_URL")?;
    let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    ensure!(
        url.scheme() == "https" || (local && url.scheme() == "http"),
        "the gateway requires HTTPS except on localhost"
    );
    ensure!(
        url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none(),
        "FUNCTORIAL_ID_URL must be an origin such as {PRODUCTION}"
    );
    let base = url.origin().ascii_serialization();
    ensure!(
        local || matches!(base.as_str(), PRODUCTION | STAGING),
        "FUNCTORIAL_ID_URL must point to Functorial ID or a loopback gateway"
    );
    Ok(base)
}

/// Production unless something asks for staging: the flag, `ENDO_STAGING`, or the URL itself.
fn choose(staging: bool, url: &str, variable: &str) -> Result<String> {
    if staging {
        return Ok(STAGING.to_owned());
    }
    if !url.trim().is_empty() {
        return origin(url);
    }
    Ok(match variable.trim() {
        "" | "0" => PRODUCTION.to_owned(),
        _ => STAGING.to_owned(),
    })
}

pub fn http() -> Result<Client> {
    client(Duration::from_secs(180))
}

/// `read` is the longest silence between two reads of an answer.
fn client(read: Duration) -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("endo/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(TIMEOUT)
        .read_timeout(read)
        .build()?)
}

impl Gateway {
    // @arch node: Choose the origin from the flag and the environment
    // Credentials are keyed by the exact ID origin, so the two environments never share one.
    pub fn open(staging: bool) -> Result<Self> {
        let variable = |name| std::env::var(name).unwrap_or_default();
        let origin = choose(
            staging,
            &variable("FUNCTORIAL_ID_URL"),
            &variable("ENDO_STAGING"),
        )?;
        Ok(Self {
            origin,
            store: Store::from_env()?,
            http: http()?,
        })
    }

    /// The same sign-in, for calls whose answer may take up to `limit` to start: a Lean session
    /// command runs as long as the class allows before it says anything.
    pub fn patient(&self, limit: Duration) -> Result<Self> {
        Ok(Self {
            http: client(limit)?,
            ..self.clone()
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub fn signed_in(&self) -> Result<bool> {
        Ok(self.store.load(&self.origin)?.is_some())
    }

    fn credential(&self) -> Result<Entry> {
        self.store
            .load(&self.origin)?
            .with_context(|| format!("Not signed in to {}. Run `endo auth login`.", self.origin))
    }

    async fn lock(&self) -> Result<std::fs::File> {
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || store.lock()).await?
    }

    // @arch node: Trade a code or a refresh token for tokens
    // @arch io gateway: POST /oauth/token
    async fn exchange(&self, form: &[(&str, &str)]) -> Result<Tokens> {
        let r = self
            .http
            .post(format!("{}/oauth/token", self.origin))
            .timeout(TIMEOUT)
            .form(form)
            .send()
            .await?;
        let status = r.status();
        let body = read_capped(r, SMALL_BODY).await?;
        if !status.is_success() {
            let error = serde_json::from_str::<serde_json::Value>(&body).unwrap_or_default();
            if error["error"] == "invalid_grant" && form.contains(&("grant_type", "refresh_token"))
            {
                self.store.delete(&self.origin)?;
                bail!("Sign-in expired. Run `endo auth login`.");
            }
            let reason = match error["error"].as_str() {
                Some("invalid_grant") => {
                    "The code is expired or already used. Run `endo auth login` again."
                }
                Some("rate_limited") => "Too many sign-in requests. Try again in a minute.",
                Some("invalid_client") => "This gateway does not recognize the Endo client.",
                _ => "Run `endo auth login` again.",
            };
            bail!(
                "Token exchange failed at {} ({status}). {reason}",
                self.origin
            );
        }
        // A decoding error can include the value of a malformed secret.
        let tokens: Tokens = serde_json::from_str(&body)
            .map_err(|_| anyhow::anyhow!("invalid gateway token response"))?;
        ensure!(
            !tokens.access_token.expose().is_empty() && !tokens.refresh_token.expose().is_empty(),
            "gateway returned an empty token"
        );
        Ok(tokens)
    }

    // @arch node: A usable access token, refreshed under a lock that every Endo process shares
    // The gateway rotates single-use refresh tokens. Re-read under the lock in
    // case another process already refreshed the token rejected by the server.
    async fn token(&self, rejected: Option<&Secret>) -> Result<Secret> {
        // @arch step request 10: auth -> auth::creds: lock, then read the entry
        let guard = self.lock().await?;
        let entry = self.credential()?;
        if entry.expires_at > now() + 60 && rejected != Some(&entry.access_token) {
            return Ok(entry.access_token);
        }
        // Let rotation finish even if Esc cancels the request that needed it.
        // @arch step request 20: opt the token ends within 60 s, or was just rejected
        let id = self.clone();
        let rotation = ROTATING.lock().await;
        tokio::spawn(async move {
            let _rotation = rotation;
            let _guard = guard;
            // @arch step request 30: auth -> gateway: POST /oauth/token with the single-use refresh token
            // @arch step request 40: gateway --> auth: a new pair of tokens
            let tokens = id
                .exchange(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", entry.refresh_token.expose()),
                    ("client_id", CLIENT_ID),
                ])
                .await?;
            let entry = tokens.entry(entry.email);
            // @arch step request 50: auth -> auth::creds: save, even if the caller was cancelled
            // @arch step request 60: end
            id.store.save(&id.origin, &entry)?;
            Ok(entry.access_token)
        })
        .await?
    }

    // @arch node: Attach the token, and retry once if the gateway calls it invalid
    // @arch sequence request: Authenticated request and token rotation
    async fn send(&self, req: RequestBuilder) -> Result<Response> {
        let token = self.token(None).await?;
        // @arch step request 70: auth -> gateway: the request with a bearer token
        let first = req.try_clone().context("request body cannot be replayed")?;
        let r = first.bearer_auth(token.expose()).send().await?;
        if r.status() == 401
            && r.headers()
                .get_all(header::WWW_AUTHENTICATE)
                .iter()
                .any(|h| h.to_str().is_ok_and(|s| s.contains("invalid_token")))
        {
            // @arch step request 80: opt 401 invalid_token
            // @arch step request 90: auth -> auth: token(rejected)
            // @arch step request 100: auth -> gateway: the same request with a fresh token
            // @arch step request 110: end
            let fresh = self.token(Some(&token)).await?;
            return Ok(req.bearer_auth(fresh.expose()).send().await?);
        }
        // @arch step request 120: gateway --> auth: the response
        Ok(r)
    }

    pub async fn get(&self, path: &str) -> Result<Response> {
        self.send(
            self.http
                .get(format!("{}{path}", self.origin))
                .timeout(TIMEOUT),
        )
        .await
    }

    pub async fn post(
        &self,
        path: &str,
        body: &serde_json::Value,
        accept: &str,
    ) -> Result<Response> {
        self.send(
            self.http
                .post(format!("{}{path}", self.origin))
                .header(header::ACCEPT, accept)
                .json(body),
        )
        .await
    }

    /// Any call, with a JSON body or none, that must be answered within `limit`.
    pub async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<&serde_json::Value>,
        limit: Duration,
    ) -> Result<Response> {
        let mut req = self
            .http
            .request(method, format!("{}{path}", self.origin))
            .header(header::ACCEPT, "application/json")
            .timeout(limit);
        if let Some(b) = body {
            req = req.json(b);
        }
        self.send(req).await
    }

    // @arch node: Ask who is signed in
    // @arch io gateway: GET /oauth/userinfo
    fn userinfo(&self) -> RequestBuilder {
        self.http
            .get(format!("{}/oauth/userinfo", self.origin))
            .timeout(TIMEOUT)
    }

    // @arch node: Sign in through the browser and store the tokens
    // @arch sequence login: Browser sign-in (OAuth with PKCE)
    // @arch external browser: Browser · Opened for sign-in, sign-up and checkout
    // @arch io browser: `open` or `xdg-open` with the authorize URL
    // @arch io gateway: The browser visits /oauth/authorize
    pub async fn login(&self, no_browser: bool, show_url: impl FnOnce(&str)) -> Result<String> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let redirect = loopback::redirect_uri(listener.local_addr()?.port());
        // @arch step login 20: auth -> auth::loopback: verifier, state and challenge
        let verifier = loopback::new_verifier()?;
        let state = loopback::new_state()?;
        let url = loopback::authorize_url(
            &self.origin,
            &redirect,
            &loopback::challenge(verifier.expose()),
            &state,
        );
        show_url(&url);
        if !no_browser {
            let opener = if cfg!(target_os = "macos") {
                "open"
            } else {
                "xdg-open"
            };
            // @arch step login 30: auth -> browser: open /oauth/authorize
            // @arch step login 40: note browser: Sign in, or create an account and subscribe
            let _ = tokio::process::Command::new(opener)
                .arg(&url)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        }
        let code = match loopback::wait_for_callback(listener, &state, LOGIN_TIMEOUT).await {
            Some(Callback::Code(code)) => code,
            Some(Callback::Denied) => bail!("Sign-in denied."),
            Some(Callback::Error(e)) => bail!("Sign-in failed ({e})."),
            None => bail!("Sign-in timed out. Run `endo auth login` again."),
        };
        // @arch step login 70: auth -> gateway: POST /oauth/token with the code and verifier
        // @arch step login 80: gateway --> auth: access and refresh tokens
        let tokens = self
            .exchange(&[
                ("grant_type", "authorization_code"),
                ("code", code.expose()),
                ("redirect_uri", &redirect),
                ("client_id", CLIENT_ID),
                ("code_verifier", verifier.expose()),
            ])
            .await?;
        // @arch step login 90: auth -> gateway: GET /oauth/userinfo
        let user = async {
            let response = self
                .userinfo()
                .bearer_auth(tokens.access_token.expose())
                .send()
                .await?;
            user_info(response).await
        }
        .await;
        let email = user.as_ref().map(|u| u.email.clone()).unwrap_or_default();
        let _lock = self.lock().await?;
        // @arch step login 100: auth -> auth::creds: save under the lock
        self.store.save(&self.origin, &tokens.entry(email))?;
        let user = user.context("sign-in stored, but the account could not be read")?;
        // @arch step login 130: auth --> main: Signed in as EMAIL
        let next = if self.origin == STAGING && Self::open(false)?.origin != STAGING {
            " Set ENDO_STAGING=1 to use it. Endo uses production otherwise."
        } else {
            ""
        };
        Ok(format!(
            "Signed in as {} at {}.{next}",
            clean(&user.email),
            self.origin
        ))
    }

    // @arch node: Print the account, its roles and plans
    pub async fn status(&self) -> Result<()> {
        let user = user_info(self.send(self.userinfo()).await?).await?;
        println!("{} at {}", clean(&user.email), self.origin);
        if !user.roles.is_empty() {
            println!("{}", clean(&user.roles.join(", ")));
        }
        for plan in user.plans {
            let remaining = plan.until.saturating_sub(now());
            let period = if remaining > 0 {
                let days = remaining.div_euclid(86400);
                match days {
                    0 => "period ends in under a day".to_string(),
                    1 => "1 day left in this period".to_string(),
                    _ => format!("{days} days left in this period"),
                }
            } else {
                "period ended".to_string()
            };
            println!("{} · {} · {period}", clean(&plan.name), clean(&plan.status));
        }
        Ok(())
    }

    // @arch node: Revoke the refresh token and forget the credential
    // @arch io gateway: POST /oauth/revoke
    pub async fn logout(&self) -> Result<()> {
        let _lock = self.lock().await?;
        if let Some(entry) = self.store.load(&self.origin)? {
            let result = self
                .http
                .post(format!("{}/oauth/revoke", self.origin))
                .timeout(TIMEOUT)
                .form(&[
                    ("token", entry.refresh_token.expose()),
                    ("client_id", CLIENT_ID),
                ])
                .send()
                .await;
            self.store.delete(&self.origin)?;
            if !result.is_ok_and(|r| r.status().is_success()) {
                eprintln!("Could not revoke the remote sign-in. Removed the local credential.");
            }
        }
        println!("Signed out of {}.", self.origin);
        Ok(())
    }
}

#[derive(Deserialize)]
struct User {
    email: String,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    plans: Vec<Plan>,
}

#[derive(Deserialize)]
struct Plan {
    name: String,
    status: String,
    until: i64,
}

async fn user_info(r: Response) -> Result<User> {
    let text = read_capped(checked(r).await?, SMALL_BODY).await?;
    Ok(serde_json::from_str(&text)?)
}

pub async fn read_capped(r: Response, cap: usize) -> Result<String> {
    Ok(String::from_utf8(read_bytes(r, cap).await?)?)
}

pub async fn read_bytes(mut r: Response, cap: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    while let Some(chunk) = r.chunk().await? {
        ensure!(
            body.len() + chunk.len() <= cap,
            "response exceeds {} KiB",
            cap / 1024
        );
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// The `Retry-After` of a busy answer, in seconds.
pub fn retry_after(r: &Response) -> Option<u64> {
    r.headers()
        .get(header::RETRY_AFTER)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.trim().parse().ok())
}

// @arch node: Turn an HTTP failure into one sentence with a next step
pub async fn checked(r: Response) -> Result<Response> {
    let status = r.status();
    if status.is_success() {
        return Ok(r);
    }
    let site = r.url().origin().ascii_serialization();
    let text = read_capped(r, SMALL_BODY).await.unwrap_or_default();
    let body = serde_json::from_str::<serde_json::Value>(&text).unwrap_or_default();
    let reason = body["error"]["message"]
        .as_str()
        .or_else(|| body["error"].as_str());
    let hint = match status.as_u16() {
        401 => "Run `endo auth login` to sign in.".to_owned(),
        402 => format!("Check your subscription or allowance at {site}/billing/endo"),
        403 => "This account does not have access.".to_owned(),
        _ => String::new(),
    };
    bail!(
        "HTTP {status} {} {hint}",
        clean(reason.unwrap_or_default()).trim()
    );
}

/// Strip terminal escapes and bidirectional overrides from untrusted output.
pub fn clean(s: &str) -> String {
    s.chars().filter(|c| matches!(c, '\n' | '\t') || !(c.is_control() ||
        matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{061c}'))).collect()
}

#[cfg(test)]
pub fn test_gateway(
    listener: &tokio::net::TcpListener,
    dir: &tempfile::TempDir,
    expires_at: i64,
) -> Gateway {
    let id = Gateway {
        origin: format!("http://{}", listener.local_addr().unwrap()),
        store: Store::file(dir.path().join("credentials.json")),
        http: http().unwrap(),
    };
    let entry = Entry {
        access_token: Secret::new("old"),
        refresh_token: Secret::new("once"),
        expires_at,
        email: String::new(),
    };
    id.store.save(&id.origin, &entry).unwrap();
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn interrupting_a_request_still_rotates_its_single_use_token() {
        use std::sync::Arc;
        use tokio::sync::Notify;

        let dir = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let id = test_gateway(&listener, &dir, 0);
        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let (begin, end) = (started.clone(), release.clone());
        let app = axum::Router::new().route(
            "/oauth/token",
            axum::routing::post(move || async move {
                begin.notify_one();
                end.notified().await;
                r#"{"access_token":"new","refresh_token":"next","expires_in":3600}"#
            }),
        );
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        tokio::select! {
            _ = started.notified() => (),
            result = id.token(None) => panic!("unexpected early result {result:?}"),
            _ = tokio::time::sleep(Duration::from_secs(5)) => panic!("refresh did not start"),
        }
        release.notify_one();
        finish_refresh().await;
        let saved = id.credential().unwrap();
        assert_eq!(saved.access_token, Secret::new("new"));
        assert_eq!(saved.refresh_token, Secret::new("next"));
    }

    #[test]
    fn only_origins_and_only_local_plaintext() {
        assert_eq!(
            origin("http://127.0.0.1:8000/").unwrap(),
            "http://127.0.0.1:8000"
        );
        for base in [PRODUCTION, STAGING] {
            assert_eq!(origin(base).unwrap(), base);
        }
        for bad in [
            "http://id.example",
            "http://127.0.0.1.evil.com",
            "https://id.example",
            "https://id.example/path",
            "https://a@b",
            "https://a?b",
        ] {
            assert!(origin(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn production_is_the_default_and_staging_is_asked_for() {
        assert_eq!(choose(false, "", "").unwrap(), PRODUCTION);
        assert_eq!(choose(false, " ", "0").unwrap(), PRODUCTION);
        assert_eq!(choose(false, "", "1").unwrap(), STAGING);
        assert_eq!(choose(true, "", "0").unwrap(), STAGING);
        assert_eq!(choose(false, STAGING, "").unwrap(), STAGING);
        assert_eq!(choose(false, PRODUCTION, "1").unwrap(), PRODUCTION);
    }

    #[test]
    fn terminal_output_preserves_math() {
        assert_eq!(clean("α\u{1b}[0m\r\u{9b}∀\u{202e}𝔽\n"), "α[0m∀𝔽\n");
    }
}
