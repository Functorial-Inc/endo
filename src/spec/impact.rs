// @arch module core: Find the intent phrases an edit to Lean may have left behind
//! Which intent phrases an edit may have left behind. Textual and conservative:
//! it can ask for a needless review, and it never decides that a link is right.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// Blank out comments, keeping the line structure.
pub(super) fn code(lean: &str) -> String {
    let cs: Vec<char> = lean.chars().collect();
    let at = |i: usize| cs.get(i).copied().unwrap_or('\0');
    let mut out = String::new();
    let (mut i, mut depth) = (0, 0);
    while i < cs.len() {
        let c = cs[i];
        if c == '/' && at(i + 1) == '-' {
            depth += 1;
            i += 2;
        } else if depth > 0 {
            if c == '-' && at(i + 1) == '/' {
                depth -= 1;
                i += 1;
                out.push(' ');
            } else if c == '\n' {
                out.push(c);
            }
            i += 1;
        } else if c == '-' && at(i + 1) == '-' {
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
        } else if c == '\'' && at(i + 1) == '"' && at(i + 2) == '\'' {
            out.push_str("'\"'");
            i += 3;
        } else if c == '"' {
            let raw = i > 0 && cs[i - 1] == 'r' && (i < 2 || !ident(cs[i - 2]));
            out.push(c);
            i += 1;
            while i < cs.len() {
                out.push(cs[i]);
                i += 1;
                if cs[i - 1] == '"' {
                    break;
                }
                if cs[i - 1] == '\\' && !raw && i < cs.len() {
                    out.push(cs[i]);
                    i += 1;
                }
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn ident(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '\'' | '!' | '?')
}

pub(super) fn words(s: &str) -> BTreeSet<&str> {
    s.split(|c| !ident(c)).filter(|w| !w.is_empty()).collect()
}

/// The last component of a declared name, as other declarations may mention it.
pub(super) fn short(name: &str) -> &str {
    name.split(['(', '{', '[', ':'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('.')
        .rsplit('.')
        .next()
        .unwrap_or_default()
}

fn is_claim(kind: &str) -> bool {
    matches!(kind, "theorem" | "lemma" | "example")
}

/// A claim means its statement. Everything else means its whole body.
fn meaning(d: &Decl, lines: &[&str]) -> String {
    let body: Vec<_> = lines[d.line..d.end]
        .iter()
        .map(|l| l.trim_end())
        .filter(|l| !l.is_empty() && !l.trim_start().starts_with("deriving "))
        .collect();
    let body = body.join("\n");
    if !is_claim(&d.kind) {
        return body;
    }
    let mut depth = 0i32;
    let mut end = body.len();
    for (i, c) in body.char_indices() {
        match c {
            '(' | '[' | '{' | '⟨' => depth += 1,
            ')' | ']' | '}' | '⟩' => depth -= 1,
            ':' if depth == 0 && body[i..].starts_with(":=") => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    // `let x := …` puts := inside the statement. A quote may hide a bracket.
    // Compare such claims whole instead of guessing where the proof starts.
    let head = &body[..end];
    let unsure = head.contains('"') || ["let", "have"].iter().any(|w| words(head).contains(w));
    let text = if unsure { &body } else { head };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Code that can change what indexed declarations mean without being one:
/// variables, namespaces, notation, instances and anything the index misses.
fn context(ds: &[Decl], lines: &[&str]) -> Vec<String> {
    lines
        .iter()
        .enumerate()
        .filter(|(i, l)| {
            let l = l.trim();
            !l.is_empty()
                && !["import ", "#", "set_option ", "deriving "]
                    .iter()
                    .any(|p| l.starts_with(p))
                && !(l.starts_with("@[") && l.ends_with(']'))
                && !ds
                    .iter()
                    .any(|d| d.kind != "instance" && (d.line..d.end).contains(i))
        })
        .map(|(_, l)| l.trim_end().to_owned())
        .collect()
}

fn phrases(doc: &Document, d: &Decl) -> BTreeSet<String> {
    d.links
        .iter()
        .map(|r| doc.spec.chars().skip(r.start).take(r.len()).collect())
        .collect()
}

// @arch node: Index declarations with their phrases and dependencies, for the model
/// Declarations with the phrases and other declarations each one touches.
pub(super) fn outline(doc: &Document) -> Value {
    let ds = doc.declarations();
    let code = code(&doc.lean);
    let lines: Vec<_> = code.split('\n').collect();
    ds.iter()
        .map(|d| {
            let body = lines[d.line..d.end].join("\n");
            let used = words(&body);
            let uses: BTreeSet<_> = ds
                .iter()
                .filter(|o| o.line != d.line && o.name != o.kind && used.contains(short(&o.name)))
                .map(|o| &o.name)
                .collect();
            json!({"line":d.line+1,"end":d.end,"kind":d.kind,"name":d.name,
                "intent":phrases(doc, d),"uses":uses})
        })
        .collect()
}

// @arch node: Tie each Lean failure to its declaration, its source line and the phrases it serves
/// `output` is a failed check of exactly this document. The first entries matter most: a later
/// declaration often fails only because it uses an earlier one, which `after` names.
pub(super) fn failures(doc: &Document, output: &str) -> Vec<Value> {
    const SHOWN: usize = 8;
    let ds = doc.declarations();
    let lines: Vec<_> = doc.lean.split('\n').collect();
    let code = code(&doc.lean);
    let bodies: Vec<_> = code.split('\n').collect();
    let mut broken: Vec<&Decl> = vec![];
    let all = lean::failures(output);
    let mut out: Vec<Value> = all
        .iter()
        .take(SHOWN)
        .map(|(pos, message)| {
            let message: String = message.chars().take(800).collect();
            let Some((line, col, _)) = lean::position(&format!("{pos}{message}")) else {
                return json!({"message":message});
            };
            let mut v = json!({"line":line,"col":col,"message":message});
            if let Some(text) = line.checked_sub(1).and_then(|l| lines.get(l)) {
                v["source"] = json!(text.trim_end());
            }
            let home = ds.iter().find(|d| (d.line + 1..=d.end).contains(&line));
            if let Some(d) = home {
                v["declaration"] = json!(d.name);
                v["starts_at"] = json!(d.line + 1);
                v["intent"] = json!(phrases(doc, d));
                let body = bodies[d.line..d.end].join("\n");
                let used = words(&body);
                let cause = broken
                    .iter()
                    .find(|b| b.line != d.line && used.contains(short(&b.name)));
                if let Some(cause) = cause {
                    v["after"] = json!(cause.name);
                }
                if !broken.iter().any(|b| b.line == d.line) {
                    broken.push(d);
                }
            }
            v
        })
        .collect();
    if all.len() > SHOWN {
        out.push(json!({"more":all.len() - SHOWN}));
    }
    out
}

// @arch node: Compare two documents, and list linked phrases to review
/// Describe every linked phrase whose Lean meaning, or whose link, changed.
/// `settled` is a phrase the user has just reinterpreted themselves.
pub(super) fn review(before: &Document, after: &Document, settled: Option<&str>) -> Option<String> {
    let (old, new) = (before.declarations(), after.declarations());
    let (old_code, new_code) = (code(&before.lean), code(&after.lean));
    let old_lines: Vec<_> = old_code.split('\n').collect();
    let new_lines: Vec<_> = new_code.split('\n').collect();
    let old_meaning: Vec<_> = old.iter().map(|d| meaning(d, &old_lines)).collect();
    let new_meaning: Vec<_> = new.iter().map(|d| meaning(d, &new_lines)).collect();

    // Pair declarations, preferring identical ones so moves and repeats are quiet.
    let mut pair: Vec<Option<usize>> = vec![None; new.len()];
    let mut free: BTreeSet<usize> = (0..old.len()).collect();
    for same in [true, false] {
        for (i, d) in new.iter().enumerate() {
            if pair[i].is_none() {
                pair[i] = free.iter().copied().find(|&j| {
                    old[j].name == d.name && (!same || old_meaning[j] == new_meaning[i])
                });
                if let Some(j) = pair[i] {
                    free.remove(&j);
                }
            }
        }
    }

    let shared = context(&old, &old_lines) != context(&new, &new_lines);
    let mut dirty: BTreeMap<&str, &str> = free
        .iter()
        .map(|&j| (short(&old[j].name), old[j].name.as_str()))
        .collect();
    let mut why: Vec<Option<String>> = vec![None; new.len()];
    for (i, d) in new.iter().enumerate() {
        if pair[i].is_none_or(|j| old_meaning[j] != new_meaning[i]) {
            why[i] = Some(match (pair[i], is_claim(&d.kind)) {
                (None, _) => "new declaration".into(),
                (_, true) => "statement changed".into(),
                _ => "definition changed".into(),
            });
            if d.name != d.kind {
                dirty.insert(short(&d.name), &d.name);
            }
        }
    }
    // A statement also changes when a definition beneath it does.
    loop {
        let mut grew = false;
        for (i, d) in new.iter().enumerate() {
            if why[i].is_some() {
                continue;
            }
            let Some(root) = words(&new_meaning[i])
                .into_iter()
                .find_map(|w| dirty.get(w).copied())
            else {
                continue;
            };
            why[i] = Some(format!("depends on {root}, which changed"));
            if d.name != d.kind {
                dirty.insert(short(&d.name), root);
            }
            grew = true;
        }
        if !grew {
            break;
        }
    }

    let quote = |set: Vec<&String>| {
        set.iter()
            .map(|s| format!("`{s}`"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let keep = |set: BTreeSet<String>| -> BTreeSet<String> {
        set.into_iter()
            .filter(|s| Some(s.as_str()) != settled)
            .collect()
    };
    let mut items = vec![];
    for (i, d) in new.iter().enumerate() {
        let was = keep(pair[i].map_or_else(BTreeSet::new, |j| phrases(before, &old[j])));
        let now = keep(phrases(after, d));
        let reason = match &why[i] {
            Some(s) => s.as_str(),
            None if shared => "code outside the declarations changed",
            None if was != now => "link changed, Lean meaning did not",
            None => continue,
        };
        let kept = quote(was.intersection(&now).collect());
        let lost = quote(was.difference(&now).collect());
        let gained = quote(now.difference(&was).collect());
        let mut parts = vec![];
        if !kept.is_empty() {
            parts.push(format!("{kept} still reads the same"));
        }
        match (lost.is_empty(), gained.is_empty()) {
            (false, false) => parts.push(format!("{lost} is now {gained}")),
            (false, true) => parts.push(format!("{lost} is no longer linked")),
            (true, false) => parts.push(format!("{gained} is newly linked")),
            _ => {}
        }
        if !parts.is_empty() {
            let name = &d.name;
            let line = d.line + 1;
            items.push(format!("- L{line} {name}: {reason}. {}", parts.join("; ")));
        }
    }
    for &j in &free {
        let lost = keep(phrases(before, &old[j]));
        if !lost.is_empty() {
            items.push(format!(
                "- {}: removed. It was linked to {}",
                old[j].name,
                quote(lost.iter().collect())
            ));
        }
    }
    if items.is_empty() {
        return None;
    }
    let title = if before.spec == after.spec {
        "⚠ Review intent · its text did not change"
    } else {
        "⚠ Review intent · its text changed too"
    };
    let more = items.len().saturating_sub(12);
    items.truncate(12);
    if more > 0 {
        items.push(format!("- and {more} more"));
    }
    Some(format!("{title}\n{}", items.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAN: &str = "/- def ghost := 0 -/\ndef step (n : Nat) := n + 1\ndef run (n : Nat) := step n -- @spec exits\ntheorem ok (n : Nat) : run n = n + 1 := by -- @spec 0 status\n  decideq\ndef other := 3 -- @spec quiet";

    fn doc(lean: &str) -> Document {
        Document {
            spec: "It exits with a 0 status, quiet".into(),
            lean: lean.into(),
            ..Default::default()
        }
    }
    fn change(old: &str, new: &str) -> Option<String> {
        assert!(LEAN.contains(old));
        review(&doc(LEAN), &doc(&LEAN.replace(old, new)), None)
    }

    #[test]
    fn proofs_comments_and_moves_leave_intent_alone() {
        assert_eq!(change("decideq", "rfl"), None);
        assert_eq!(change("ghost := 0", "ghost := 1"), None);
        assert_eq!(change("/- def", "import Mathlib\n\n/- def"), None);
        assert_eq!(change("n = n + 1 := by", "n  =  n + 1 :=  by"), None);
    }

    #[test]
    fn meaning_changes_reach_every_dependent_phrase() {
        let s = change("n + 1\ndef run", "n + 2\ndef run").unwrap();
        assert!(s.contains("its text did not change"), "{s}");
        assert!(s.contains("L3 run: depends on step, which changed. `exits`"));
        assert!(s.contains("L4 ok: depends on step"), "{s}");
        assert!(!s.contains("quiet"), "{s}");
        let s = change("run n = n + 1", "run n = 1 + n").unwrap();
        assert!(s.contains("L4 ok: statement changed") && s.lines().count() == 2);
        let s = change("-- @spec 0 status", "").unwrap();
        assert!(s.contains("`0 status` is no longer linked"), "{s}");
        let s = change("def other := 3 -- @spec quiet", "").unwrap();
        assert!(s.contains("other: removed. It was linked to `quiet`"));
        let s = change("/- def", "variable (k : Nat)\n/- def").unwrap();
        assert_eq!(s.lines().count(), 4, "{s}");
    }

    #[test]
    fn intent_edits_and_settled_terms_are_distinguished() {
        let before = doc(LEAN);
        let mut after = doc(&LEAN.replace("0 status", "1 status"));
        after.spec = after.spec.replace("0 status", "1 status");
        let s = review(&before, &after, None).unwrap();
        assert!(s.contains("its text changed too"));
        assert!(s.contains("Lean meaning did not. `0 status` is now `1 status`"));
        let after = doc(&LEAN.replace(":= 3", ":= 4"));
        assert!(review(&before, &after, None).is_some());
        assert_eq!(review(&before, &after, Some("quiet")), None);
    }

    #[test]
    fn statements_end_at_the_proof_only_when_that_is_clear() {
        for (a, b, changed) in [
            (
                "(h : n = (2 : Nat)) : n = 2 := h",
                "(h : n = (2 : Nat)) : n = 2 := by simp [h]",
                false,
            ),
            (
                ": let x := 1; x = 1 := rfl",
                ": let x := 1; x = 2 := rfl",
                true,
            ),
            ("(n := 1) : n = n := rfl", "(n := 1) : n = 1 := rfl", true),
            (": \"(\" = \"(\" := rfl", ": \"(\" = \")\" := rfl", true),
        ] {
            let make = |s: &str| doc(&format!("theorem t {s} -- @spec quiet"));
            assert_eq!(review(&make(a), &make(b), None).is_some(), changed, "{a}");
        }
        assert_eq!(
            code("\"--\" ++ r\"\\\" -- x\n'\"' -- y"),
            "\"--\" ++ r\"\\\" \n'\"' "
        );
        assert_eq!(code("a /- b /- c -/\n d -/ e"), "a  \n  e");
    }

    #[test]
    fn failures_name_the_declaration_the_phrase_and_the_first_cause() {
        let out = "Lean failed\n2:28: error: type mismatch\n  n + 1\n5:2: error: unknown tactic\n99:0: error: gone\n4:0: warning: lint";
        let v = failures(&doc(&LEAN.replace("run n = n", "step n = n")), out);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0]["declaration"], "step");
        assert!(v[0]["message"].as_str().unwrap().contains("n + 1"));
        assert_eq!(v[1]["intent"], json!(["0 status"]));
        assert_eq!(
            (&v[1]["source"], &v[1]["starts_at"]),
            (&json!("  decideq"), &json!(4))
        );
        assert_eq!(v[1]["after"], "step");
        assert!(v[2].get("declaration").is_none());
        let many = "1:0: error: x\n".repeat(20);
        assert_eq!(failures(&doc(LEAN), &many).last().unwrap()["more"], 12);
    }

    #[test]
    fn outline_shows_links_and_dependencies() {
        let v = outline(&doc(LEAN));
        assert_eq!(v[1]["intent"], json!(["exits"]));
        assert_eq!(v[1]["uses"], json!(["step"]));
        assert_eq!(v[2]["line"], 4);
    }
}
