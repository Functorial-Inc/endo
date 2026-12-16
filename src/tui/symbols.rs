// @arch module ui: The Lean `\name` abbreviation table
//! Lean's `\name` abbreviations for the input box: `\N` is ℕ, `\forall` is ∀, `\<>` is ⟨⟩.
//! The table is `abbreviations.json` of the Lean 4 VS Code extension (Apache 2.0), unchanged,
//! so a name typed here gives what it gives in a Lean file. `\^c` and `\_c` are added from
//! the Unicode script tables for every character that has one, so scripts are not limited to
//! the subset Lean's own table carries.
//! The script maps in math.json are Unicode 17.0 single-character decompositions.
//! TeX commands are separate because some names differ (in Lean, \int inserts ℤ).

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;
use std::sync::LazyLock;

#[derive(Deserialize)]
pub struct Math {
    pub sup: BTreeMap<char, char>,
    pub sub: BTreeMap<char, char>,
    pub symbols: BTreeMap<String, String>,
    pub relations: BTreeMap<String, String>,
    pub operators: BTreeSet<String>,
}

pub static MATH: LazyLock<Math> =
    LazyLock::new(|| serde_json::from_str(include_str!("math.json")).expect("math symbol table"));

static INPUT: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    let mut names: BTreeMap<String, String> =
        serde_json::from_str(include_str!("abbreviations.json")).expect("Lean abbreviations");
    for (prefix, scripts) in [('^', &MATH.sup), ('_', &MATH.sub)] {
        for (base, glyph) in scripts {
            names
                .entry(format!("{prefix}{base}"))
                .or_insert_with(|| glyph.to_string());
        }
    }
    names
});

/// The names that start with `prefix`, in byte order.
fn with_prefix<'a>(
    prefix: &'a str,
) -> impl Iterator<Item = (&'static String, &'static String)> + 'a {
    INPUT
        .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
        .take_while(move |(k, _)| k.starts_with(prefix))
}

/// Some name starts with `s`, so typing can go on.
pub fn is_prefix(s: &str) -> bool {
    with_prefix(s).next().is_some()
}

/// `s` is a name and no longer name starts with it, so it can be replaced at once.
pub fn complete(s: &str) -> bool {
    let mut it = with_prefix(s);
    matches!((it.next(), it.next()), (Some((k, _)), None) if k == s)
}

