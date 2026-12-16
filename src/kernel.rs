// @arch module core: Conversation protocol and context planning, with no I/O
//! Endo's conversation protocol and context planner, kept independent of I/O.
//! Adapted from the original endo-kernel.

/// Who has to speak next.
#[derive(Clone, Copy)]
pub enum Phase {
    /// A user message is expected.
    User,
    /// The transcript may be sent: the model speaks next.
    Assistant,
    /// The model asked for tools. Only tool results are accepted until all are in.
    Tools,
}

// @arch node: Who speaks next, and how many tool results are missing
/// The state of a conversation, as far as the wire protocol cares.
#[derive(Clone, Copy)]
pub struct Protocol {
    pub phase: Phase,
    /// Tool calls that have no result yet. Zero unless `phase` is `Tools`.
    pub pending: u32,
}

/// One thing appended to the transcript.
#[derive(Clone, Copy)]
pub enum Event {
    /// The user said something.
    UserText,
    /// The model answered and asked for no tools.
    AssistantText,
    /// The model asked for this many tools (with or without text).
    AssistantCalls(u32),
    /// One tool result.
    ToolResult,
}

/// The empty conversation.
pub fn start() -> Protocol {
    Protocol {
        phase: Phase::User,
        pending: 0,
    }
}

// @arch node: Append one event, or refuse it
// @arch states protocol: Conversation protocol
/// Append one event. `None` means the event is illegal here and must not be recorded.
pub fn step(p: Protocol, e: Event) -> Option<Protocol> {
    match p.phase {
        Phase::User => match e {
            // @arch state protocol: User -> Assistant: UserText
            Event::UserText => Some(Protocol {
                phase: Phase::Assistant,
                pending: 0,
            }),
            _ => None,
        },
        Phase::Assistant => match e {
            // @arch state protocol: Assistant -> User: AssistantText
            Event::AssistantText => Some(Protocol {
                phase: Phase::User,
                pending: 0,
            }),
            Event::AssistantCalls(n) => {
                // @arch state protocol: Assistant -> Tools: AssistantCalls(n)
                if n == 0 {
                    None
                } else {
                    Some(Protocol {
                        phase: Phase::Tools,
                        pending: n,
                    })
                }
            }
            _ => None,
        },
        Phase::Tools => match e {
            Event::ToolResult => {
                // @arch state protocol: Tools -> Tools: ToolResult, more pending
                // @arch state protocol: Tools -> Assistant: the last ToolResult
                if p.pending == 0 {
                    None
                } else if p.pending == 1 {
                    Some(Protocol {
                        phase: Phase::Assistant,
                        pending: 0,
                    })
                } else {
                    Some(Protocol {
                        phase: Phase::Tools,
                        pending: p.pending - 1,
                    })
                }
            }
            _ => None,
        },
    }
}

/// True when the model is the one who speaks next.
pub fn may_send(p: Protocol) -> bool {
    matches!(p.phase, Phase::Assistant)
}

// @arch node: The guard on every request: replay the transcript and require the model to speak next
/// The guard run on every request before it leaves the process: replay the whole
/// transcript from the start, and allow the send only if every event was legal and
/// the model speaks next.
pub fn admissible(events: &[Event]) -> bool {
    let mut p = start();
    let mut i: usize = 0;
    while i < events.len() {
        match step(p, events[i]) {
            None => return false,
            Some(q) => p = q,
        }
        i += 1;
    }
    may_send(p)
}

/// Walk the history from the newest turn to the oldest and keep turns while they fit.
/// Returns the index of the oldest turn kept: turns `k..` are sent, turns `..k` are dropped.
pub fn fit(costs: &[u32], budget: u32) -> usize {
    let mut k: usize = costs.len();
    let mut left: u32 = budget;
    while k > 0 {
        let c = costs[k - 1];
        if c > left {
            return k;
        }
        left -= c;
        k -= 1;
    }
    k
}

// @arch node: Decide which old turns to drop so the request fits
/// Plan one request. `window` is the model's context size, `reserve_out` the room kept
/// for the answer, `fixed` the cost of what is always sent (system prompt, tool
/// definitions), `costs` the cost of each history turn, oldest first.
/// `None` means even the fixed part does not fit and nothing may be sent.
pub fn plan(window: u32, reserve_out: u32, fixed: u32, costs: &[u32]) -> Option<usize> {
    if reserve_out > window {
        return None;
    }
    let room = window - reserve_out;
    if fixed > room {
        return None;
    }
    Some(fit(costs, room - fixed))
}

/// A deliberately high token estimate for text of this many bytes.
/// The harness estimates one token per three bytes, plus one, without
/// depending on the tokenizer for ergo-1.0.
pub fn estimate(bytes: u32) -> u32 {
    bytes / 3 + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_round() {
        let ev = [
            Event::UserText,
            Event::AssistantCalls(2),
            Event::ToolResult,
            Event::ToolResult,
        ];
        assert!(admissible(&ev));
        assert!(!admissible(&ev[..3]));
        assert!(!admissible(&[Event::AssistantText]));
        assert!(!admissible(&[Event::UserText, Event::AssistantText]));
    }

    #[test]
    fn fits() {
        assert_eq!(fit(&[5, 5, 5], 10), 1);
        assert_eq!(fit(&[5, 5, 5], 100), 0);
        assert_eq!(fit(&[5, 5, 50], 10), 3);
        assert_eq!(plan(100, 20, 70, &[5, 5, 5]), Some(1));
        assert_eq!(plan(100, 20, 90, &[5]), None);
    }
}
