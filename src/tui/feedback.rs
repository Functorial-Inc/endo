//! A local question about the most recent complete answer. Neither the target
//! nor the preview belongs in the conversation, history or restart file.
use crate::auth::{self, Gateway};
use crate::inference::Reply;
use anyhow::{anyhow, bail, ensure, Result};
use reqwest::Method;
use serde_json::{json, Value};
use std::time::Duration;

const QUESTION: &str = "How is endo doing?\n\
0: Bad, 1: Fine, 2: Good, 3: Great!\n\
Use /feedback 0 through /feedback 3 to send just a rating, or keep chatting.\n\
Use /feedback preview to review an optional training example.";
const MAX_BYTES: usize = 8192;
const TOO_LARGE: &str = "This example is too large to share. You can still send just a rating.";

#[derive(Default)]
pub(super) struct Feedback {
    disabled: bool,
    asked: bool,
    target: Option<Target>,
    pub(super) notice: Option<String>,
}

struct Target {
    request_id: String,
    example: Option<(String, String)>,
    previewed: bool,
}

impl Feedback {
    pub(super) fn from_env() -> Self {
        Self {
            disabled: std::env::var("ENDO_FEEDBACK").is_ok_and(|s| s.eq_ignore_ascii_case("off")),
            ..Self::default()
        }
    }

    pub(super) fn clear(&mut self) {
        self.target = None;
        self.notice = None;
    }

    pub(super) fn offer(&mut self, prompt: String, reply: Reply) {
        self.clear();
        if self.disabled {
            return;
        }
        let Some(request_id) = reply.request_id else {
            return;
        };
        let response = auth::clean(&reply.text);
        if response.trim().is_empty() {
            return;
        }
        // The prompt precedes @file expansion and shell notes. Only the final
        // answer is eligible, never the model request or the tool transcript.
        let example = (prompt.len() + response.len() <= MAX_BYTES).then_some((prompt, response));
        self.target = Some(Target {
            request_id,
            example,
            previewed: false,
        });
        if !self.asked {
            self.notice = Some(QUESTION.into());
            self.asked = true;
        }
    }

    pub(super) fn command(&mut self, arg: &str) -> Result<Option<Value>> {
        ensure!(!self.disabled, "Feedback is turned off by ENDO_FEEDBACK.");
        let Some(target) = &mut self.target else {
            bail!("No answer available to rate.");
        };
        match arg {
            "" => self.notice = Some(QUESTION.into()),
            "preview" => {
                // Check the encoded size, including JSON escaping, before offering to share.
                target.body(0, true)?;
                let (prompt, response) = target.example.as_ref().unwrap();
                self.notice = Some(format!(
                    "Training example · check both messages for sensitive information.\n\
                     Your prompt\n{prompt}\n\nEndo’s answer\n{response}\n\n\
                     /feedback 2 share sends both messages for model training with a rating of 2.\n\
                     Choose 0–3. Omit share to send just the rating."
                ));
                target.previewed = true;
            }
            _ => {
                let mut words = arg.split_whitespace();
                let score = match words.next() {
                    Some(s @ ("0" | "1" | "2" | "3")) => s.as_bytes()[0] - b'0',
                    _ => bail!("Use /feedback 0 through /feedback 3, or /feedback preview."),
                };
                let share = match (words.next(), words.next()) {
                    (None, None) => false,
                    (Some("share"), None) => true,
                    _ => {
                        bail!("Use /feedback 0 through /feedback 3, optionally followed by share.")
                    }
                };
                ensure!(
                    !share || target.previewed,
                    "Review this answer with /feedback preview first."
                );
                return target.body(score, share).map(Some);
            }
        }
        Ok(None)
    }
}

impl Target {
    fn body(&self, score: u8, share: bool) -> Result<Value> {
        // The existing gateway protocol uses 1–4. Both the UI and S3 use 0–3.
        let mut body = json!({
            "request_id": self.request_id,
            "rating": score + 1,
            "version": env!("CARGO_PKG_VERSION"),
            "share_context": share,
        });
        if share {
            let (prompt, response) = self.example.as_ref().ok_or_else(|| anyhow!(TOO_LARGE))?;
            body["context"] = json!({"prompt": prompt, "response": response});
            ensure!(serde_json::to_vec(&body)?.len() <= MAX_BYTES, TOO_LARGE);
        }
        Ok(body)
    }
}

