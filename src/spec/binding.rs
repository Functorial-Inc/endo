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
        self.declaration_index(doc, ds)
    }

    fn declaration_index(&self, doc: &Document, ds: &[Decl]) -> Option<usize> {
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
    // @arch node: Find uncovered requirements and suggested terms even when every prior link survives
    pub fn unbound_phrases(&self) -> Vec<String> {
        let mut phrases = Vec::new();
        for goal in &self.progress.goals {
            if !phrases.contains(&goal.phrase)
                && !self
                    .bindings
                    .iter()
                    .any(|b| b.line.is_some() && b.exact == goal.phrase)
            {
                phrases.push(goal.phrase.clone());
            }
        }
        for term in decision::suggest(&self.spec, &self.declarations()) {
            if !phrases.iter().any(|p| p.contains(&term.term)) {
                phrases.push(term.term);
            }
        }
        phrases
    }

    // @arch node: Bind existing definitions or append new ones without editing the original program
    pub fn apply_inspection(&mut self, phrases: &[String], reply: &str) -> Result<String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Inspection {
            review: String,
            bindings: Vec<Addition>,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Addition {
            phrase: String,
            line: Option<usize>,
            lean: Option<String>,
        }
        let raw = reply.trim();
        let inspection: Inspection = serde_json::from_str(
            raw.strip_prefix("```json")
                .and_then(|s| s.strip_suffix("```"))
                .unwrap_or(raw),
        )
        .context("Expected a source review and proposed bindings")?;
        let original = self.declarations();
        let mut next = self.clone();
        let mut notes = Vec::new();
        for Addition { phrase, line, lean } in inspection.bindings {
            ensure!(
                phrases.contains(&phrase)
                    && !phrase.trim().is_empty()
                    && !phrase.contains('\n')
                    && self.spec.contains(&phrase),
                "Unexpected binding phrase {phrase:?}"
            );
            let name = match (line, lean) {
                (Some(line), None) => {
                    let d = original
                        .iter()
                        .find(|d| d.line + 1 == line)
                        .context("Expected a declaration start line")?;
                    ensure!(
                        matches!(
                            d.kind.as_str(),
                            "def" | "abbrev" | "structure" | "inductive" | "class"
                        ),
                        "Only definitions can receive automatic links"
                    );
                    let offset = self.spec.find(&phrase).unwrap();
                    ensure!(
                        self.spec.rfind(&phrase) == Some(offset),
                        "Ambiguous phrase {phrase:?}"
                    );
                    let start = self.spec[..offset].chars().count();
                    let link = Binding::new(self, start..start + phrase.chars().count(), d);
                    ensure!(
                        link.target(self, &original).is_some(),
                        "Ambiguous declaration {}",
                        d.name
                    );
                    if !next.bindings.contains(&link) {
                        next.bindings.push(link);
                    }
                    d.name.clone()
                }
                (None, Some(lean)) => {
                    let code = source(&lean)?;
                    progress::validate_source(&code)?;
                    let first = code.lines().next().unwrap();
                    ensure!(
                        first.starts_with("def ")
                            && !first.contains("--")
                            && code
                                .lines()
                                .skip(1)
                                .all(|l| l.is_empty() || l.starts_with(char::is_whitespace)),
                        "Expected one definition with indented continuations"
                    );
                    let name = first
                        .split_whitespace()
                        .nth(1)
                        .context("Expected a definition name")?;
                    ensure!(
                        progress::name_ok(name)
                            && name != "main"
                            && !next.declarations().iter().any(|d| d.name == name)
                            && !self.progress.goals.iter().any(|g| g.theorem == name),
                        "Expected a fresh definition name, got {name}"
                    );
                    next.lean.push_str(&format!(
                        "\n\n{first} -- @spec {phrase}{}",
                        &code[first.len()..]
                    ));
                    name.to_owned()
                }
                _ => anyhow::bail!("Expected a line or new definition for {phrase:?}"),
            };
            notes.push(format!("- “{phrase}” → `{name}`"));
        }
        next.sync();
        if !notes.is_empty() {
            notes.insert(0, "**New bindings**".into());
            notes.push(String::new());
        }
        notes.push(clean(inspection.review.trim()));
        *self = next;
        Ok(notes.join("\n"))
    }

    pub fn user_bindings(&self) -> impl Iterator<Item = &Binding> {
        self.bindings.iter().filter(|b| b.origin == Origin::User)
    }

    // A vanished name has no source comment to remember its former link.
    pub fn editable_bindings(&self) -> Vec<Binding> {
        self.bindings
            .iter()
            .filter(|b| b.origin == Origin::User || (b.origin == Origin::Name && b.review))
            .cloned()
            .collect()
    }

    // @arch node: Keep links and goals attached when only a declaration's name changed
    /// Anything else that changed in the declaration leaves the link for a person to review.
    pub fn follow_renames(&mut self, before: &Self) {
        if self.lean == before.lean {
            return;
        }
        let (old, new) = (before.declarations(), self.declarations());
        let body = |doc: &Self, d: &Decl, from: &str, to: &str| {
            let lines: Vec<_> = doc.lean.split('\n').collect();
            let text = lines[d.line..d.end].join("\n");
            let mut out = String::new();
            let mut word = String::new();
            for c in text.trim_end().chars().chain(['\n']) {
                if c.is_alphanumeric() || matches!(c, '_' | '\'' | '.') {
                    word.push(c);
                    continue;
                }
                out.push_str(if word == from { to } else { &word });
                word.clear();
                out.push(c);
            }
            out
        };
        let has = |ds: &[Decl], d: &Decl| ds.iter().any(|o| o.name == d.name && o.kind == d.kind);
        for d in old.iter().filter(|d| d.name != d.kind && !has(&new, d)) {
            let mut found = new.iter().filter(|n| {
                n.kind == d.kind
                    && !has(&old, n)
                    && body(before, d, &d.name, &n.name) == body(self, n, "", "")
            });
            let (Some(n), None) = (found.next(), found.next()) else {
                continue;
            };
            for b in &mut self.bindings {
                if b.origin == Origin::User && b.declaration == d.name && b.kind == d.kind {
                    b.declaration.clone_from(&n.name);
                }
            }
            for g in &mut self.progress.goals {
                if g.theorem == d.name && progress::name_ok(&n.name) {
                    g.theorem.clone_from(&n.name);
                }
            }
        }
    }

    // @arch node: Invalidate the old verdict without relabelling the Lean as a new requirement
    pub fn revise_intent(&mut self, spec: String) {
        rebase(&mut self.bindings, &self.spec, &spec);
        self.spec = spec;
        self.workflow = None;
        self.progress.invalidate();
        self.sync();
    }

    // @arch node: Rebuild derived links and remember formerly linked names until intent review
    pub fn sync(&mut self) {
        // Before anything reads the lines: a doc comment joined to its declaration by an
        // escaped break hides that declaration and its links.
        if let Some(lean) = super::repair_breaks(&self.lean) {
            self.lean = lean;
        }
        self.version = if self.workflow.is_some() {
            VERSION
        } else if self.progress.empty() {
            1
        } else {
            2
        };
        let old = std::mem::take(&mut self.bindings);
        let names;
        (self.bindings, names) = old
            .into_iter()
            .partition::<Vec<_>, _>(|b| b.origin == Origin::User);
        let ds = self.declarations();
        let targets: Vec<_> = self.bindings.iter().map(|b| b.target(self, &ds)).collect();
        let mut derived = vec![];
        let lines: Vec<_> = self.lean.split('\n').collect();
        let mut lost = std::collections::BTreeSet::new();
        for mut b in names
            .into_iter()
            .filter(|b| b.origin == Origin::Name && b.exact == b.declaration)
        {
            if let Some(i) = b.declaration_index(self, &ds) {
                if ds[i].links.is_empty()
                    && !lines[ds[i].line].contains("-- @spec ")
                    && lost.insert(i)
                {
                    b.review = true;
                    b.line = None;
                    b.start = 0;
                    b.end = 0;
                    derived.push(b);
                }
            }
        }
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

    // @arch node: Limit regeneration to declarations that lost their last intact intent link
    pub fn stale_declarations(&self) -> Vec<Decl> {
        let ds = self.declarations();
        let lines: Vec<_> = self.lean.split('\n').collect();
        let mut stale = std::collections::BTreeSet::new();
        for b in &self.bindings {
            if b.language == "lean" && b.line.is_none() {
                if let Some(i) = b.declaration_index(self, &ds) {
                    stale.insert(i);
                }
            }
        }
        ds.into_iter()
            .enumerate()
            .filter_map(|(i, d)| {
                let lost_comment = lines[d.line]
                    .split_once("-- @spec ")
                    .is_some_and(|(_, quote)| !self.spec.contains(quote.trim()));
                (stale.contains(&i) || lost_comment).then_some(d)
            })
            .collect()
    }

    // @arch node: Splice validated replacements at their original lines and retain shared declarations
    pub fn refresh_links(&mut self, stale: &[Decl], reply: &str) -> Result<()> {
        let raw = reply.trim();
        let mut edits: std::collections::BTreeMap<usize, String> = serde_json::from_str(
            raw.strip_prefix("```json")
                .and_then(|s| s.strip_suffix("```"))
                .unwrap_or(raw),
        )
        .context("Expected replacement declarations by line")?;
        let mut lines: Vec<String> = self.lean.split('\n').map(str::to_owned).collect();
        for d in stale.iter().rev() {
            if !d.links.is_empty() {
                // The code still belongs to another phrase. Remove only a vanished annotation.
                if let Some((code, quote)) = lines[d.line].split_once("-- @spec ") {
                    if !self.spec.contains(quote.trim()) {
                        lines[d.line] = code.trim_end().to_owned();
                    }
                }
                continue;
            }
            let replacement = edits
                .remove(&(d.line + 1))
                .with_context(|| format!("Missing replacement for {}", d.name))?;
            let mut end = d.end;
            while end > d.line + 1
                && (lines[end - 1].trim().is_empty() || lines[end - 1].starts_with("--"))
            {
                end -= 1;
            }
            if replacement.trim().is_empty() {
                lines.drain(d.line..end);
                continue;
            }
            let lean = source(&replacement)?;
            progress::validate_source(&lean)?;
            let fragment = Document {
                spec: self.spec.clone(),
                lean,
                ..Default::default()
            };
            let ds = fragment.declarations();
            ensure!(
                ds.len() == 1
                    && ds[0].line == 0
                    && !ds[0].links.is_empty()
                    && fragment
                        .lean
                        .lines()
                        .next()
                        .unwrap()
                        .split_once("-- @spec ")
                        .is_some_and(|(_, quote)| !quote.trim().is_empty())
                    && fragment
                        .lean
                        .lines()
                        .skip(1)
                        .all(|l| l.is_empty() || l.starts_with(char::is_whitespace)),
                "Expected one declaration linked to the revised intent at L{}",
                d.line + 1
            );
            lines.splice(d.line..end, [fragment.lean]);
        }
        ensure!(edits.is_empty(), "Cannot replace an intact declaration");
        let mut next = self.clone();
        let ds = self.declarations();
        next.bindings.retain(|b| {
            b.line.is_some() || b.language != "lean" || b.declaration_index(self, &ds).is_none()
        });
        next.lean = lines.join("\n");
        next.sync();
        let declarations = next.declarations();
        ensure!(
            self.user_bindings()
                .filter(|b| b.line.is_some())
                .all(|b| b.target(&next, &declarations).is_some()),
            "Replacement would break an intact binding"
        );
        *self = next;
        Ok(())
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

// @arch node: Move bindings with an edit, and flag the ones it touched
// A paste can change both sides of a phrase. Only relocate an interior
// quote when both texts identify the same single occurrence.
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
        if link.origin != Origin::User || link.review || link.end <= prefix {
            continue;
        }
        if link.start >= a - tail && link.end <= a && link.start <= link.end {
            link.start = b - (a - link.start);
            link.end = b - (a - link.end);
            continue;
        }
        let unique = |text: &str| {
            let offset = text.find(&link.exact)?;
            (text.rfind(&link.exact) == Some(offset)).then(|| text[..offset].chars().count())
        };
        if link.start >= from.start && link.end <= from.end && unique(old) == Some(link.start) {
            if let Some(start) = unique(new) {
                link.start = start;
                link.end = start + link.exact.chars().count();
                continue;
            }
        }
        link.review = true;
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
fn a_rename_carries_links_but_a_change_of_meaning_does_not() {
    let mut before = Document {
        spec: "always double".into(),
        lean: "def twice (n : Nat) := n + n\ntheorem even : True := trivial".into(),
        ..Default::default()
    };
    let d = &before.declarations()[0];
    before.bindings.push(Binding::new(&before, 7..13, d));
    before.sync();
    for (name, rest, line) in [("dup", "n + n", Some(1)), ("dup", "n + 2", None)] {
        let mut after = before.clone();
        after.lean = after.lean.replace("twice", name).replace("n + n", rest);
        after.follow_renames(&before);
        after.sync();
        assert_eq!(
            after.user_bindings().next().unwrap().line,
            line,
            "{name} {rest}"
        );
    }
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
fn stale_names_and_user_links_survive_until_refresh() -> Result<()> {
    let mut doc = Document {
        spec: "∀ old keep value".into(),
        lean: "def old := 1\ndef shared := 2 -- @spec value\ndef other := 3".into(),
        ..Default::default()
    };
    let ds = doc.declarations();
    doc.bindings.push(Binding::new(&doc, 6..10, &ds[1]));
    doc.bindings.push(Binding::new(&doc, 11..16, &ds[2]));
    doc.sync();
    doc.revise_intent("∀ new keep number".into());
    doc.sync();
    let stale = doc.stale_declarations();
    assert_eq!(stale.len(), 3);
    let original = doc.clone();
    for bad in [
        r#"{"1":"","2":"","3":""}"#,
        r#"{"1":"def old := sorry -- @spec new","3":""}"#,
        r#"{"1":"def old := 0 -- @spec old","3":""}"#,
        r#"{"1":""}"#,
    ] {
        assert!(doc.refresh_links(&stale, bad).is_err());
        assert!(doc == original);
    }
    doc.refresh_links(
        &stale,
        r#"{"1":"def old := 4 -- @spec new","3":"def other := 5 -- @spec number"}"#,
    )?;
    assert_eq!(
        doc.lean,
        "def old := 4 -- @spec new\ndef shared := 2\ndef other := 5 -- @spec number"
    );
    assert!(doc.stale_declarations().is_empty());
    assert_eq!(doc.user_bindings().count(), 1);
    assert_eq!(doc.user_bindings().next().unwrap().exact, "keep");
    Ok(())
}

#[test]
fn repeated_quote_keeps_its_declaration_until_the_last_occurrence_is_gone() {
    let mut doc = Document {
        spec: "zero or zero".into(),
        lean: "def z := 0 -- @spec zero".into(),
        ..Default::default()
    };
    doc.sync();
    doc.revise_intent("zero or one".into());
    assert!(doc.stale_declarations().is_empty());
    doc.revise_intent("one or one".into());
    assert_eq!(doc.stale_declarations().len(), 1);
    doc.revise_intent("zero or one".into());
    assert!(doc.stale_declarations().is_empty());
}

#[test]
fn inspection_rejects_invalid_additions_as_a_unit() {
    let mut doc = Document {
        spec: "zero and one".into(),
        lean: "def zero := 0 -- @spec zero\ntheorem t : True := by trivial".into(),
        ..Default::default()
    };
    doc.sync();
    let before = doc.clone();
    for invalid in [
        json!({"phrase":"one","line":2}),
        json!({"phrase":"one","line":99}),
        json!({"phrase":"zero","line":1}),
        json!({"phrase":"one","lean":"def zero := 1"}),
        json!({"phrase":"one","lean":"def foo := sorry"}),
        json!({"phrase":"one","lean":"def foo := 1\ndef extra := 2"}),
    ] {
        let reply =
            json!({"review":"test","bindings":[{"phrase":"one","lean":"def first := 1"},invalid]});
        assert!(doc
            .apply_inspection(&["one".into()], &reply.to_string())
            .is_err());
        assert!(doc == before);
    }
}
