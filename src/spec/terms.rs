// @arch module core: A tiny classifier for terms the rules do not know
//! Tiny binary classifier for terms outside the high-priority decision list.
//! The training examples mark candidate words with +. Training runs once
//! locally. Features include lexical identity, adjacent words and morphology.
use std::{collections::BTreeMap, sync::OnceLock};

const TRAINING: &str = "
write a function that checks the +balance of a +wallet
create a program that calculates the +median of a +sequence
implement a method that updates the +state of the +machine
prove that the +output contains the correct +value
verify that every +request has a +deadline
specify the +limit for each +connection
ensure the +queue preserves +order
generate code to compute a +checksum for each +packet
build an application which keeps the +cache +consistent
return the +length of the +longest +prefix
read a +message from the +socket
sort the +records by +timestamp
reject +duplicates before writing the +result
allow +access only when the +token is +valid
if a +transaction fails then restore the +snapshot
each +client receives a +response within the +timeout
the +parser accepts only +digits
the +server must never lose +data
a +counter cannot exceed the +maximum
an +integer is a +multiple of its +divisor
please write this in lean and show that it works
give me a simple example with a proof
make sure that this program will work as expected
";

type Weights = BTreeMap<String, f32>;

fn features(words: &[&str], i: usize) -> [String; 5] {
    let w = words[i];
    let prev = words.get(i.wrapping_sub(1)).copied().unwrap_or("^");
    let next = words.get(i + 1).copied().unwrap_or("$");
    let ending = w.chars().rev().take(2).collect::<String>();
    [
        format!("word={w}"),
        format!("after={prev}"),
        format!("before={next}"),
        format!("suffix={ending}"),
        format!("length={}", w.chars().count().min(7)),
    ]
}

fn score(weights: &Weights, features: &[String]) -> f32 {
    features.iter().filter_map(|k| weights.get(k)).sum()
}

fn fit() -> Weights {
    let mut data = vec![];
    for sentence in TRAINING.lines() {
        let raw: Vec<_> = sentence.split_whitespace().collect();
        let words: Vec<_> = raw.iter().map(|s| s.trim_start_matches('+')).collect();
        for (i, w) in raw.iter().enumerate() {
            data.push((
                features(&words, i),
                if w.starts_with('+') { 1.0 } else { 0.0 },
            ));
        }
    }
    let mut weights = Weights::new();
    for _ in 0..16 {
        for (x, y) in &data {
            let p = 1.0 / (1.0 + (-score(&weights, x)).exp());
            for feature in x {
                *weights.entry(feature.clone()).or_default() += 0.12 * (y - p);
            }
        }
    }
    weights
}

pub(super) fn priority(words: &[&str], i: usize) -> Option<u8> {
    static MODEL: OnceLock<Weights> = OnceLock::new();
    let value = score(MODEL.get_or_init(fit), &features(words, i));
    (value > 0.0).then(|| (30.0 + 8.0 * value).min(70.0) as u8)
}

#[test]
fn distinguishes_subjects_from_instructions() {
    let words = ["please", "verify", "the", "checksum", "of", "the", "packet"];
    assert!(priority(&words, 0).is_none());
    assert!(priority(&words, 3).is_some());
    assert!(priority(&words, 6).is_some());
}
