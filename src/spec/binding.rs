// @arch module core: Links a person confirmed between a phrase and a declaration
//! Links from intent to Lean. docs/spec-format.md describes the stored form. Positions use Unicode scalars, like the editor.
use super::*;
use std::ops::Range;

// @arch node: An exact quote, its position and its declaration
/// Who made a link. Endo rebuilds every link that the user did not make.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Origin {
    /// Files from before 0.16.9 hold only these, unlabelled.
    #[default]
    User,
    /// An `-- @spec` comment on the declaration.
    Comment,
    /// The intent mentions the declaration by name.
    Name,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Binding {
    #[serde(default)]
    pub origin: Origin,
    pub start: usize,
    pub end: usize,
    pub exact: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interpretation: Option<String>,
    pub language: String,
    pub declaration: String,
    pub kind: String,
    /// 1-based line of the declaration, present only while the link holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    header: Option<String>,
    #[serde(default)]
    pub review: bool,
}

impl Binding {
    pub fn new(doc: &Document, span: Range<usize>, d: &Decl) -> Self {
        Self {
            origin: Origin::User,
            line: Some(d.line + 1),
            exact: doc.spec.chars().skip(span.start).take(span.len()).collect(),
            interpretation: None,
            start: span.start,
            end: span.end,
            language: "lean".into(),
            declaration: d.name.clone(),
            kind: d.kind.clone(),
            header: (d.name == d.kind)
                .then(|| doc.lean.lines().nth(d.line).unwrap_or_default().to_owned()),
            review: false,
        }
    }
    // @arch node: The declaration it points at, unless that is ambiguous or stale
    pub fn target(&self, doc: &Document, ds: &[Decl]) -> Option<usize> {
        if self.review
            || self.language != "lean"
            || self.exact.is_empty()
            || self.end.checked_sub(self.start)? != self.exact.chars().count()
            || !doc
                .spec
                .chars()
                .skip(self.start)
                .take(self.end - self.start)
                .eq(self.exact.chars())
        {
            return None;
        }
        let mut hits = ds.iter().enumerate().filter(|(_, d)| {
            d.kind == self.kind
                && d.name == self.declaration
                && self
                    .header
                    .as_ref()
                    .is_none_or(|h| doc.lean.lines().nth(d.line) == Some(h.as_str()))
        });
        let (i, _) = hits.next()?;
        hits.next().is_none().then_some(i)
    }
}

impl Document {
    pub fn user_bindings(&self) -> impl Iterator<Item = &Binding> {
        self.bindings.iter().filter(|b| b.origin == Origin::User)
    }

    // @arch node: Select the document format and rebuild derived intent links
    /// The result depends on nothing else, so stored links cannot drift from the text.
    pub fn sync(&mut self) {
        self.version = if self.workflow.is_some() {
            VERSION
        } else if self.progress.empty() {
            1
        } else {
            2
        };
        self.bindings.retain(|b| b.origin == Origin::User);
        let ds = self.declarations();
        let targets: Vec<_> = self.bindings.iter().map(|b| b.target(self, &ds)).collect();
        let mut derived = vec![];
        let lines: Vec<_> = self.lean.split('\n').collect();
        for (i, d) in ds.iter().enumerate() {
            let comment = lines[d.line]
                .split_once("-- @spec ")
                .map(|(_, s)| s.trim())
                .filter(|s| !s.is_empty());
            let origin = if comment.is_some() {
                Origin::Comment
            } else {
                Origin::Name
            };
            for span in &d.links {
                let mine =
                    |(b, t): (&Binding, &Option<usize>)| *t == Some(i) && (b.start..b.end) == *span;
                if !self.bindings.iter().zip(&targets).any(mine) {
                    derived.push(Binding {
                        origin,
                        ..Binding::new(self, span.clone(), d)
                    });
                }
            }
            // Keep a comment visible when the intent no longer contains its phrase.
            if let Some(phrase) = comment.filter(|s| !self.spec.contains(s)) {
                derived.push(Binding {
                    origin,
                    exact: phrase.into(),
                    line: None,
                    review: true,
                    ..Binding::new(self, 0..0, d)
                });
            }
        }
        for (b, target) in self.bindings.iter_mut().zip(targets) {
            b.line = target.map(|i| ds[i].line + 1);
        }
        self.bindings.extend(derived);
        // Stable, because the user's bindings of one phrase apply in order.
        self.bindings.sort_by_key(|b| b.start);
    }
}

/// The range that differs, in the old text and in the new one.
fn changed(old: &str, new: &str) -> (Range<usize>, Range<usize>) {
    let same =
        |pairs: &mut dyn Iterator<Item = (char, char)>| pairs.take_while(|(a, b)| a == b).count();
    let prefix = same(&mut old.chars().zip(new.chars()));
    let suffix = same(&mut old.chars().rev().zip(new.chars().rev()));
    let (a, b) = (old.chars().count(), new.chars().count());
    let tail = suffix.min(a.min(b) - prefix);
    (prefix..a - tail, prefix..b - tail)
}

