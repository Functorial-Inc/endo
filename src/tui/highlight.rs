// @arch module ui: Lean syntax colors
//! Lean 4 highlighting for comments, strings,
//! numbers, keywords, tactics, attributes, type-like names and the unicode operators.
//! Block comments nest and span lines, so the caller carries a `LeanState` across them.

use ratatui::style::{Modifier, Style};
use ratatui::text::Span;

use super::theme::Theme;

#[derive(Clone, Copy, Debug, Default)]
pub struct LeanState {
    /// Depth of `/- ... -/` nesting at the start of the next line.
    comment: u32,
}

#[rustfmt::skip]
const KEYWORDS: &[&str] = &[
    "theorem", "lemma", "def", "example", "abbrev", "instance", "structure", "class", "inductive", "coinductive", "where", "extends",
    "namespace", "section", "end", "open", "import", "export", "variable", "universe", "noncomputable", "private", "protected",
    "partial", "unsafe", "mutual", "deriving", "fun", "λ", "let", "have", "show", "from", "by", "do", "if", "then", "else",
    "match", "with", "for", "in", "return", "at", "calc", "termination_by", "decreasing_by", "set_option", "attribute", "macro",
    "macro_rules", "syntax", "notation", "infix", "infixl", "infixr", "prefix", "postfix", "elab", "opaque", "axiom", "local",
    "scoped", "omit", "include", "mut", "unless", "try", "catch", "finally", "break", "continue", "Type", "Prop", "Sort",
];

#[rustfmt::skip]
const TACTICS: &[&str] = &[
    "intro", "intros", "rintro", "apply", "exact", "refine", "refine'", "rw", "rwa", "rewrite", "erw", "simp", "simp_all", "simpa",
    "dsimp", "simp?", "norm_num", "omega", "linarith", "nlinarith", "positivity", "polyrith", "ring", "ring_nf", "field_simp",
    "decide", "native_decide", "induction", "cases", "rcases", "obtain", "constructor", "use", "exists", "existsi", "unfold",
    "aesop", "gcongr", "contradiction", "exfalso", "by_contra", "by_cases", "push_neg", "specialize", "subst", "assumption",
    "trivial", "rfl", "tauto", "ext", "funext", "congr", "suffices", "change", "conv", "split", "left", "right", "exact?",
    "apply?", "first", "repeat", "all_goals", "any_goals", "focus", "case", "next", "skip", "done", "nofun", "nomatch",
    "infer_instance", "symm", "trans", "calc", "norm_cast", "push_cast", "exact_mod_cast", "lift", "zify", "qify", "interval_cases",
    "fin_cases", "clear", "rename_i", "set", "generalize", "induction'", "cases'", "match_target", "bound", "grind",
];

/// Names that read as types even though they are spelled in Unicode.
const TYPE_GLYPHS: &[char] = &['ℕ', 'ℤ', 'ℚ', 'ℝ', 'ℂ'];

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_char(c: char) -> bool {
    is_ident_start(c)
        || c.is_ascii_digit()
        || c == '\''
        || c == '!'
        || c == '?'
        || c == '.'
        || ('₀'..='₉').contains(&c)
}

#[rustfmt::skip]
fn is_op(c: char) -> bool {
    matches!(c, '→' | '←' | '↔' | '∀' | '∃' | '∧' | '∨' | '¬' | '≤' | '≥' | '≠' | '∘' | '∈' | '∉' | '⊆' | '⊂' | '∩' | '∪' | '×' | '⟨' | '⟩' | '⊢' | '↦' | '∑' | '∏' | '∫' | '⁻' | '•' | '≃' | '≅' | '⇑' | '∣' | '⋯' | ':' | '=' | '<' | '>' | '+' | '-' | '*' | '/' | '^' | '|' | '&' | '%' | '$' | '@' | '!' | '⦃' | '⦄' | '∅' | '⊤' | '⊥' | '∞')
}

