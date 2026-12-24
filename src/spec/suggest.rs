// @arch module core: Propose the next line of the intent while it is typed, offline
//! A closed-set classifier in the style of a typed-decision model: one pass over the text gives a
//! probability for each topic in `intents.txt`, and the topic decides which requirements to offer.
//! It is trained in memory when the editor opens, so nothing is downloaded and no text leaves the
//! machine. Everything it offers was written by hand. The author decides what to keep.
use super::*;
use std::{
    collections::{BTreeSet, HashMap},
    ops::Range,
    sync::OnceLock,
};

const CATALOGUE: &str = include_str!("intents.txt");
const EPOCHS: usize = 14;
const RATE: f32 = 0.7;
/// Below this, the text is not clearly about the topic.
const SURE: f32 = 0.3;

// @arch node: One topic: how an author might phrase it, a first sentence and requirements worth proving
struct Topic {
    name: &'static str,
    phrases: Vec<&'static str>,
    opener: &'static str,
    properties: Vec<&'static str>,
}

struct Model {
    topics: Vec<Topic>,
    weights: HashMap<String, Vec<f32>>,
}

// @arch node: A wording the agent offers and does not apply. The author accepts or drops it
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Proposal {
    /// Occurs exactly once in the intent. Empty to append.
    pub old: String,
    pub new: String,
    pub reason: String,
}

impl Proposal {
    /// Where it applies, or None once the intent has moved on.
    pub fn range(&self, spec: &str) -> Option<Range<usize>> {
        if self.old.is_empty() {
            let end = spec.trim_end().chars().count();
            return (!spec.contains(self.new.trim())).then_some(end..end);
        }
        let at = spec.find(&self.old)?;
        (spec.rfind(&self.old) == Some(at) && self.old != self.new).then(|| {
            let start = spec[..at].chars().count();
            start..start + self.old.chars().count()
        })
    }
}

