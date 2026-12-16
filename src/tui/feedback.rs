// @arch module ui: Ask for a rating, and send only what was agreed to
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
Press 0–3 to rate · Esc to skip · Tab to review a training example";
const MAX_BYTES: usize = 8192;
const TOO_LARGE: &str = "This example is too large to share. You can still send just a rating.";

#[derive(Default)]
pub(super) struct Feedback {
    disabled: bool,
    asked: bool,
    target: Option<Target>,
    panel: Panel,
}

// @arch node: How far the question has gone
// @arch states feedback-panel: The rating question
#[derive(Default)]
enum Panel {
    #[default]
    Hidden,
    Question,
    Preview(String),
    Sharing,
}

struct Target {
    request_id: String,
    example: Option<(String, String)>,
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
        self.dismiss();
    }

    // @arch node: Hide the question
    pub(super) fn dismiss(&mut self) {
        // @arch state feedback-panel: Question -> Hidden: 0–3 or Esc
        // @arch state feedback-panel: Preview -> Hidden: 0–3 or Esc
        // @arch state feedback-panel: Sharing -> Hidden: 0–3 or Esc
        self.panel = Panel::Hidden;
    }

    pub(super) fn notice(&self) -> Option<&str> {
        match &self.panel {
            Panel::Hidden => None,
            Panel::Question => Some(QUESTION),
            Panel::Preview(text) => Some(text),
            Panel::Sharing => Some(
                "0: Bad, 1: Fine, 2: Good, 3: Great!\n\
                 Press 0–3 to rate and share both messages for model training · Esc to cancel",
            ),
        }
    }

    // @arch node: Remember the latest rateable answer, and perhaps ask
    pub(super) fn offer(&mut self, prompt: String, reply: Reply, show: bool) {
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
        });
        if show && !self.asked {
            self.open();
        }
    }

    // @arch node: Show the question
    pub(super) fn open(&mut self) {
        if self.target.is_some() {
            // @arch state feedback-panel: [*] -> Hidden: start
            // @arch state feedback-panel: Hidden -> Question: a complete answer, or Ctrl+G
            self.panel = Panel::Question;
            self.asked = true;
        }
    }

    // @arch node: Show exactly what sharing would send
    pub(super) fn preview(&mut self) -> Result<()> {
        let target = self
            .target
            .as_ref()
            .ok_or_else(|| anyhow!("No answer available to rate."))?;
        // Check the encoded size, including JSON escaping, before offering to share.
        target.body(0, true)?;
        let (prompt, response) = target.example.as_ref().ok_or_else(|| anyhow!(TOO_LARGE))?;
        // @arch state feedback-panel: Question -> Preview: Tab
        self.panel = Panel::Preview(format!(
            "Your prompt\n{prompt}\n\nEndo’s answer\n{response}\n\n\
             Check both messages for sensitive information.\n\
             Press y to include them for model training, 0–3 to rate only, or Esc to skip."
        ));
        Ok(())
    }

    // @arch node: Record the choice to share
    pub(super) fn allow_sharing(&mut self) -> bool {
        if !matches!(self.panel, Panel::Preview(_)) {
            return false;
        }
        // @arch state feedback-panel: Preview -> Sharing: y
        self.panel = Panel::Sharing;
        true
    }

    // @arch node: Build the body for a score
    pub(super) fn rate(&mut self, score: u8) -> Result<Value> {
        ensure!(
            self.notice().is_some() && score <= 3,
            "Choose a rating from 0 to 3."
        );
        let target = self
            .target
            .as_ref()
            .ok_or_else(|| anyhow!("No answer available to rate."))?;
        // @arch step feedback 20: user -> tui::feedback: 0 to 3, after Tab and y to share the text
        let body = target.body(score, matches!(self.panel, Panel::Sharing))?;
        self.dismiss();
        Ok(body)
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

// @arch node: Send a rating, retrying while the call settles
// @arch sequence feedback: Rating an answer
// @arch io gateway: POST /infer/v1/feedback
pub(super) async fn send(gateway: &Gateway, body: &Value) -> Result<&'static str> {
    // Settlement can race the end of the stream. Retry only this specific conflict.
    // Never echo a server error, which could contain the submitted example.
    let failed =
        || anyhow!("Could not confirm feedback. Press Ctrl+G to retry before your next message.");
    // @arch step feedback 30: loop while the call is still settling, three tries
    for delay in [0, 250, 750] {
        if delay > 0 {
            tokio::time::sleep(Duration::from_millis(delay)).await;
        }
        // @arch step feedback 40: tui::feedback -> gateway: POST /infer/v1/feedback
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
        // @arch step feedback 50: gateway --> tui::feedback: saved, already rated or call_pending
        // @arch step feedback 60: end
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
        feedback.offer("private question".into(), answer("private answer"), true);
        assert!(feedback.rate(4).is_err());
        assert!(!feedback.allow_sharing());
        for score in 0..=3 {
            feedback.open();
            feedback.preview().unwrap();
            assert_eq!(
                feedback.rate(score).unwrap(),
                json!({"request_id":ID, "version":env!("CARGO_PKG_VERSION"),
                       "rating":score+1, "share_context":false})
            );
            assert!(feedback.rate(score).is_err());
        }
        feedback.open();
        feedback.preview().unwrap();
        assert!(feedback.allow_sharing());
        feedback.dismiss();
        feedback.open();
        assert!(feedback.rate(1).unwrap().get("context").is_none());
        feedback.clear();
        assert!(feedback.rate(0).is_err());
    }

    #[test]
    fn disabled_missing_ids_and_oversize_examples_do_not_upload_text() {
        let mut feedback = Feedback {
            disabled: true,
            ..Feedback::default()
        };
        feedback.offer("question".into(), answer("yes"), true);
        assert!(feedback.notice().is_none() && feedback.rate(0).is_err());
        feedback.disabled = false;
        feedback.offer(
            "question".into(),
            Reply {
                request_id: None,
                ..answer("yes")
            },
            true,
        );
        assert!(feedback.notice().is_none() && feedback.rate(1).is_err());
        // The first fits before encoding but exceeds the byte limit after escaping.
        for response in ["\"".repeat(5000), "∀".repeat(3000)] {
            feedback.offer("question".into(), answer(&response), true);
            feedback.open();
            assert!(feedback.preview().is_err());
            assert!(!feedback.allow_sharing());
            assert!(feedback.rate(1).unwrap().get("context").is_none());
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
        feedback.offer(prompt.into(), reply, true);
        feedback.preview().unwrap();
        let preview = feedback.notice().unwrap();
        assert!(preview.contains(prompt) && preview.contains("Done ∀"));
        assert!(!preview.contains("secret") && !preview.contains("hidden"));
        assert!(submissions.lock().unwrap().is_empty());
        let history = serde_json::to_value(&agent.session).unwrap();
        assert!(feedback.allow_sharing());
        let body = feedback.rate(3).unwrap();
        let err = send(&agent.gateway, &body).await.unwrap_err();
        assert!(!err.to_string().contains(prompt));
        feedback.open();
        feedback.preview().unwrap();
        assert!(feedback.allow_sharing());
        let retry = feedback.rate(3).unwrap();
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
