// @arch module remote: Model catalog and the streamed messages API
//! Functorial's model catalog and streamed messages API, or a local program in its place.
pub mod local;

use crate::accounting::{Price, Usage};
use crate::auth::{self, Gateway};
use crate::backend::{self, Inference};
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub const MODEL: &str = "ergo-1.0";
const SSE: &str = "text/event-stream";
const LIMIT: usize = 16 * 1024 * 1024;

// @arch node: Distinguish a truncated generation from transport errors and invalid streams
#[derive(Debug)]
pub struct OutputLimit;

impl std::fmt::Display for OutputLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("model reached its output limit")
    }
}
impl std::error::Error for OutputLimit {}

pub const SMALL_STEP: &str = "A response exceeded its output limit and was discarded.
Split the remaining work into small steps. Make at most one small tool call per response.
Use completed tool results and never repeat completed actions. If finished or tools are
unavailable, give a concise final answer with any remaining blockers.";

// @arch node: One catalog entry: window, output limit and price
#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    pub id: String,
    pub window: u32,
    pub max_output: u32,
    pub price: Price,
    #[serde(skip)]
    pub provider: Inference,
}

// @arch node: The default model's ID, to show before the catalog is read
pub fn label() -> String {
    match backend::current().inference {
        Inference::Functorial => MODEL.into(),
        local => local::catalog(local).swap_remove(0).id,
    }
}

// @arch node: The default model of the chosen provider
pub async fn preferred(id: &Gateway) -> Result<Model> {
    let name = label();
    models(id)
        .await?
        .into_iter()
        .find(|m| m.id == name)
        .with_context(|| format!("{name} unavailable"))
}

// @arch node: Fetch and validate the model catalog
// @arch io gateway: GET /infer/v1/models
pub async fn models(id: &Gateway) -> Result<Vec<Model>> {
    let provider = backend::current().inference;
    if provider != Inference::Functorial {
        return Ok(local::catalog(provider));
    }
    #[derive(Deserialize)]
    struct Catalog {
        data: Vec<Model>,
    }
    // @arch step turn 26: inference -> gateway: GET /infer/v1/models
    let r = auth::checked(id.get("/infer/v1/models").await?).await?;
    let body = auth::read_capped(r, 1024 * 1024).await?;
    let models = serde_json::from_str::<Catalog>(&body)
        .context("invalid model catalog")?
        .data;
    ensure!(!models.is_empty(), "no models available at this gateway");
    for m in &models {
        let p = m.price;
        ensure!(
            !m.id.is_empty()
                && !m.id.contains(char::is_whitespace)
                && m.id == auth::clean(&m.id)
                && m.window > m.max_output
                && m.max_output > 0
                && [p.input, p.output, p.cache_read, p.cache_write]
                    .iter()
                    .all(|n| n.is_finite() && *n >= 0.0),
            "invalid model metadata"
        );
    }
    Ok(models)
}

impl Model {
    // @arch node: Stream one model call, and report its usage even when it fails
    // @arch io gateway: POST /infer/v1/messages, answered as server-sent events
    pub async fn complete(
        &self,
        id: &Gateway,
        body: &Value,
        mut on_text: impl FnMut(&str),
        usage: &mut Option<Usage>,
    ) -> Result<Reply> {
        if self.provider != Inference::Functorial {
            return local::complete(self, body, on_text, usage).await;
        }
        // @arch step turn 70: inference -> gateway: POST /infer/v1/messages
        let response = id.post("/infer/v1/messages", body, SSE).await?;
        let mut response = auth::checked(response).await?;
        let mut stream = Stream {
            request_id: request_id(response.headers()),
            ..Stream::default()
        };
        let mut line = Vec::new();
        let mut bytes = 0;
        // @arch step turn 80: gateway --> inference: SSE deltas until [DONE]
        while let Some(chunk) = response.chunk().await? {
            bytes += chunk.len();
            ensure!(bytes <= LIMIT, "model response exceeds 16 MiB");
            // A network chunk can split a UTF-8 character or a tool's JSON arguments.
            for piece in chunk.split_inclusive(|b| *b == b'\n') {
                line.extend_from_slice(piece);
                if piece.ends_with(b"\n") {
                    if stream.feed(&line, &mut on_text)? {
                        // @arch step turn 90: inference --> agent: text as it arrives, then a Reply
                        return stream.finish_with_usage(self.price, usage);
                    }
                    line.clear();
                }
            }
        }
        if !line.is_empty() && stream.feed(&line, &mut on_text)? {
            return stream.finish_with_usage(self.price, usage);
        }
        // An interrupted response must never launch a command, even if its
        // final tool fragment happened to parse as valid JSON.
        *usage = Usage::from_chunk(&stream.usage, self.price);
        bail!("model stream closed before [DONE]")
    }
}