pub fn highlight(line: &str, st: &mut LeanState, th: &Theme, base: Style) -> Vec<Span<'static>> {
    let cs: Vec<char> = line.chars().collect();
    let mut out: Vec<Span<'static>> = Vec::new();
    let comment = base.fg(th.muted).add_modifier(Modifier::ITALIC);
    let push = |out: &mut Vec<Span<'static>>, s: String, style: Style| {
        if !s.is_empty() {
            out.push(Span::styled(s, style));
        }
    };
    let mut i = 0;
    while i < cs.len() {
        // Inside a block comment: run to its end, minding nesting.
        if st.comment > 0 {
            let start = i;
            while i < cs.len() && st.comment > 0 {
                if cs[i] == '/' && cs.get(i + 1) == Some(&'-') {
                    st.comment += 1;
                    i += 2;
                } else if cs[i] == '-' && cs.get(i + 1) == Some(&'/') {
                    st.comment -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            push(&mut out, cs[start..i].iter().collect(), comment);
            continue;
        }
        let c = cs[i];
        if c == '-' && cs.get(i + 1) == Some(&'-') {
            push(&mut out, cs[i..].iter().collect(), comment);
            break;
        }
        if c == '/' && cs.get(i + 1) == Some(&'-') {
            st.comment = 1;
            push(&mut out, "/-".into(), comment);
            i += 2;
            continue;
        }
        if c == '"' {
            let start = i;
            i += 1;
            while i < cs.len() && cs[i] != '"' {
                if cs[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(cs.len());
            push(&mut out, cs[start..i].iter().collect(), base.fg(th.string));
            continue;
        }
        if c == '@' && cs.get(i + 1) == Some(&'[') {
            let start = i;
            while i < cs.len() && cs[i] != ']' {
                i += 1;
            }
            i = (i + 1).min(cs.len());
            push(&mut out, cs[start..i].iter().collect(), base.fg(th.muted));
            continue;
        }
        if c == '#' && cs.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) {
            let start = i;
            i += 1;
            while i < cs.len() && cs[i].is_ascii_alphanumeric() {
                i += 1;
            }
            push(
                &mut out,
                cs[start..i].iter().collect(),
                base.fg(th.kw).add_modifier(Modifier::BOLD),
            );
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < cs.len()
                && (cs[i].is_ascii_alphanumeric()
                    || cs[i] == '.' && cs.get(i + 1).is_some_and(|d| d.is_ascii_digit()))
            {
                i += 1;
            }
            push(&mut out, cs[start..i].iter().collect(), base.fg(th.num));
            continue;
        }
        if TYPE_GLYPHS.contains(&c) {
            push(&mut out, c.to_string(), base.fg(th.ty));
            i += 1;
            continue;
        }
        if c == 'λ' {
            push(
                &mut out,
                c.to_string(),
                base.fg(th.kw).add_modifier(Modifier::BOLD),
            );
            i += 1;
            continue;
        }
        if is_ident_start(c) {
            let start = i;
            while i < cs.len() && is_ident_char(cs[i]) {
                i += 1;
            }
            // A trailing '.' belongs to the punctuation, not the name.
            while i > start + 1 && cs[i - 1] == '.' {
                i -= 1;
            }
            let word: String = cs[start..i].iter().collect();
            let style = if word == "sorry" || word == "admit" {
                base.fg(th.bad)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
            } else if KEYWORDS.contains(&word.as_str()) {
                base.fg(th.kw).add_modifier(Modifier::BOLD)
            } else if TACTICS.contains(&word.as_str()) {
                base.fg(th.tactic)
            } else if word
                .split('.')
                .next_back()
                .and_then(|p| p.chars().next())
                .is_some_and(|c| c.is_uppercase())
            {
                base.fg(th.ty)
            } else {
                base
            };
            push(&mut out, word, style);
            continue;
        }
        if is_op(c) {
            let start = i;
            while i < cs.len() && is_op(cs[i]) && !(cs[i] == '-' && cs.get(i + 1) == Some(&'-')) {
                i += 1;
            }
            let s: String = cs[start..i].iter().collect();
            let style = if s.contains('⊢') {
                base.fg(th.lean).add_modifier(Modifier::BOLD)
            } else {
                base.fg(th.op)
            };
            push(&mut out, s, style);
            continue;
        }
        // Plain run: spaces, brackets, commas and anything we do not know.
        let start = i;
        i += 1;
        while i < cs.len() {
            let d = cs[i];
            if is_ident_start(d)
                || d.is_ascii_digit()
                || is_op(d)
                || d == '"'
                || d == '#'
                || TYPE_GLYPHS.contains(&d)
                || d == 'λ'
                || (d == '/' && cs.get(i + 1) == Some(&'-'))
            {
                break;
            }
            i += 1;
        }
        push(&mut out, cs[start..i].iter().collect(), base);
    }
    out
}

/// Fenced blocks tagged lean, or untagged ones that open like Lean source.
pub fn is_lean(lang: &str, first_line: Option<&str>) -> bool {
    let lang = lang.trim().to_ascii_lowercase();
    if lang == "lean" || lang == "lean4" {
        return true;
    }
    if !lang.is_empty() {
        return false;
    }
    let Some(l) = first_line else { return false };
    let w = l.split_whitespace().next().unwrap_or("");
    matches!(
        w,
        "theorem"
            | "lemma"
            | "def"
            | "example"
            | "import"
            | "open"
            | "namespace"
            | "structure"
            | "inductive"
            | "instance"
            | "--"
            | "/-"
            | "@[simp]"
            | "#eval"
            | "#check"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::theme::DARK;

    fn styled(line: &str, st: &mut LeanState) -> Vec<(String, Style)> {
        highlight(line, st, &DARK, Style::default())
            .into_iter()
            .map(|s| (s.content.into_owned(), s.style))
            .collect()
    }

    #[test]
    fn keeps_every_character() {
        let mut st = LeanState::default();
        let src = "theorem foo (n : ℕ) : n + 0 = n := by simp -- done";
        let joined: String = styled(src, &mut st).into_iter().map(|(s, _)| s).collect();
        assert_eq!(joined, src);
    }

    #[test]
    fn colours_the_parts() {
        let mut st = LeanState::default();
        let s = styled(
            "theorem t : ∀ x : Nat, x = x := by intro x; rfl -- ok \"s\"",
            &mut st,
        );
        let of = |w: &str| s.iter().find(|(t, _)| t == w).and_then(|(_, st)| st.fg);
        assert_eq!(of("theorem"), Some(DARK.kw));
        assert_eq!(of("Nat"), Some(DARK.ty));
        assert_eq!(of("intro"), Some(DARK.tactic));
        assert_eq!(of("∀"), Some(DARK.op));
        assert!(s.last().unwrap().0.starts_with("-- ok"));
    }

    #[test]
    fn block_comments_span_lines() {
        let mut st = LeanState::default();
        let a = styled("def x := 1 /- start", &mut st);
        assert_eq!(a.last().unwrap().0, " start");
        let b = styled("still /- nested -/ comment -/ def", &mut st);
        assert_eq!(b[0].0, "still /- nested -/ comment -/");
        assert_eq!(b.last().unwrap().0, "def");
        assert_eq!(b.last().unwrap().1.fg, Some(DARK.kw));
    }

    #[test]
    fn sorry_stands_out() {
        let mut st = LeanState::default();
        let s = styled("  sorry", &mut st);
        assert_eq!(s.last().unwrap().1.fg, Some(DARK.bad));
    }

    #[test]
    fn spots_lean_blocks() {
        assert!(is_lean("lean", None));
        assert!(is_lean("", Some("theorem t : True := trivial")));
        assert!(!is_lean("", Some("cargo build")));
        assert!(!is_lean("rust", Some("def")));
    }
}