/// The symbol for `s`: its own, or that of the shortest name that starts with it.
/// It comes in two parts, the text before the cursor and the text after it.
pub fn symbol(s: &str) -> Option<(Vec<char>, Vec<char>)> {
    if s.is_empty() {
        return None;
    }
    let v = match INPUT.get(s) {
        Some(v) => v,
        None => with_prefix(s).min_by_key(|(k, _)| k.chars().count())?.1,
    };
    let (a, b) = v.split_once("$CURSOR").unwrap_or((v, ""));
    Some((a.chars().collect(), b.chars().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sym(s: &str) -> String {
        let (a, b) = symbol(s).unwrap();
        a.into_iter().chain(b).collect()
    }

    #[test]
    fn the_table_is_the_lean_one() {
        assert_eq!(INPUT.len(), 2078);
        assert!(INPUT.values().all(|v| !v.is_empty()));
        for (name, want) in [
            ("N", "ℕ"),
            ("Z", "ℤ"),
            ("R", "ℝ"),
            ("C", "ℂ"),
            ("Q", "ℚ"),
            ("forall", "∀"),
            ("exists", "∃"),
            ("langle", "⟨"),
            ("rangle", "⟩"),
            ("^2", "²"),
            ("_1", "₁"),
            ("to", "→"),
            ("\\", "\\"),
        ] {
            assert_eq!(sym(name), want, "{name}");
        }
    }

    #[test]
    fn a_prefix_gives_the_shortest_name() {
        assert!(is_prefix("alp"));
        assert!(!is_prefix("alpha "));
        assert!(complete("alpha"));
        assert!(!complete("N"));
        assert_eq!(sym("alp"), "α");
        assert_eq!(symbol("<>"), Some((vec!['⟨'], vec!['⟩'])));
        assert_eq!(symbol(""), None);
        assert_eq!(symbol("zzzz"), None);
    }

    /// What typing `text` into the input box leaves there.
    fn typed(text: &str) -> String {
        let mut e = super::super::editor::Editor::default();
        for c in text.chars() {
            e.insert(c);
        }
        e.string()
    }

    #[test]
    fn every_name_typed_then_a_space_becomes_its_symbol() {
        // A space extends no name, so it ends every one of them, also those that are the start
        // of a longer name (\N of \Nat, \to of \top), and the symbol is what the table says.
        // Where the symbol holds $CURSOR, the space lands there.
        let mut wrong = Vec::new();
        for (name, value) in INPUT.iter() {
            assert!(!is_prefix(&format!("{name} ")) || name == "+", "{name:?}");
            let (before, after) = value.split_once("$CURSOR").unwrap_or((value, ""));
            let want = format!("{before} {after}");
            let got = typed(&format!("\\{name} "));
            if got != want {
                wrong.push((name.clone(), got, want));
            }
        }
        assert!(
            wrong.is_empty(),
            "{} of {}: {:?}",
            wrong.len(),
            INPUT.len(),
            &wrong[..wrong.len().min(20)]
        );
        // The names that come from Lean's own table are all there, as Lean has them.
        let lean: BTreeMap<String, String> =
            serde_json::from_str(include_str!("abbreviations.json")).unwrap();
        assert_eq!(lean.len(), 1865);
        assert!(lean.iter().all(|(k, v)| INPUT.get(k) == Some(v)));
    }

    #[test]
    fn the_symbols_mathematicians_type_most() {
        for (input, want) in [
            // Number systems, short and long.
            ("\\bbZ", "ℤ"),
            ("\\bbN", "ℕ"),
            ("\\bbR", "ℝ"),
            ("\\bbQ", "ℚ"),
            ("\\bbC", "ℂ"),
            ("\\N ", "ℕ "),
            ("\\Z ", "ℤ "),
            ("\\R ", "ℝ "),
            // Superscripts and subscripts: digits, letters, signs.
            ("x\\^2", "x²"),
            ("x\\^n ", "xⁿ "),
            ("x\\^i ", "xⁱ "),
            ("x\\^-\\^1", "x⁻¹"),
            ("x\\^-1", "x⁻¹"),
            ("x\\^+ ", "x⁺ "),
            ("a\\_1", "a₁"),
            ("a\\_0", "a₀"),
            ("a\\_i", "aᵢ"),
            ("a\\_n", "aₙ"),
            ("a\\_+", "a₊"),
            ("a\\_- ", "a₋ "),
            ("a\\_w", "a₝"),
            // Greek.
            ("\\alpha", "α"),
            ("\\a ", "α "),
            ("\\b ", "β "),
            ("\\G ", "Γ "),
            ("\\epsilon", "ε"),
            ("\\lambda", "λ"),
            ("\\Sigma", "Σ"),
            // Arrows and logic.
            ("\\to ", "→ "),
            ("\\r ", "→ "),
            ("\\l ", "← "),
            ("\\iff", "↔"),
            ("\\mapsto", "↦"),
            ("\\forall", "∀"),
            ("\\exists", "∃"),
            ("\\and ", "∧ "),
            ("\\or ", "∨ "),
            ("\\neg", "¬"),
            ("\\ne ", "≠ "),
            ("\\le ", "≤ "),
            ("\\ge ", "≥ "),
            ("\\in ", "∈ "),
            ("\\sub ", "⊆ "),
            ("\\comp ", "∘ "),
            ("\\x ", "× "),
            ("\\\\", "\\"),
        ] {
            assert_eq!(typed(input), want, "{input}");
        }
        // Brackets leave the cursor between them, so typing goes inside.
        for (input, want) in [
            ("\\<>x", "⟨x⟩"),
            ("\\[[]]x", "⟦x⟧"),
            ("\\f<<>>x", "«x»"),
            ("\\norm x", "‖ x‖"),
            ("\\{{}}x", "⦃x⦄"),
            ("\\floor x", "⌊ x⌋"),
        ] {
            assert_eq!(typed(input), want, "{input}");
        }
    }

    #[test]
    fn render_and_input_share_scripts_but_distinguish_commands() {
        assert_eq!(MATH.sup.len(), 242);
        assert_eq!(MATH.sub.len(), 64);
        assert_eq!(sym("int"), "ℤ");
        assert_eq!(MATH.symbols["int"], "∫");
        assert_eq!(sym("^ɜ"), "ᵌ");
        assert_eq!(sym("_д"), "𞁕");
        assert!(!MATH.sub.contains_key(&'w'));
    }
}