/// A phrase being reworded, possibly over many keystrokes. Comparing with the text
/// from before the first one tells which phrase the new words belong to.
pub(super) struct Reword {
    base: Document,
    spec: String,
    lean: String,
}

// @arch node: Carry a reworded phrase into its -- @spec comments
/// Returns the Lean file for the new intent. The caller records both as one change.
pub(super) fn follow(slot: &mut Option<Reword>, before: &Document, spec: &str) -> Option<String> {
    let going = slot
        .take()
        .filter(|r| r.spec == before.spec && r.lean == before.lean);
    let (base, (lean, more)) = going
        .and_then(|r| Some((r.base.clone(), reworded(&r.base, &before.lean, spec)?)))
        .or_else(|| Some((before.clone(), reworded(before, &before.lean, spec)?)))?;
    if more {
        *slot = Some(Reword {
            base,
            spec: spec.into(),
            lean: lean.clone(),
        });
    }
    (lean != before.lean).then_some(lean)
}

/// `None` if the change from `base` to `spec` is not inside a commented phrase.
/// `lean` is `base.lean` with the comments as they are now. The flag is false once
/// the person seems to have moved on to the words after the phrase.
fn reworded(base: &Document, lean: &str, spec: &str) -> Option<(String, bool)> {
    let (from, to) = changed(&base.spec, spec);
    let grown = to.len();
    let mut lines: Vec<String> = lean.split('\n').map(Into::into).collect();
    let (mut inside, mut more) = (false, true);
    for d in base.declarations() {
        let Some((_, phrase)) = base.lean.split('\n').nth(d.line)?.split_once("-- @spec ") else {
            continue;
        };
        let phrase = phrase.trim();
        let len = phrase.chars().count();
        // Text typed against the edge of a phrase is not part of it.
        let Some(start) = base.spec.match_indices(phrase).find_map(|(i, _)| {
            let start = base.spec[..i].chars().count();
            let end = start + len;
            let within = if from.is_empty() {
                start < from.start && from.end < end
            } else {
                start <= from.start && from.end <= end
            };
            (len > 0 && within).then_some(start)
        }) else {
            continue;
        };
        inside = true;
        let new: String = spec
            .chars()
            .skip(start)
            .take(len - from.len() + grown)
            .collect();
        let new = new.trim();
        // Another occurrence still carries the old phrase, or there is nothing to name.
        if new.is_empty() || new.contains('\n') || spec.contains(phrase) {
            continue;
        }
        let (code, now) = lines[d.line].split_once("-- @spec ")?;
        let words = |s: &str| s.split_whitespace().count();
        if words(new) > words(phrase)
            && now != phrase
            && new
                .strip_prefix(now)
                .is_some_and(|s| s.starts_with(char::is_whitespace))
        {
            more = false;
            continue;
        }
        lines[d.line] = format!("{code}-- @spec {new}");
    }
    inside.then(|| (lines.join("\n"), more))
}

// @arch node: Move bindings with an edit, and flag the ones it touched
// Shift anchors outside an edit. Never silently attach a changed quote to a
// different occurrence, even if it happens to be identical.
pub(super) fn rebase(links: &mut [Binding], old: &str, new: &str) {
    if links.is_empty() || old == new {
        return;
    }
    let (from, to) = changed(old, new);
    let (a, b) = (old.chars().count(), new.chars().count());
    let prefix = from.start;
    debug_assert_eq!(a - from.end, b - to.end);
    let tail = a - from.end;
    for link in links {
        if link.review || link.end <= prefix {
            continue;
        }
        if link.start >= a - tail && link.end <= a && link.start <= link.end {
            link.start = b - (a - link.start);
            link.end = b - (a - link.end);
        } else {
            link.review = true;
        }
    }
}

#[test]
fn anchors_follow_edits_and_refuse_ambiguous_targets() {
    let mut doc = Document {
        spec: "∀ always".into(),
        lean: "def ok := true".into(),
        ..Default::default()
    };
    doc.bindings
        .push(Binding::new(&doc, 2..8, &doc.declarations()[0]));
    rebase(&mut doc.bindings, &doc.spec, "a ∀ always");
    doc.spec = "a ∀ always".into();
    doc.lean.insert_str(0, "-- move\n");
    assert_eq!(doc.declarations()[0].links.first(), Some(&(4..10)));
    doc.lean.push_str("\ndef ok := false");
    assert!(doc.declarations().iter().all(|d| d.links.is_empty()));
    doc.lean = "def ok := true".into();
    rebase(&mut doc.bindings, &doc.spec, "a ∀ almost");
    assert!(doc.bindings[0].review);
    assert!(doc.declarations()[0].links.is_empty());
}