pub(super) async fn send(gateway: &Gateway, body: &Value) -> Result<&'static str> {
    // Settlement can race the end of the stream. Retry only this specific conflict.
    // Never echo a server error, which could contain the submitted example.
    let failed =
        || anyhow!("Could not confirm feedback. Retry with /feedback before your next message.");
    for delay in [0, 250, 750] {
        if delay > 0 {
            tokio::time::sleep(Duration::from_millis(delay)).await;
        }
        let response = gateway
            .request(
                Method::POST,
                "/infer/v1/feedback",
                Some(body),
                Duration::from_secs(5),
            )
            .await
            .map_err(|_| failed())?;
        let status = response.status().as_u16();
        let bytes = auth::read_bytes(response, MAX_BYTES)
            .await
            .map_err(|_| failed())?;
        let data: Value = serde_json::from_slice(&bytes).map_err(|_| failed())?;
        match status {
            200 if data["ok"] == true => return Ok("Thanks! Feedback saved."),
            409 if data["error"]["code"] == "already_rated" => {
                return Ok("Already rated. The original feedback was kept.");
            }
            409 if data["error"]["code"] == "call_pending" => continue,
            _ => return Err(failed()),
        }
    }
    bail!("This answer is not ready for feedback yet. Try again shortly.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::Agent;
    use crate::tui::{work, Action};
    use axum::http::{HeaderMap, StatusCode, Uri};
    use axum::response::IntoResponse;
    use std::sync::{Arc, Mutex};

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn answer(text: &str) -> Reply {
        Reply {
            request_id: Some(ID.into()),
            text: text.into(),
            calls: vec![],
        }
    }

    #[test]
    fn ratings_are_strict_and_send_no_text_even_after_preview() {
        let mut feedback = Feedback::default();
        feedback.offer("private question".into(), answer("private answer"));
        for invalid in [
            "-1",
            "4",
            "00",
            "1.0",
            "3share",
            "2 yes",
            "2 share extra",
            "3 share",
        ] {
            assert!(feedback.command(invalid).is_err(), "{invalid}");
        }
        assert!(feedback.command("preview").unwrap().is_none());
        for score in 0..=3 {
            assert_eq!(
                feedback.command(&score.to_string()).unwrap().unwrap(),
                json!({"request_id":ID, "version":env!("CARGO_PKG_VERSION"),
                       "rating":score+1, "share_context":false})
            );
        }
        feedback.clear();
        assert!(feedback.command("0").is_err());
    }

    #[test]
    fn disabled_missing_ids_and_oversize_examples_do_not_upload_text() {
        let mut feedback = Feedback {
            disabled: true,
            ..Feedback::default()
        };
        feedback.offer("question".into(), answer("yes"));
        assert!(feedback.notice.is_none() && feedback.command("0").is_err());
        feedback.disabled = false;
        feedback.offer(
            "question".into(),
            Reply {
                request_id: None,
                ..answer("yes")
            },
        );
        assert!(feedback.notice.is_none() && feedback.command("1").is_err());
        // The first fits before encoding but exceeds the byte limit after escaping.
        for response in ["\"".repeat(5000), "∀".repeat(3000)] {
            feedback.offer("question".into(), answer(&response));
            assert!(feedback.command("preview").is_err());
            assert!(feedback.command("1 share").is_err());
            assert!(feedback
                .command("1")
                .unwrap()
                .unwrap()
                .get("context")
                .is_none());
        }
    }

    #[tokio::test]
    async fn only_the_last_call_and_reviewed_text_reach_the_authenticated_gateway() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("proof.lean"), "attached secret").unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut agent = Agent::new().unwrap();
        agent.root = dir.path().to_owned();
        agent.gateway = auth::test_gateway(&listener, &dir, i64::MAX);
        let submissions = Arc::new(Mutex::new(Vec::new()));
        let received = submissions.clone();
        let router = axum::Router::new().fallback(move |uri: Uri, headers: HeaderMap, body: String| {
            let received = received.clone();
            async move {
                match uri.path() {
                    "/infer/v1/models" => json!({"data":[{"id":"ergo-1.0","window":120000,"max_output":16000,
                        "price":{"input":2.0,"output":4.0,"cache_read":0.5,"cache_write":2.5}}]}).to_string().into_response(),
                    "/infer/v1/messages" => {
                        assert!(body.contains("attached secret") && body.contains("shell secret"));
                        let request: Value = serde_json::from_str(&body).unwrap();
                        let tool_ran = request["messages"].as_array().unwrap().last().unwrap()["role"] == "tool";
                        let (id, delta, reason) = if tool_ran {
                            (ID, json!({"content":"Done ∀\u{1b}","reasoning_content":"hidden"}), "stop")
                        } else {
                            ("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", json!({"content":"intermediate",
                                "tool_calls":[{"id":"tool","function":{"name":"list_dir","arguments":"{\"path\":\".\"}"}}]}), "tool_calls")
                        };
                        let event = json!({"choices":[{"delta":delta,"finish_reason":reason}]});
                        ([("x-request-id", id)], format!("data: {event}\n\ndata: [DONE]\n")).into_response()
                    }
                    "/oauth/token" => {
                        assert!(body.contains("refresh_token=once"));
                        json!({"access_token":"new","refresh_token":"next","expires_in":3600}).to_string().into_response()
                    }
                    "/infer/v1/feedback" => {
                        let mut sent = received.lock().unwrap();
                        sent.push(serde_json::from_str::<Value>(&body).unwrap());
                        if sent.len() == 1 {
                            assert_eq!(headers["authorization"], "Bearer old");
                            return (StatusCode::UNAUTHORIZED, [("www-authenticate", r#"Bearer error="invalid_token""#)]).into_response();
                        }
                        assert_eq!(headers["authorization"], "Bearer new");
                        match sent.len() {
                            2 => (StatusCode::CONFLICT, r#"{"error":{"code":"call_pending"}}"#).into_response(),
                            3 => (StatusCode::SERVICE_UNAVAILABLE, body).into_response(),
                            4 => r#"{"ok":true}"#.into_response(),
                            _ => (StatusCode::CONFLICT, r#"{"error":{"code":"already_rated"}}"#).into_response(),
                        }
                    }
                    _ => panic!("unexpected path"),
                }
            }
        });
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        let prompt = "Check @proof.lean";
        let reply = work(
            &mut agent,
            &Action::Send(prompt.into()),
            "shell secret\n",
            |_| {},
        )
        .await
        .unwrap()
        .unwrap();
        let mut feedback = Feedback::default();
        feedback.offer(prompt.into(), reply);
        assert!(feedback.command("preview").unwrap().is_none());
        let preview = feedback.notice.as_deref().unwrap();
        assert!(preview.contains(prompt) && preview.contains("Done ∀"));
        assert!(!preview.contains("secret") && !preview.contains("hidden"));
        assert!(submissions.lock().unwrap().is_empty());
        let history = serde_json::to_value(&agent.session).unwrap();
        let body = feedback.command("3 share").unwrap().unwrap();
        let err = send(&agent.gateway, &body).await.unwrap_err();
        assert!(!err.to_string().contains(prompt));
        let retry = feedback.command("3 share").unwrap().unwrap();
        assert!(send(&agent.gateway, &retry)
            .await
            .unwrap()
            .contains("saved"));
        assert!(send(&agent.gateway, &retry)
            .await
            .unwrap()
            .contains("Already rated"));
        let expected = json!({"request_id":ID, "rating":4, "version":env!("CARGO_PKG_VERSION"), "share_context":true,
                              "context":{"prompt":prompt,"response":"Done ∀"}});
        assert_eq!(*submissions.lock().unwrap(), vec![expected; 5]);
        assert_eq!(serde_json::to_value(&agent.session).unwrap(), history);
    }
}
