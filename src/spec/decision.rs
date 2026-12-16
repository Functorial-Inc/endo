// @arch module core: Rank the phrases worth clarifying, offline
//! Offline, hand-authored decision list. Predict a clarification type for
//! an unbound phrase. Priority orders the review queue, not confidence.
use super::Decl;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Suggestion {
    pub span: Range<usize>,
    pub term: String,
    pub question: &'static str,
}

fn classify(words: &[&str], i: usize) -> Option<(usize, u8, &'static str)> {
    let word = words[i];
    let next = words.get(i + 1).copied().unwrap_or_default();
    let number = |s: &str| s.chars().any(|c| c.is_ascii_digit());
    let prediction = match (word, next) {
        ("exit" | "status" | "return", "code" | "status") => (
            if words.get(i + 2).is_some_and(|v| number(v)) {
                3
            } else {
                2
            },
            100,
            "Which observable result?",
        ),
        ("at", "most" | "least") | ("less" | "greater", "than") | ("exactly", "once") => (
            if words.get(i + 2).is_some_and(|v| number(v)) {
                3
            } else {
                2
            },
            97,
            "What happens at the boundary?",
        ),
        ("always" | "never" | "every" | "all" | "any" | "each" | "forall" | "∀" | "∃", _) => {
            (1, 98, "Over which inputs and states?")
        }
        ("unless" | "except" | "only" | "if" | "when" | "until", _) => {
            (1, 87, "What is the precise guard?")
        }
        ("aarch64" | "arm64" | "x86_64" | "riscv" | "linux" | "macos" | "windows" | "wasm", _) => {
            (1, 94, "Which ABI and environment?")
        }
        (
            "fast" | "quickly" | "efficient" | "small" | "large" | "soon" | "recent" | "reasonable",
            _,
        ) => (1, 96, "What measurable limit?"),
        (
            "correct" | "valid" | "safe" | "secure" | "unique" | "sorted" | "stable" | "atomic"
            | "consistent" | "even" | "odd" | "positive" | "empty",
            _,
        ) => (1, 93, "Which predicate defines this?"),
        ("must" | "shall" | "should" | "may" | "eventually" | "terminate" | "terminates", _) => {
            (1, 85, "Which guarantee is required?")
        }
        ("zero" | "null" | "none" | "failure" | "error" | "overflow" | "timeout", _) => {
            (1, 84, "How is this case handled?")
        }
        ("return" | "returns" | "output" | "outputs" | "yields" | "produce" | "produces", _) => {
            (1, 78, "Which postcondition?")
        }
        (_, _) if number(word) => (
            if matches!(next, "ms" | "seconds" | "bytes" | "mb" | "gb" | "s") {
                2
            } else {
                1
            },
            90,
            "What units and bounds?",
        ),
        (
            "a" | "an" | "the" | "and" | "or" | "then" | "that" | "this" | "with" | "from" | "into"
            | "write" | "make" | "prove" | "show" | "check" | "file" | "function" | "program"
            | "given" | "such" | "which" | "using" | "define" | "implement",
            _,
        ) => return None,
        _ if word.chars().count() >= 3 => (
            1,
            super::terms::priority(words, i)?,
            "What is its type or meaning?",
        ),
        _ => return None,
    };
    Some(prediction)
}

// @arch node: Up to twelve open terms, most important first
pub(super) fn suggest(text: &str, ds: &[Decl]) -> Vec<Suggestion> {
    let chars: Vec<_> = text.chars().collect();
    let mut tokens = vec![];
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        let c = chars[i];
        i += 1;
        if c.is_alphanumeric()
            || c == '_'
            || (matches!(c, '-' | '+' | '−') && chars.get(i).is_some_and(char::is_ascii_digit))
        {
            while i < chars.len()
                && (chars[i].is_alphanumeric()
                    || chars[i] == '_'
                    || (chars[i] == '.'
                        && chars[i - 1].is_ascii_digit()
                        && chars.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
        } else if !matches!(c, '∀' | '∃') {
            continue;
        }
        tokens.push((
            start..i,
            chars[start..i].iter().collect::<String>().to_lowercase(),
        ));
    }
    let words: Vec<_> = tokens.iter().map(|(_, w)| w.as_str()).collect();
    let mut ranked = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let Some((len, score, question)) = classify(&words, i) else {
            i += 1;
            continue;
        };
        // Keep multi-word prompts within a sentence and a single line.
        if (i + 1..i + len).any(|j| {
            chars[tokens[j - 1].0.end..tokens[j].0.start]
                .iter()
                .any(|c| !matches!(c, ' ' | '\t' | ':' | '='))
        }) {
            i += 1;
            continue;
        }
        let span = tokens[i].0.start..tokens[i + len - 1].0.end;
        i += len;
        if ds
            .iter()
            .flat_map(|d| &d.links)
            .any(|r| r.start < span.end && span.start < r.end)
        {
            continue;
        }
        let term = chars[span.clone()].iter().collect();
        ranked.push((
            score,
            Suggestion {
                span,
                term,
                question,
            },
        ));
    }
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    ranked.into_iter().take(12).map(|(_, s)| s).collect()
}

#[test]
fn prioritizes_the_contract_and_skips_bound_phrases() {
    let d = super::Document {
        spec: "λ Write an aarch64 assembly file and prove that it always returns with exit code 0"
            .into(),
        ..Default::default()
    };
    let v = suggest(&d.spec, &[]);
    assert_eq!(
        v.iter()
            .take(3)
            .map(|s| s.term.as_str())
            .collect::<Vec<_>>(),
        ["exit code 0", "always", "aarch64"]
    );
    for s in &v {
        assert_eq!(
            d.spec
                .chars()
                .skip(s.span.start)
                .take(s.span.len())
                .collect::<String>(),
            s.term
        );
    }
    let d = super::Document {
        lean: "def n := 0 -- @spec exit code 0".into(),
        ..d
    };
    assert_eq!(suggest(&d.spec, &d.declarations())[0].term, "always");
}