// @arch node: What picking a suggestion does
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Act {
    /// Link the term to a declaration with Ctrl+K.
    Bind,
    /// The agent's wording: replace exactly the range it quoted, with a click or Tab.
    Write(Range<usize>, String),
    /// A sentence from the catalogue: replace the line the cursor is on, with a click or Tab.
    Line(&'static str),
    /// Go to the phrase, because only the author can answer.
    Answer,
    /// Go to a phrase whose property cannot be proved. Wordings that can follow it.
    Blocked,
    /// Go to a phrase with several wordings to choose from, which follow it.
    Choose,
    /// Put a command in the Agent input.
    Command(&'static str),
}

// @arch node: Where a row stands in the tree of suggestions
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Tree {
    #[default]
    Alone,
    /// The given number of children follow it.
    Parent(usize),
    Child,
}

// @arch node: One row of the suggestions box
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Advice {
    pub span: Range<usize>,
    pub term: String,
    pub question: String,
    pub act: Act,
    pub tree: Tree,
}

/// Add a row, with its choices under it.
fn branch(out: &mut Vec<Advice>, mut parent: Advice, children: Vec<Advice>) {
    if !children.is_empty() {
        parent.tree = Tree::Parent(children.len());
    }
    out.push(parent);
    out.extend(children.into_iter().map(|c| Advice {
        tree: Tree::Child,
        ..c
    }));
}

fn tokens(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn filler(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "the"
            | "of"
            | "to"
            | "in"
            | "into"
            | "is"
            | "are"
            | "be"
            | "it"
            | "its"
            | "that"
            | "this"
            | "and"
            | "or"
            | "for"
            | "by"
            | "with"
            | "on"
            | "at"
            | "as"
            | "from"
            | "each"
            | "every"
            | "all"
            | "any"
            | "must"
            | "should"
            | "shall"
            | "will"
            | "has"
            | "have"
            | "write"
            | "implement"
            | "create"
            | "make"
            | "build"
            | "prove"
            | "please"
            | "program"
            | "function"
            | "compute"
            | "when"
            | "which"
            | "i"
            | "want"
            | "me"
    )
}

/// A crude stem, so that sorted, sorts and sorting agree.
fn stem(word: &str) -> &str {
    let cut = ["ing", "ed", "es", "s"]
        .iter()
        .find_map(|end| word.strip_suffix(end).filter(|s| s.chars().count() >= 3))
        .filter(|_| !word.ends_with("ss"))
        .unwrap_or(word);
    cut.strip_suffix('e').unwrap_or(cut)
}

fn content(text: &str) -> BTreeSet<String> {
    tokens(text)
        .iter()
        .filter(|w| !filler(w))
        .map(|w| stem(w).to_owned())
        .collect()
}

/// Whole words and their beginnings. A word still being typed has only beginnings.
fn features(text: &str, typing: bool) -> Vec<String> {
    let words = tokens(text);
    let mut out = BTreeSet::new();
    for (i, w) in words.iter().enumerate() {
        let partial = typing && i + 1 == words.len();
        if filler(w) {
            continue;
        }
        if !partial {
            out.insert(format!("={}", stem(w)));
        }
        let cs: Vec<char> = w.chars().collect();
        for n in 3..=cs.len().min(6) {
            out.insert(cs[..n].iter().collect());
        }
    }
    out.into_iter().collect()
}

impl Model {
    fn get() -> &'static Self {
        static MODEL: OnceLock<Model> = OnceLock::new();
        MODEL.get_or_init(Self::fit)
    }

    fn read() -> Vec<Topic> {
        let mut topics: Vec<Topic> = vec![];
        for line in CATALOGUE.lines() {
            if let Some((name, phrases)) = line.strip_prefix("# ").and_then(|s| s.split_once(" | "))
            {
                topics.push(Topic {
                    name,
                    phrases: phrases.split("; ").collect(),
                    opener: "",
                    properties: vec![],
                });
            } else if let Some(topic) = topics.last_mut() {
                if let Some(s) = line.strip_prefix("> ") {
                    topic.opener = s;
                } else if let Some(s) = line.strip_prefix("- ") {
                    topic.properties.push(s);
                }
            }
        }
        topics
    }

    // @arch node: Fit a softmax over the topics by gradient descent, in milliseconds
    fn fit() -> Self {
        let topics = Self::read();
        let mut data = vec![];
        for (i, t) in topics.iter().enumerate() {
            let texts = t.phrases.iter().chain([&t.opener]).chain(&t.properties);
            data.extend(texts.map(|s| (i, features(s, false))));
        }
        let mut model = Self {
            weights: HashMap::new(),
            topics,
        };
        for _ in 0..EPOCHS {
            for (label, x) in &data {
                let p = model.score(x, 1.);
                let step = RATE / (x.len().max(1) as f32).sqrt();
                for f in x {
                    let w = model
                        .weights
                        .entry(f.clone())
                        .or_insert_with(|| vec![0.; p.len()]);
                    for (k, (w, p)) in w.iter_mut().zip(&p).enumerate() {
                        *w += step * (f32::from(u8::from(k == *label)) - p);
                    }
                }
            }
        }
        model
    }

    /// The probability of each topic, in one pass. Few words fit any topic closely, so the
    /// trained scores are too timid for real drafts, and `sharpness` corrects for that.
    fn judge(&self, x: &[String]) -> Vec<f32> {
        self.score(x, 2.)
    }

    fn score(&self, x: &[String], sharpness: f32) -> Vec<f32> {
        let mut out = vec![0f32; self.topics.len()];
        let scale = sharpness / (x.len().max(1) as f32).sqrt();
        for w in x.iter().filter_map(|f| self.weights.get(f)) {
            for (o, w) in out.iter_mut().zip(w) {
                *o += w * scale;
            }
        }
        let top = out.iter().copied().fold(f32::MIN, f32::max);
        for o in &mut out {
            *o = (*o - top).exp();
        }
        let sum: f32 = out.iter().sum();
        out.iter().map(|o| o / sum).collect()
    }
}

// @arch node: Train before the first key, off the drawing thread
pub(super) fn warm() {
    std::thread::spawn(Model::get);
}

/// Does each word of the draft begin a word of the sentence, in order?
/// Then the sentence says everything the author wrote, and ranks above other ideas.
fn keeps(draft: &str, sentence: &str) -> bool {
    let words = tokens(sentence);
    let mut rest = words.iter();
    let typed = tokens(draft);
    let solid = typed
        .iter()
        .filter(|w| !filler(w) && w.chars().count() >= 3)
        .count();
    solid > 0
        && typed
            .iter()
            .filter(|w| !matches!(w.as_str(), "a" | "an" | "the"))
            .all(|w| rest.any(|s| s.starts_with(w.as_str())))
}

fn begins(draft: &str, sentence: &str) -> bool {
    let mut s = sentence.chars().flat_map(char::to_lowercase);
    draft.chars().count() >= 2
        && draft
            .chars()
            .flat_map(char::to_lowercase)
            .all(|c| s.next() == Some(c))
}

pub(super) fn bullet(line: &str) -> Option<&str> {
    let line = line.trim_start();
    ["- ", "* ", "• "].into_iter().find(|b| line.starts_with(b))
}

// @arch node: Rank sentences that fit the draft at the cursor, then requirements the intent does not state yet
/// `cursor` is where the author is typing, or None when they are not. `known` holds properties
/// that are already proposed. Returns each sentence and its topic.
fn ideas(text: &str, cursor: Option<usize>, known: &[&str]) -> Vec<(&'static str, &'static str)> {
    let chars: Vec<char> = text.chars().collect();
    // In the middle of a line there is no draft to match.
    let at = cursor.filter(|&c| {
        c <= chars.len()
            && chars[c..]
                .iter()
                .take_while(|c| **c != '\n')
                .all(|c| *c == ' ')
    });
    let end = at.unwrap_or_else(|| text.trim_end().chars().count());
    let before: String = chars[..end].iter().collect();
    let line = before.rsplit('\n').next().unwrap_or_default();
    let mark = bullet(line);
    let mut start = before
        .char_indices()
        .rfind(|&(i, c)| {
            c == '\n'
                || matches!(c, '.' | '!' | '?') && before[i + 1..].starts_with(char::is_whitespace)
        })
        .map_or(0, |(i, _)| i + 1);
    let skip = before[start..].len() - before[start..].trim_start().len();
    start += skip;
    if let Some(b) = mark.filter(|b| before[start..].starts_with(b)) {
        start += b.len();
    }
    let closed = before.trim_end().ends_with(['.', '!', '?']) || before.trim().is_empty();
    let draft = if at.is_some() && !before.ends_with(['.', '!', '?']) {
        &before[start..]
    } else {
        ""
    };
    let first = before[..start]
        .trim_matches([' ', '\n', '-', '*', '•'])
        .is_empty()
        && (!draft.is_empty() || closed);
    let blank = text.trim().is_empty();
    let typing = at.is_some() && before.ends_with(char::is_alphanumeric);
    let model = Model::get();
    let mut p = model.judge(&features(text, typing && end == chars.len()));
    // An intent that names a Rust file is about that Rust. The words cannot say so as surely.
    let rust = text
        .split(|c: char| c.is_whitespace() || "`\"'(),".contains(c))
        .any(|w| {
            w.trim_end_matches(['.', ':', ';', '?', '!'])
                .ends_with(".rs")
        });
    for (p, topic) in p.iter_mut().zip(&model.topics) {
        if rust || topic.name == "rust" {
            *p = f32::from(u8::from(rust && topic.name == "rust"));
        }
    }

    // Everything but the sentence at the cursor.
    let mut elsewhere = before[..before.len() - draft.len()].to_owned();
    elsewhere.push('\n');
    elsewhere.extend(&chars[end..]);
    let mut stated: Vec<_> = elsewhere
        .split(['.', '\n', '!', '?'])
        .chain(known.iter().copied())
        .map(content)
        .collect();
    stated.retain(|s| !s.is_empty());
    let covered = |s: &str| {
        let c = content(s);
        stated
            .iter()
            .any(|t| c.intersection(t).count() * 5 >= c.len() * 3)
    };
    let mut found: Vec<(f32, _)> = vec![];
    for (t, &p) in model.topics.iter().zip(&p) {
        let sentences =
            std::iter::once((true, t.opener)).chain(t.properties.iter().map(|s| (false, *s)));
        for (i, (opener, s)) in sentences.enumerate() {
            // Earlier requirements of a topic are more basic.
            let order = i as f32 * 0.001;
            if opener && !(first && (blank || !draft.trim().is_empty())) || covered(s) {
                continue;
            }
            if blank {
                // Something to start from, in catalogue order.
                if opener {
                    found.push((0., (s, t.name)));
                }
            } else if begins(draft, s) {
                found.push((2. + p - order, (s, t.name)));
            } else if keeps(draft, s) {
                found.push((1. + p - order, (s, t.name)));
            } else if !opener && p >= SURE {
                found.push((p - order, (s, t.name)));
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.truncate(if blank { 6 } else { 4 });
    found.into_iter().map(|(_, idea)| idea).collect()
}

// @arch node: Everything that could move the spec forward, most urgent first
/// What the agent offered, then a failed check, blockers, questions, unclear terms and ideas.
/// Wordings for the same phrase are grouped under it.
pub(super) fn advise(
    doc: &Document,
    ds: &[Decl],
    issues: &[progress::Issue],
    failure: Option<(String, String)>,
    proposals: &[Proposal],
    cursor: Option<usize>,
) -> Vec<Advice> {
    let mut out = vec![];
    let known: Vec<_> = doc
        .progress
        .goals
        .iter()
        .map(|g| g.property.as_str())
        .collect();
    let mut ideas = ideas(&doc.spec, cursor, &known)
        .into_iter()
        .map(|(sentence, topic)| Advice {
            span: 0..0,
            term: sentence.to_owned(),
            question: topic.to_owned(),
            act: Act::Line(sentence),
            tree: Tree::Alone,
        });
    // Whoever is typing wants ideas for this line. Whoever is reading wants what is unclear.
    if cursor.is_some() {
        out.extend(ideas.by_ref());
    }
    let end = doc.spec.chars().count();
    let mut offers: Vec<(&str, Advice)> = vec![];
    for p in proposals {
        if let Some(span) = p.range(&doc.spec) {
            let mut new = p.new.clone();
            if p.old.is_empty() && span.start > 0 && !new.starts_with(char::is_whitespace) {
                new.insert(0, '\n');
            }
            let offer = Advice {
                term: if new.trim().is_empty() {
                    format!("Remove “{}”", p.old)
                } else {
                    p.new.trim().to_owned()
                },
                question: p.reason.clone(),
                act: Act::Write(span.clone(), new),
                span,
                tree: Tree::Alone,
            };
            offers.push((&p.old, offer));
        }
    }
    let mut alike = |phrase: &str| -> Vec<Advice> {
        let (same, rest) = std::mem::take(&mut offers)
            .into_iter()
            .partition(|(old, _)| !old.is_empty() && *old == phrase);
        offers = rest;
        same.into_iter().map(|(_, a)| a).collect()
    };
    // Blockers and questions claim the wordings for their phrase before the rest are shown.
    let mut troubled = vec![];
    for issue in issues {
        let mut children: Vec<_> = issue
            .wordings
            .iter()
            .map(|w| Advice {
                span: issue.span.clone(),
                term: w.clone(),
                question: String::new(),
                act: Act::Write(issue.span.clone(), w.clone()),
                tree: Tree::Child,
            })
            .collect();
        for offer in alike(&issue.phrase) {
            if children.iter().all(|c| c.term != offer.term) {
                children.push(offer);
            }
        }
        let (term, question, act) = if issue.blocked {
            if children.is_empty() {
                children.push(Advice {
                    span: issue.span.clone(),
                    term: "Ask the agent for wordings".into(),
                    question: "/reword".into(),
                    act: Act::Command("/reword"),
                    tree: Tree::Child,
                });
            }
            (issue.phrase.clone(), issue.reason.clone(), Act::Blocked)
        } else {
            let phrase = format!("“{}”", issue.phrase);
            (issue.reason.clone(), phrase, Act::Answer)
        };
        let parent = Advice {
            span: issue.span.clone(),
            term,
            question,
            act,
            tree: Tree::Alone,
        };
        branch(&mut troubled, parent, children);
    }
    for p in proposals {
        let mut same = alike(&p.old);
        if same.len() == 1 {
            out.append(&mut same);
        } else if let Some(first) = same.first() {
            let parent = Advice {
                span: first.span.clone(),
                term: p.old.clone(),
                question: "Choose a wording".into(),
                act: Act::Choose,
                tree: Tree::Alone,
            };
            branch(&mut out, parent, same);
        }
    }
    // What is left is added at the end of the intent.
    out.extend(offers.into_iter().map(|(_, a)| a));
    // The agent saw the failure before it offered a wording, so the wording comes first.
    if let Some((term, question)) = failure {
        out.push(Advice {
            span: end..end,
            term,
            question,
            act: Act::Command("/fix"),
            tree: Tree::Alone,
        });
    }
    out.append(&mut troubled);
    let mut terms = decision::suggest(&doc.spec, ds)
        .into_iter()
        .map(|s| Advice {
            span: s.span,
            term: s.term,
            question: s.question.to_owned(),
            act: Act::Bind,
            tree: Tree::Alone,
        });
    out.extend(terms.by_ref().take(3));
    out.extend(ideas);
    out.extend(terms);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_end(text: &str) -> Vec<(&'static str, &'static str)> {
        ideas(text, Some(text.chars().count()), &[])
    }

    #[test]
    fn the_catalogue_is_complete_and_every_topic_is_recognized() {
        let m = Model::get();
        assert!(m.topics.len() >= 30);
        let mut seen = BTreeSet::new();
        for (i, t) in m.topics.iter().enumerate() {
            assert!(
                t.opener.ends_with('.') && t.properties.len() >= 2,
                "{}",
                t.name
            );
            for s in t.properties.iter().chain([&t.opener]) {
                assert!(seen.insert(*s) && s.ends_with('.'), "{s}");
            }
            let p = m.judge(&features(t.opener, false));
            assert!(
                p[i] > SURE && p.iter().all(|q| *q <= p[i]),
                "{} {}",
                t.name,
                p[i]
            );
        }
        // Words it has not seen say nothing.
        let p = m.judge(&features("zxqv wobble", false));
        assert!(p.iter().all(|q| *q < SURE));
    }

    #[test]
    #[ignore = "prints the model's view of a few sentences and its speed"]
    fn probe() {
        let t = std::time::Instant::now();
        let m = Model::fit();
        println!("fit {:?}, {} features", t.elapsed(), m.weights.len());
        for text in [
            "Move money from one bank account to another",
            "put my customer records in order",
            "a traffic light controller",
            "reverse a str",
            "read csv",
            "zxqv wobble",
            "Write an aarch64 assembly file and prove that it always returns with exit code 0",
            "Always return exit code 0",
            "please write this in lean and show that it works",
            "The mayor opened a new library in the old town",
            "users can only read their own files",
            "a website for my dog",
            "compute the median",
            "undo and redo for a text editor",
        ] {
            let t = std::time::Instant::now();
            let p = m.judge(&features(text, true));
            let mut v: Vec<_> = p.iter().zip(&m.topics).map(|(p, t)| (*p, t.name)).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("{text}: {:?} {:?}", &v[..3], t.elapsed());
        }
    }

    #[test]
    fn suggestions_start_with_the_first_word_and_follow_the_topic() {
        let v = at_end("So");
        assert_eq!(v[0].0, "Sort a list of natural numbers in ascending order.");
        for (text, topic) in [
            ("Move money from one bank account to another", "transfer"),
            ("reverse a str", "reverse"),
            ("a traffic light controller", "statemachine"),
            ("λ read csv and parse in", "parser"),
            ("undo and redo for a text editor", "stack"),
            ("put my customer records in order", "sort"),
            ("The reader in src/spec/read.rs never crashes on a .spec.json file smaller than 64 MiB.", "rust"),
            ("src/half.rs never fails", "rust"),
        ] {
            let v = at_end(text);
            assert_eq!(v.first().map(|i| i.1), Some(topic), "{text}");
        }
        assert!(at_end("zxqv wobble").is_empty());
        assert_eq!(at_end("").len(), 6);
    }

    #[test]
    fn the_sentence_being_typed_ranks_first() {
        assert_eq!(at_end("Reverse a l")[0].0, "Reverse a list.");
        assert_eq!(at_end("- Reverse a list")[0].0, "Reverse a list.");
        // Once it is stated, its requirements follow.
        assert!(at_end("- Reverse a list.")[0]
            .0
            .starts_with("Reversing twice"));
        let s = at_end("Sort my records by date, newest first")[0].0;
        assert!(s.starts_with("The output"), "{s}");
        // A negation is not the sentence it negates.
        assert!(!keeps("never sort a list", "Sort a list."));
    }

    #[test]
    fn stated_and_proposed_requirements_are_not_offered_again() {
        let text = "Double a natural number. The result must be even.";
        let offered: Vec<_> = at_end(text).into_iter().map(|i| i.0).collect();
        assert!(offered.contains(&"The result is never smaller than the input."));
        assert!(!offered.iter().any(|s| s.contains("even")), "{offered:?}");
        let known = ["the result is at least the input, never smaller"];
        assert!(!ideas(text, None, &known)
            .iter()
            .any(|i| i.0.contains("smaller than")));
    }

    #[test]
    fn urgent_advice_comes_first_and_stale_proposals_disappear() {
        let mut doc = Document {
            spec: "Return 0 always".into(),
            ..Default::default()
        };
        doc.progress = progress::Progress::propose(
            &doc.spec,
            r#"[{"phrase":"always","property":"scope","question":"Even on errors?"}]"#,
        )
        .unwrap();
        let offers = [
            Proposal {
                old: "always".into(),
                new: "for every input".into(),
                reason: "“always” has no scope".into(),
            },
            Proposal {
                old: "gone".into(),
                new: "x".into(),
                reason: String::new(),
            },
        ];
        let failure = Some(("Lean failed · L1".into(), "error".into()));
        let v = advise(&doc, &[], &doc.issues(), failure, &offers, None);
        assert_eq!(v[0].act, Act::Command("/fix"));
        // The offered wording answers the question about the same phrase.
        assert_eq!(
            (v[1].term.as_str(), &v[1].act, v[1].tree),
            ("Even on errors?", &Act::Answer, Tree::Parent(1))
        );
        assert_eq!(v[2].act, Act::Write(9..15, "for every input".into()));
        assert_eq!(v[3].act, Act::Bind);
        assert_eq!(
            v.iter().filter(|a| matches!(a.act, Act::Write(..))).count(),
            1
        );
    }

    #[test]
    fn wordings_hang_under_their_phrase() {
        let mut doc = Document {
            spec: "It always passes audit quickly".into(),
            lean: "def main := 0".into(),
            ..Default::default()
        };
        doc.progress = progress::Progress::propose(
            &doc.spec,
            r#"[{"phrase":"audit","property":"p","question":"Which checklist?"},
                {"phrase":"always passes audit","property":"q","theorem":"passes"}]"#,
        )
        .unwrap();
        let goal = doc.progress.goals[1].clone();
        let offer = |old: &str, new: &str| Proposal {
            old: old.into(),
            new: new.into(),
            reason: "why".into(),
        };
        let show = |doc: &Document, offers: &[Proposal]| -> Vec<(Tree, String)> {
            advise(doc, &[], &doc.issues(), None, offers, None)
                .into_iter()
                .filter(|a| !matches!(a.act, Act::Bind | Act::Line(_)))
                .map(|a| (a.tree, a.term))
                .collect()
        };
        doc.progress.block(&goal, &doc.lean, "No checklist.");
        let v = show(&doc, &[]);
        assert_eq!(v[0], (Tree::Parent(1), "always passes audit".into()));
        assert_eq!(v[1].1, "Ask the agent for wordings");
        assert_eq!(v[2], (Tree::Alone, "Which checklist?".into()));
        let reply = "No checklist.\nREWORD balances\nREWORD adds up";
        doc.progress.block(&goal, &doc.lean, reply);
        let v = show(
            &doc,
            &[
                offer("quickly", "in a second"),
                offer("audit", "a balance check"),
                offer("quickly", "in a minute"),
                offer("always passes audit", "adds up"),
                offer("", "It stops."),
            ],
        );
        let names: Vec<_> = v.iter().map(|(t, s)| (*t, s.as_str())).collect();
        assert_eq!(
            names,
            [
                (Tree::Parent(2), "quickly"),
                (Tree::Child, "in a second"),
                (Tree::Child, "in a minute"),
                (Tree::Alone, "It stops."),
                (Tree::Parent(2), "always passes audit"),
                (Tree::Child, "balances"),
                (Tree::Child, "adds up"),
                (Tree::Parent(1), "Which checklist?"),
                (Tree::Child, "a balance check"),
            ]
        );
    }
}