#[test]
fn stored_links_follow_the_text_and_keep_user_bindings() {
    let mut doc = Document {
        spec: "∀ x, twice x is even".into(),
        lean: "def twice := 2\ntheorem t : 1 = 1 := rfl -- @spec even\ndef k := 0 -- @spec gone"
            .into(),
        ..Default::default()
    };
    let show = |doc: &Document| -> Vec<_> {
        doc.bindings
            .iter()
            .map(|b| (b.origin, b.exact.clone(), b.start, b.line))
            .collect()
    };
    doc.sync();
    let derived = [
        (Origin::Comment, "gone".into(), 0, None),
        (Origin::Name, "twice".into(), 5, Some(1)),
        (Origin::Comment, "even".into(), 16, Some(2)),
    ];
    assert_eq!(show(&doc), derived);
    assert!(doc.bindings[0].review);
    let once = doc.clone();
    doc.sync();
    assert!(doc == once);

    // A user binding replaces the same derived link, and outlives its comment.
    let d = &doc.declarations()[1];
    doc.bindings.push(Binding::new(&doc, 16..20, d));
    doc.lean = format!("\n{}", doc.lean.replace(" -- @spec even", ""));
    doc.sync();
    assert_eq!(
        show(&doc)[2..],
        [(Origin::User, "even".into(), 16, Some(3))]
    );
    // Removing the declaration keeps the user's link, but it no longer holds.
    doc.lean = "def twice := 2".into();
    doc.sync();
    assert_eq!(show(&doc)[1], (Origin::User, "even".into(), 16, None));

    let old = r#"{"spec":"n","bindings":[{"start":0,"end":1,"exact":"n","language":"lean","declaration":"n","kind":"def"}]}"#;
    assert_eq!(
        Document::parse(old.as_bytes()).unwrap().bindings[0].origin,
        Origin::User
    );
    assert!(Document::parse(br#"{"version":99,"spec":""}"#).is_err());
}

#[test]
fn documented_example_matches_the_format() {
    let page = include_str!("../../docs/spec-format.md");
    let json = page
        .split("```json\n")
        .nth(1)
        .and_then(|s| s.split("```").next())
        .unwrap();
    let mut doc = Document::parse(json.as_bytes()).unwrap();
    doc.sync();
    let value: Value = serde_json::from_str(json).unwrap();
    assert_eq!(serde_json::to_value(doc).unwrap(), value);
}

#[test]
fn comments_follow_a_reworded_phrase_through_every_keystroke() {
    let lean =
        "def a := 0 -- @spec 0 status\ndef b := a -- @spec exits\ndef c := 1 -- @spec 0 status";
    let mut doc = Document {
        spec: "∀ runs, it exits with 0 status".into(),
        lean: lean.into(),
        ..Default::default()
    };
    let mut slot = None;
    let mut go = |doc: &mut Document, spec: &str| {
        if let Some(lean) = follow(&mut slot, doc, spec) {
            doc.lean = lean;
        }
        doc.spec = spec.into();
        doc.sync();
    };
    for spec in [
        "∀ runs, it exits with  status",
        "∀ runs, it exits with 1 status",
    ] {
        go(&mut doc, spec);
    }
    assert_eq!(doc.lean, lean.replace("0 status", "1 status"));
    assert!(doc.bindings.iter().all(|b| b.line.is_some()));
    // Going on with the sentence does not stretch the phrase.
    for tail in [" ", " a", " an", " and"] {
        go(&mut doc, &format!("∀ runs, it exits with 1 status{tail}"));
    }
    assert_eq!(doc.lean, lean.replace("0 status", "1 status"));
    // Deleting a phrase one character at a time and typing another.
    for word in ["exit", "ex", "", "h", "hal", "halts"] {
        go(&mut doc, &format!("∀ runs, it {word} with 1 status and"));
    }
    assert!(doc.lean.contains("def b := a -- @spec halts\n"));
    // Edits elsewhere, or next to a phrase, leave the comments alone.
    let now = doc.lean.clone();
    go(&mut doc, "∀ valid runs, it halts with 1 status and");
    go(&mut doc, "∀ valid runs, it halts early with 1 status and");
    assert_eq!(doc.lean, now);
    // One of two occurrences: the other keeps the link.
    let mut two = Document {
        spec: "zero or zero".into(),
        lean: "def z := 0 -- @spec zero".into(),
        ..Default::default()
    };
    go(&mut two, "zero or none");
    assert!(two.lean.ends_with("zero") && two.bindings.len() == 1);
}