// Only a single ID issued by the gateway can identify a rateable answer.
// A missing or malformed header must never break the conversation.
fn request_id(headers: &reqwest::header::HeaderMap) -> Option<String> {
    let mut ids = headers.get_all("x-request-id").iter();
    let id = ids.next()?.to_str().ok()?;
    (ids.next().is_none()
        && id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    .then(|| id.to_owned())
}

#[derive(Debug, Default)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

// @arch node: A complete answer: text, tool calls and a rateable request ID
#[derive(Debug)]
pub struct Reply {
    pub request_id: Option<String>,
    pub text: String,
    pub calls: Vec<Call>,
}

#[derive(Default)]
struct Stream {
    request_id: Option<String>,
    text: String,
    calls: BTreeMap<u64, Call>,
    stop: Option<String>,
    usage: Value,
}

impl Stream {
    // @arch node: Fold one SSE line into text, tool calls and usage
    /// Returns true on the terminal SSE marker.
    fn feed(&mut self, line: &[u8], on_text: &mut impl FnMut(&str)) -> Result<bool> {
        let Some(data) = std::str::from_utf8(line)?.strip_prefix("data:") else {
            return Ok(false);
        };
        let data = data.trim();
        if data == "[DONE]" {
            return Ok(true);
        }
        if data.is_empty() {
            return Ok(false);
        }
        let event: Value = serde_json::from_str(data).context("invalid model stream")?;
        if let Some(err) = event.get("error").filter(|e| !e.is_null()) {
            bail!(
                "model error: {}",
                auth::clean(
                    err["message"]
                        .as_str()
                        .or(err.as_str())
                        .unwrap_or("stream failed")
                )
            );
        }
        if event["usage"].is_object() {
            self.usage = event["usage"].clone();
        }
        let choice = &event["choices"][0];
        let delta = &choice["delta"];
        if let Some(text) = delta["content"].as_str().filter(|s| !s.is_empty()) {
            self.text.push_str(text);
            on_text(text);
        }
        if let Some(parts) = delta["tool_calls"].as_array() {
            for part in parts {
                let slot = part["index"].as_u64().unwrap_or(0);
                let call = self.calls.entry(slot).or_default();
                if let Some(id) = part["id"].as_str().filter(|s| !s.is_empty()) {
                    call.id = id.to_owned();
                }
                if let Some(name) = part["function"]["name"].as_str() {
                    call.name.push_str(name);
                }
                if let Some(args) = part["function"]["arguments"].as_str() {
                    call.arguments.push_str(args);
                }
            }
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            self.stop = Some(reason.to_owned());
        }
        Ok(false)
    }

    // Charge once, even if a length stop makes the reply unusable.
    fn finish_with_usage(self, price: Price, usage: &mut Option<Usage>) -> Result<Reply> {
        *usage = Usage::from_chunk(&self.usage, price);
        self.finish()
    }

    // @arch node: Accept a reply only if the stream ended in a usable state
    fn finish(self) -> Result<Reply> {
        match self.stop.as_deref() {
            Some("length") => bail!(OutputLimit),
            Some("tool_calls") if self.calls.is_empty() => bail!("missing tool calls"),
            Some("tool_calls") => (),
            _ if !self.calls.is_empty() => bail!("incomplete tool response"),
            Some("stop" | "end_turn") | None => (),
            Some(other) => bail!("model stopped early ({other})"),
        }
        ensure!(
            !self.text.trim().is_empty() || !self.calls.is_empty(),
            "model returned no answer"
        );
        let mut calls = Vec::new();
        for (slot, mut call) in self.calls {
            ensure!(!call.name.is_empty(), "model omitted a tool name");
            if call.id.is_empty() {
                call.id = format!("call_{slot}");
            }
            ensure!(
                !calls.iter().any(|c: &Call| c.id == call.id),
                "duplicate tool call id"
            );
            if call.arguments.is_empty() {
                call.arguments = "{}".into();
            }
            calls.push(call);
        }
        Ok(Reply {
            request_id: self
                .request_id
                .filter(|_| matches!(self.stop.as_deref(), Some("stop" | "end_turn"))),
            text: self.text,
            calls,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_unambiguous_gateway_id_and_a_complete_answer_can_be_rated() {
        let mut headers = reqwest::header::HeaderMap::new();
        assert_eq!(request_id(&headers), None);
        let id = "1234567890abcdef1234567890abcdef";
        for invalid in [id.to_uppercase(), id[1..].to_owned(), "g".repeat(32)] {
            headers.insert("x-request-id", invalid.parse().unwrap());
            assert_eq!(request_id(&headers), None);
        }
        headers.insert("X-Request-Id", id.parse().unwrap());
        assert_eq!(request_id(&headers).as_deref(), Some(id));
        headers.append("x-request-id", id.parse().unwrap());
        assert_eq!(request_id(&headers), None);
        for stop in [None, Some("stop"), Some("end_turn")] {
            let stream = Stream {
                text: "answer".into(),
                stop: stop.map(str::to_owned),
                request_id: Some(id.into()),
                ..Stream::default()
            };
            assert_eq!(
                stream.finish().unwrap().request_id.as_deref(),
                stop.map(|_| id)
            );
        }
    }

    #[test]
    fn interleaved_calls_preserve_order_and_math() {
        let mut stream = Stream::default();
        let mut visible = String::new();
        for line in [
            r#"data: {"choices":[{"delta":{"reasoning_content":"private"}}]}"#,
            r#"data: {"choices":[{"delta":{"content":"Check ∀","tool_calls":[{"index":1,"id":"b","function":{"name":"read_file","arguments":"{\"pa"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"a","function":{"name":"list_dir","arguments":"{}"}},{"index":1,"function":{"arguments":"th\":\"π\"}"}}]},"finish_reason":"tool_calls"}]}"#,
            "data: [DONE]",
        ] {
            stream
                .feed(line.as_bytes(), &mut |text| visible.push_str(text))
                .unwrap();
        }
        let reply = stream.finish().unwrap();
        assert_eq!(visible, "Check ∀");
        assert_eq!(reply.text, visible);
        assert_eq!(reply.calls[0].id, "a");
        assert_eq!(reply.calls[1].arguments, r#"{"path":"π"}"#);
    }

    #[test]
    fn only_final_usage_counts_even_at_the_output_limit() {
        let price = Price {
            input: 1.,
            output: 3.,
            cache_read: 0.03,
            cache_write: 1.25,
        };
        let mut stream = Stream::default();
        for line in [
            r#"data: {"usage":{"prompt_tokens":10,"completion_tokens":1},"choices":[]}"#,
            r#"data: {"choices":[{"delta":{"content":"partial"},"finish_reason":"length"}]}"#,
            r#"data: {"usage":{"prompt_tokens":5200,"completion_tokens":310,"prompt_tokens_details":{"cached_tokens":4800}},"choices":[]}"#,
        ] {
            stream.feed(line.as_bytes(), &mut |_| {}).unwrap();
        }
        let mut usage = None;
        assert!(stream
            .finish_with_usage(price, &mut usage)
            .unwrap_err()
            .is::<OutputLimit>());
        let u = usage.unwrap();
        assert_eq!((u.input, u.read, u.output), (400, 4800, 310));
        assert!((u.cost - 0.001474).abs() < 1e-12);
    }

    #[test]
    fn damaged_responses_cannot_drive_tools() {
        for line in [r#"data: {"error":{"message":"out of memory"}}"#, "data: {"] {
            assert!(Stream::default()
                .feed(line.as_bytes(), &mut |_| {})
                .is_err());
        }
        let mut incomplete = Stream::default();
        incomplete.feed(br#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"shell","arguments":"{}"}}]}}]}"#, &mut |_| {}).unwrap();
        assert!(incomplete.finish().is_err());
        let mut stream = Stream::default();
        stream.feed(br#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"write_file"}}]},"finish_reason":"length"}]}"#, &mut |_| {}).unwrap();
        assert!(stream.finish().is_err());
    }
}
