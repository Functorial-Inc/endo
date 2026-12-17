//! Run the actual binary against a loopback gateway and a private credential file.
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Router;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use url::Url;

const CORE: &str = "def zero : Nat := 0 -- @spec zero\n\ndef main : IO Unit := IO.println zero";
const PROOF: &str = "theorem zero_eq : zero = 0 := by -- @spec zero\n  rfl";
const CODE: &str = "example : ∀ n : Nat, n + 0 = n := by intro n; rfl";

#[derive(Default)]
struct State {
    challenge: String,
    refreshes: u32,
    evaluations: u32,
    requests: Vec<Value>,
    revoked: bool,
}

impl State {
    fn respond(&mut self, uri: Uri, headers: HeaderMap, body: String) -> Response {
        assert!(headers["user-agent"].to_str().unwrap().starts_with("endo/"));
        let form = || {
            url::form_urlencoded::parse(body.as_bytes())
                .into_owned()
                .collect::<HashMap<_, _>>()
        };
        let bearer = || headers["authorization"].to_str().unwrap();
        let reply = match uri.path() {
            "/oauth/token" => {
                let f = form();
                assert_eq!(f["client_id"], "endo");
                if f["grant_type"] == "authorization_code" {
                    assert_eq!(f["code"], "approved");
                    assert_eq!(
                        URL_SAFE_NO_PAD.encode(Sha256::digest(&f["code_verifier"])),
                        self.challenge
                    );
                    json!({"access_token":"first","refresh_token":"original","expires_in":3600})
                } else {
                    assert_eq!(f["refresh_token"], "original");
                    self.refreshes += 1;
                    json!({"access_token":"second","refresh_token":"rotated","expires_in":3600})
                }
            }
            "/oauth/userinfo" => {
                json!({"sub":"user:ada@example.com","email":"ada@example.com","roles":["agent:user"],
                "plans":[{"name":"endo","product":"agent","status":"trialing","until":1800000000}]})
            }
            "/infer/v1/models" => {
                assert_eq!(
                    bearer(),
                    if self.refreshes == 0 {
                        "Bearer first"
                    } else {
                        "Bearer second"
                    }
                );
                json!({"object":"list","data":[{"id":"ergo-1.0","object":"model","owned_by":"functorial",
                    "window":120000,"max_output":16000,"vision":false,
                    "price":{"input":2.0,"output":4.0,"cache_read":0.5,"cache_write":2.5}}]})
            }
            "/infer/v1/messages" => {
                if bearer() == "Bearer first" {
                    return (
                        StatusCode::UNAUTHORIZED,
                        [("www-authenticate", r#"Bearer error="invalid_token""#)],
                    )
                        .into_response();
                }
                assert_eq!(bearer(), "Bearer second");
                assert_eq!(headers["accept"], "text/event-stream");
                let req: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(req["model"], "ergo-1.0");
                assert_eq!(req["stream"], true);
                assert_eq!(req["max_tokens"], 16000);
                if req["tools"].as_array().is_some_and(|t| t.len() == 1) {
                    assert_eq!(req["tools"][0]["function"]["name"], "nix_check");
                    let user: Value =
                        serde_json::from_str(req["messages"][1]["content"].as_str().unwrap())
                            .unwrap();
                    assert_eq!(user["spec"], "zero");
                    if user.get("previous").is_some() {
                        if req["messages"].as_array().unwrap().len() == 2 {
                            let call = json!({"index":0,"id":"solver","type":"function","function":{"name":"nix_check","arguments":json!({"tool":"z3","code":"(check-sat)"}).to_string()}});
                            let event = json!({"choices":[{"delta":{"tool_calls":[call]},"finish_reason":"tool_calls"}]});
                            return format!("data: {event}\n\ndata: [DONE]\n\n").into_response();
                        }
                        assert_eq!(req["messages"][3]["tool_call_id"], "solver");
                        assert!(req["messages"][3]["content"]
                            .as_str()
                            .unwrap()
                            .contains("sat"));
                    }
                    let content = if user.get("previous").is_some() {
                        assert!(user.get("lean").is_none());
                        json!([{"phrase":"invented","property":"returns zero","theorem":"zero_eq"}])
                            .to_string()
                    } else if user.get("rejected").is_some() {
                        assert_eq!(user["lines"], json!(["zero"]));
                        assert!(user["error"].as_str().unwrap().contains("invented"));
                        json!([{"phrase":"zero","property":"returns zero","theorem":"zero_eq"},{"phrase":"zero","property":"second reading","question":"Should this be a natural number?"}]).to_string()
                    } else if let Some(goal) = user.get("goal") {
                        assert_eq!(goal["theorem"], "zero_eq");
                        assert_eq!(user["lean"], CORE);
                        PROOF.to_owned()
                    } else {
                        assert_eq!(user, json!({"spec":"zero"}));
                        CORE.to_owned()
                    };
                    let event =
                        json!({"choices":[{"delta":{"content":content},"finish_reason":"stop"}]});
                    return format!("data: {event}\n\ndata: [DONE]\n\n").into_response();
                }
                assert!(req["tools"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|t| t["function"]["name"] == "shell"));
                assert!(req.get("reasoning_effort").is_none());
                self.requests.push(req);
                let (delta, reason) = if self.requests.len() == 1 {
                    let call = json!({"index":0,"id":"check","type":"function","function":{
                        "name":"lean_check","arguments":json!({"code":CODE}).to_string()
                    }});
                    (json!({"tool_calls":[call]}), "tool_calls")
                } else if self.requests.len() == 2 {
                    // A parseable but truncated second call must never run.
                    let call = json!({"index":0,"id":"discard","type":"function","function":{
                        "name":"lean_check","arguments":json!({"code":CODE}).to_string()
                    }});
                    (json!({"tool_calls":[call]}), "length")
                } else {
                    (
                        json!({"content":"Checked ∀ n.\u{1b}","reasoning_content":"hidden"}),
                        "stop",
                    )
                };
                let event = json!({"choices":[{"delta":delta,"finish_reason":reason}]});
                let usage = json!({"choices":[],"usage":{"prompt_tokens":5000,"completion_tokens":300,"prompt_tokens_details":{"cached_tokens":4000}}});
                return (
                    [("x-request-id", "0123456789abcdef0123456789abcdef")],
                    format!("data: {event}\n\ndata: {usage}\n\ndata: [DONE]\n\n"),
                )
                    .into_response();
            }
            "/lean/v1/nix/check" => {
                assert_eq!(bearer(), "Bearer second");
                assert_eq!(
                    serde_json::from_str::<Value>(&body).unwrap(),
                    json!({"tool":"z3","code":"(check-sat)"})
                );
                json!({"success":true,"output":"sat"})
            }
            "/lean/v1/eval" => {
                assert_eq!(bearer(), "Bearer second");
                let req: Value = serde_json::from_str(&body).unwrap();
                if req["code"]
                    == format!("{CORE}\n\n{PROOF}\n\n#check main\n#print axioms zero_eq\n")
                {
                    return json!({"failed":false,"end":"done","messages":[{"severity":"info","text":"'zero_eq' does not depend on any axioms"}]}).to_string().into_response();
                }
                if req["code"] == CORE || req["code"] == format!("{CORE}\n\n{PROOF}") {
                    return json!({"failed":false,"end":"done"})
                        .to_string()
                        .into_response();
                }
                assert_eq!(req["code"], CODE);
                assert_eq!(req["env"], "test-lean");
                self.evaluations += 1;
                if self.evaluations == 1 {
                    return (StatusCode::SERVICE_UNAVAILABLE, [("retry-after", "0")])
                        .into_response();
                }
                json!({"failed":false,"end":"done","messages":[]})
            }
            "/oauth/revoke" => {
                assert_eq!(form()["token"], "rotated");
                self.revoked = true;
                json!({})
            }
            _ => panic!("unexpected route {uri}"),
        };
        reply.to_string().into_response()
    }
}

#[tokio::test]
async fn login_refresh_inference_lean_logout() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let state = Arc::new(Mutex::new(State::default()));
    let server = state.clone();
    let app = Router::new().fallback(move |uri: Uri, headers: HeaderMap, body: String| {
        let server = server.clone();
        async move { server.lock().unwrap().respond(uri, headers, body) }
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let dir = tempfile::tempdir().unwrap();
    let cmd = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_endo"));
        c.current_dir(dir.path())
            .args(args)
            .env("FUNCTORIAL_ID_URL", &base)
            .env("ENDO_CREDENTIALS_FILE", dir.path().join("auth/creds.json"))
            .env("LEAN_ENV", "test-lean")
            .env("ENDO_LEDGER", dir.path().join("spend.jsonl"))
            .env("ENDO_LEAN", "functorial")
            .env("ENDO_INFERENCE", "functorial")
            .env("ENDO_INFERENCE_URL", "http://127.0.0.1:1/ignored")
            .stdin(Stdio::null())
            .kill_on_drop(true);
        c
    };
    let missing = cmd(&["run", "hello"]).output().await.unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("endo auth login"));

    let mut child = cmd(&["auth", "login", "--no-browser"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let url = loop {
        let line = lines.next_line().await.unwrap().expect("login URL");
        if let Ok(url) = Url::parse(line.trim()) {
            break url;
        }
    };
    assert_eq!(url.path(), "/oauth/authorize");
    let q: HashMap<_, _> = url.query_pairs().into_owned().collect();
    state.lock().unwrap().challenge = q["code_challenge"].clone();
    let mut callback = Url::parse(&q["redirect_uri"]).unwrap();
    callback
        .query_pairs_mut()
        .append_pair("state", &q["state"])
        .append_pair("code", "approved");
    assert!(reqwest::get(callback).await.unwrap().status().is_success());
    assert!(child.wait().await.unwrap().success());

    let status = cmd(&["auth", "status"]).output().await.unwrap();
    assert!(String::from_utf8_lossy(&status.stdout).contains("ada@example.com"));
    assert!(String::from_utf8_lossy(&status.stdout).contains("trialing"));
    let run = cmd(&["run", "please check ∀"]).output().await.unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout), "Checked ∀ n.\n");
    let mut batch = cmd(&["--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    use tokio::io::AsyncWriteExt;
    batch
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"spec":"zero"}"#)
        .await
        .unwrap();
    let output = batch.wait_with_output().await.unwrap();
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["compiled"], true);
    assert_eq!(
        report["document"]["workflow"]["stages"],
        json!([
            "Prepare",
            "Properties",
            "Synthesis",
            "Preflight",
            "Proof",
            "Lean",
            "Review"
        ])
    );
    assert_eq!(report["goals"][0]["state"], "checked");
    assert_eq!(report["goals"][1]["state"], "clarify");
    assert_eq!(
        report["document"]["progress"]["evidence"]["env"],
        "test-lean"
    );
    let path = dir.path().join("endo.spec.json");
    let export = dir.path().join("Main.lean");
    std::fs::write(&path, report["document"].to_string()).unwrap();
    let args = [path.to_str().unwrap(), "--export", export.to_str().unwrap()];
    let result = cmd(&args).output().await.unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&export).unwrap(),
        format!("{CORE}\n\n{PROOF}")
    );
    assert!(!cmd(&args).output().await.unwrap().status.success());
    assert_eq!(report["claims"][0]["status"], "compiled");
    assert_eq!(
        report["declarations"][0]["links"][0],
        json!({"start":0,"end":4})
    );
    assert!(cmd(&["auth", "logout"])
        .output()
        .await
        .unwrap()
        .status
        .success());
    let stats = String::from_utf8_lossy(&run.stderr);
    assert!(!stats.contains("How is endo doing?"));
    assert!(
        stats.contains("ctx 5000/120000")
            && stats.contains("~$0.015600")
            && stats.contains("retrying in smaller steps"),
        "{stats}"
    );
    let report = cmd(&["accounting"]).output().await.unwrap();
    let summary = String::from_utf8_lossy(&report.stdout);
    assert!(
        summary.contains("3 inference calls")
            && summary.contains("12000 cached")
            && summary.contains("900 output")
            && summary.contains("~$0.015600"),
        "{summary}"
    );
    let ledger = std::fs::read_to_string(dir.path().join("spend.jsonl")).unwrap();
    assert_eq!(ledger.lines().count(), 3);
    for secret in [
        "please check",
        "Bearer",
        "function",
        "approved",
        "rotated",
        "Checked",
    ] {
        assert!(!ledger.contains(secret));
    }
    assert!(!cmd(&["auth", "status"])
        .output()
        .await
        .unwrap()
        .status
        .success());
    let s = state.lock().unwrap();
    assert!(s.revoked);
    assert_eq!((s.refreshes, s.evaluations, s.requests.len()), (1, 2, 3));
    let messages = s.requests[2]["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 4);
    assert!(messages[0]["content"]
        .as_str()
        .unwrap()
        .contains("small steps"));
    assert_eq!(messages[1]["content"], "please check ∀");
    assert_eq!(messages[2]["tool_calls"][0]["id"], "check");
    assert_eq!(messages[3]["tool_call_id"], "check");
    assert_eq!(messages[3]["content"], "Lean compiled successfully.");
}
