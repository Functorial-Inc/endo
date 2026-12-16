// @arch module core: Links a person confirmed between a phrase and a declaration
//! User-confirmed links. Positions use Unicode scalars, like the editor.
use super::*;
use std::ops::Range;

// @arch node: An exact quote, its position and its declaration
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Binding {
    pub start: usize,
    pub end: usize,
    pub exact: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interpretation: Option<String>,
    pub language: String,
    pub declaration: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    header: Option<String>,
    #[serde(default)]
    pub review: bool,
}

impl Binding {
    pub fn new(doc: &Document, span: Range<usize>, d: &Decl) -> Self {
        Self {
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

// @arch node: Move bindings with an edit, and flag the ones it touched
// Shift anchors outside an edit. Never silently attach a changed quote to a
// different occurrence, even if it happens to be identical.
pub(super) fn rebase(links: &mut [Binding], old: &str, new: &str) {
    if links.is_empty() || old == new {
        return;
    }
    let prefix = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = old
        .chars()
        .rev()
        .zip(new.chars().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (a, b) = (old.chars().count(), new.chars().count());
    let tail = suffix.min(a.min(b) - prefix);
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
