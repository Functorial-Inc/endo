// @arch module ui: TeX math as Unicode
//! TeX math to Unicode, for a terminal that cannot draw TeX.
//! `\sum_{i=1}^{n} i^2` becomes `∑ᵢ₌₁ⁿ i²`, `\mathbb{R}^3` becomes `ℝ³`,
//! `\frac{1}{2}` becomes `½`. What has no Unicode form degrades to something
//! a person can still read, such as `x^(y₁)` for `x^{y_1}`.

use super::symbols::MATH;

fn sup(c: char) -> Option<char> {
    match c {
        // Text-mode aliases with no <super> decomposition, and the space, which is
        // unchanged: `x^2 = x ^ 2` should not lose a blank.
        '*' | '∗' => Some('*'),
        '′' => Some('′'),
        '†' => Some('†'),
        '∘' => Some('°'),
        'ϕ' => MATH.sup.get(&'φ').copied(),
        ' ' => Some(' '),
        _ => MATH.sup.get(&c).copied(),
    }
}

/// The Unicode subscript form of `c`, when there is one.
fn sub(c: char) -> Option<char> {
    match c {
        'ϕ' => MATH.sub.get(&'φ').copied(),
        ' ' => Some(' '),
        _ => MATH.sub.get(&c).copied(),
    }
}

fn blackboard(c: char) -> char {
    match c {
        'C' => 'ℂ',
        'H' => 'ℍ',
        'N' => 'ℕ',
        'P' => 'ℙ',
        'Q' => 'ℚ',
        'R' => 'ℝ',
        'Z' => 'ℤ',
        'A'..='Z' => char::from_u32(0x1D538 + (c as u32 - 'A' as u32)).unwrap_or(c),
        'a'..='z' => char::from_u32(0x1D552 + (c as u32 - 'a' as u32)).unwrap_or(c),
        '0'..='9' => char::from_u32(0x1D7D8 + (c as u32 - '0' as u32)).unwrap_or(c),
        _ => c,
    }
}

fn calligraphic(c: char) -> char {
    match c {
        'B' => 'ℬ',
        'E' => 'ℰ',
        'F' => 'ℱ',
        'H' => 'ℋ',
        'I' => 'ℐ',
        'L' => 'ℒ',
        'M' => 'ℳ',
        'R' => 'ℛ',
        'e' => 'ℯ',
        'g' => 'ℊ',
        'o' => 'ℴ',
        'A'..='Z' => char::from_u32(0x1D49C + (c as u32 - 'A' as u32)).unwrap_or(c),
        'a'..='z' => char::from_u32(0x1D4B6 + (c as u32 - 'a' as u32)).unwrap_or(c),
        _ => c,
    }
}

fn fraktur(c: char) -> char {
    match c {
        'C' => 'ℭ',
        'H' => 'ℌ',
        'I' => 'ℑ',
        'R' => 'ℜ',
        'Z' => 'ℨ',
        'A'..='Z' => char::from_u32(0x1D504 + (c as u32 - 'A' as u32)).unwrap_or(c),
        'a'..='z' => char::from_u32(0x1D51E + (c as u32 - 'a' as u32)).unwrap_or(c),
        _ => c,
    }
}

fn vulgar(n: &str, d: &str) -> Option<&'static str> {
    Some(match (n, d) {
        ("1", "2") => "½",
        ("1", "3") => "⅓",
        ("2", "3") => "⅔",
        ("1", "4") => "¼",
        ("3", "4") => "¾",
        ("1", "5") => "⅕",
        ("2", "5") => "⅖",
        ("3", "5") => "⅗",
        ("4", "5") => "⅘",
        ("1", "6") => "⅙",
        ("5", "6") => "⅚",
        ("1", "7") => "⅐",
        ("1", "8") => "⅛",
        ("3", "8") => "⅜",
        ("5", "8") => "⅝",
        ("7", "8") => "⅞",
        ("1", "9") => "⅑",
        ("1", "10") => "⅒",
        _ => return None,
    })
}

/// A term needs brackets beside `/` or after `√` when an operator sits at its top level:
/// `a+b` does, `ab`, `2x` and `n(n+1)` do not.
fn needs_parens(s: &str) -> bool {
    let mut depth = 0i32;
    for c in s.trim().chars() {
        match c {
            '(' | '[' | '{' | '⟨' => depth += 1,
            ')' | ']' | '}' | '⟩' => depth -= 1,
            c if depth == 0 && "+−-=<>≤≥≠±∓,/·× →↔∈∪∩∧∨".contains(c) => {
                return true
            }
            _ => {}
        }
    }
    false
}

struct P<'a> {
    cs: &'a [char],
    i: usize,
    depth: u8,
}

impl P<'_> {
    fn peek(&self) -> Option<char> {
        self.cs.get(self.i).copied()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }

    /// The name after a backslash: letters, or one other character.
    fn cmd(&mut self) -> String {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        if self.i == start && self.i < self.cs.len() {
            self.i += 1;
        }
        self.cs[start..self.i].iter().collect()
    }

    /// One argument: a `{group}`, a `\command`, or one character. Converted.
    fn arg(&mut self) -> String {
        // A response can be incomplete as it streams. Bound recursion on malformed math.
        if self.depth >= 48 {
            return String::new();
        }
        self.depth += 1;
        self.skip_ws();
        let value = self.argument();
        self.depth -= 1;
        value
    }

    fn argument(&mut self) -> String {
        match self.peek() {
            Some('{') => {
                self.i += 1;
                self.until_close()
            }
            Some('\\') => {
                self.i += 1;
                let name = self.cmd();
                let mut out = String::new();
                self.command(&name, &mut out);
                out
            }
            Some(c) => {
                self.i += 1;
                convert_chars(&[c])
            }
            None => String::new(),
        }
    }

    /// Raw text of a `{group}`, unconverted, for \text and friends.
    fn raw_arg(&mut self) -> String {
        self.skip_ws();
        if self.peek() != Some('{') {
            return self
                .peek()
                .map(|c| {
                    self.i += 1;
                    c.to_string()
                })
                .unwrap_or_default();
        }
        self.i += 1;
        let start = self.i;
        let mut depth = 1;
        while let Some(c) = self.peek() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            self.i += 1;
        }
        let s: String = self.cs[start..self.i].iter().collect();
        self.i = (self.i + 1).min(self.cs.len());
        s
    }

    fn until_close(&mut self) -> String {
        let out = self.run(true);
        if self.peek() == Some('}') {
            self.i += 1;
        }
        out
    }

    fn script(&mut self, out: &mut String, up: bool) {
        let a = self.arg();
        let map = if up { sup } else { sub };
        let mapped: Option<String> = a.chars().map(map).collect();
        match mapped {
            Some(m) if !a.is_empty() => out.push_str(&m),
            _ => {
                out.push(if up { '^' } else { '_' });
                if a.chars().count() > 1 {
                    out.push('(');
                    out.push_str(&a);
                    out.push(')');
                } else {
                    out.push_str(&a);
                }
            }
        }
    }

    fn run(&mut self, in_group: bool) -> String {
        let mut out = String::new();
        while let Some(c) = self.peek() {
            match c {
                '}' if in_group => break,
                '{' => {
                    if self.depth < 48 {
                        out.push_str(&self.arg());
                    } else {
                        self.i += 1;
                    }
                }
                '}' => self.i += 1,
                '^' => {
                    self.i += 1;
                    self.script(&mut out, true);
                }
                '_' => {
                    self.i += 1;
                    self.script(&mut out, false);
                }
                '\'' => {
                    self.i += 1;
                    out.push('′');
                }
                '-' => {
                    self.i += 1;
                    out.push('−');
                }
                '&' => {
                    self.i += 1;
                    out.push_str("  ");
                }
                '~' => {
                    self.i += 1;
                    out.push(' ');
                }
                c if c.is_whitespace() => {
                    self.i += 1;
                    if !out.ends_with(' ') && !out.is_empty() {
                        out.push(' ');
                    }
                }
                '\\' => {
                    self.i += 1;
                    let name = self.cmd();
                    self.command(&name, &mut out);
                }
                c => {
                    self.i += 1;
                    out.push(c);
                }
            }
        }
        out
    }

    fn command(&mut self, name: &str, out: &mut String) {
        let pad = |out: &mut String, s: &str| {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            out.push_str(s);
            out.push(' ');
        };
        if let Some(s) = MATH.relations.get(name) {
            pad(out, s);
            self.skip_ws();
            return;
        }
        if let Some(s) = MATH.symbols.get(name) {
            out.push_str(s);
            // Quantifiers and negation hug what follows: `\forall x` reads ∀x. Everything else keeps the space it was written with.
            if matches!(name, "forall" | "exists" | "nexists" | "neg" | "lnot") {
                self.skip_ws();
            }
            return;
        }
        if MATH.operators.contains(name) {
            out.push_str(name);
            return;
        }
        match name {
            "frac" | "dfrac" | "tfrac" => {
                let n = self.arg();
                let d = self.arg();
                if let Some(v) = vulgar(n.trim(), d.trim()) {
                    out.push_str(v);
                } else {
                    let wrap = |s: &str| {
                        if needs_parens(s) {
                            format!("({})", s.trim())
                        } else {
                            s.trim().to_string()
                        }
                    };
                    out.push_str(&wrap(&n));
                    out.push('/');
                    out.push_str(&wrap(&d));
                }
            }
            "binom" => {
                let n = self.arg();
                let k = self.arg();
                out.push_str(&format!("C({}, {})", n.trim(), k.trim()));
            }
            "sqrt" => {
                self.skip_ws();
                let mut root = "√";
                if self.peek() == Some('[') {
                    let start = self.i + 1;
                    while self.peek().is_some_and(|c| c != ']') {
                        self.i += 1;
                    }
                    let idx: String = self.cs[start..self.i].iter().collect();
                    self.i = (self.i + 1).min(self.cs.len());
                    root = match idx.trim() {
                        "3" => "∛",
                        "4" => "∜",
                        other => {
                            let s: Option<String> = other.chars().map(sup).collect();
                            out.push_str(&s.unwrap_or_else(|| format!("({other})")));
                            "√"
                        }
                    };
                }
                let a = self.arg();
                out.push_str(root);
                if needs_parens(&a) {
                    out.push('(');
                    out.push_str(a.trim());
                    out.push(')');
                } else {
                    out.push_str(a.trim());
                }
            }
            "mathbb" | "Bbb" | "mathbbm" => {
                let a = self.raw_arg();
                out.extend(a.chars().map(blackboard));
            }
            "mathcal" | "mathscr" => {
                let a = self.raw_arg();
                out.extend(a.chars().map(calligraphic));
            }
            "mathfrak" => {
                let a = self.raw_arg();
                out.extend(a.chars().map(fraktur));
            }
            "text" | "textrm" | "textit" | "textbf" | "texttt" | "mbox" | "textsf"
            | "textnormal" => {
                let a = self.raw_arg();
                out.push_str(&a);
            }
            "mathrm" | "mathbf" | "mathit" | "mathsf" | "mathtt" | "boldsymbol" | "bm"
            | "operatorname" | "operatorname*" | "mathnormal" => {
                let a = self.arg();
                out.push_str(&a);
            }
            "bar" | "overline" => self.accent(out, '\u{0305}'),
            "hat" | "widehat" => self.accent(out, '\u{0302}'),
            "tilde" | "widetilde" => self.accent(out, '\u{0303}'),
            "vec" => self.accent(out, '\u{20D7}'),
            "dot" => self.accent(out, '\u{0307}'),
            "ddot" => self.accent(out, '\u{0308}'),
            "underline" => self.accent(out, '\u{0332}'),
            "not" => {
                self.skip_ws();
                let save = self.i;
                if self.peek() == Some('\\') {
                    self.i += 1;
                    let n = self.cmd();
                    let s = match n.as_str() {
                        "in" => Some("∉"),
                        "subset" => Some("⊄"),
                        "subseteq" => Some("⊈"),
                        "equiv" => Some("≢"),
                        "vdash" => Some("⊬"),
                        "models" => Some("⊭"),
                        "exists" => Some("∄"),
                        "mid" => Some("∤"),
                        _ => None,
                    };
                    match s {
                        Some(s) => {
                            pad(out, s);
                            self.skip_ws();
                        }
                        None => {
                            self.i = save;
                            out.push('¬');
                        }
                    }
                } else if self.peek() == Some('=') {
                    self.i += 1;
                    pad(out, "≠");
                } else {
                    out.push('¬');
                }
            }
            "left" | "right" | "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl"
            | "Bigr" | "biggl" | "biggr" | "middle" => {
                // The delimiter that follows prints itself; `\left.` prints nothing.
                self.skip_ws();
                if self.peek() == Some('.') {
                    self.i += 1;
                }
            }
            "begin" | "end" => {
                let _env = self.raw_arg();
                // Matrix column specs like {cc} after \begin{array}.
                if name == "begin" && _env == "array" {
                    self.raw_arg();
                }
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            "\\" | "cr" | "newline" => out.push_str("; "),
            "," | ":" | ";" | ">" | " " | "thinspace" | "medspace" => out.push(' '),
            "!" | "displaystyle" | "textstyle" | "limits" | "nolimits" | "nonumber" | "notag"
            | "label" | "tag" => {
                if matches!(name, "label" | "tag") {
                    self.raw_arg();
                }
            }
            "quad" => out.push_str("  "),
            "qquad" => out.push_str("    "),
            "{" => out.push('{'),
            "}" => out.push('}'),
            "|" => out.push('‖'),
            "%" | "$" | "#" | "&" | "_" => out.push_str(name),
            "pmod" => {
                let a = self.arg();
                out.push_str(&format!(" (mod {})", a.trim()));
            }
            "bmod" => out.push_str(" mod "),
            _ => {
                out.push('\\');
                out.push_str(name);
            }
        }
    }

    fn accent(&mut self, out: &mut String, mark: char) {
        let a = self.arg();
        for c in a.chars() {
            out.push(c);
            if !c.is_whitespace() {
                out.push(mark);
            }
        }
    }
}

fn convert_chars(cs: &[char]) -> String {
    let mut p = P { cs, i: 0, depth: 0 };
    p.run(false)
}

/// Convert one TeX math expression, without its `$` delimiters.
fn to_unicode(src: &str) -> String {
    let cs: Vec<char> = src.chars().collect();
    let s = convert_chars(&cs);
    let mut out = String::with_capacity(s.len());
    for c in s.trim().chars() {
        if c == ' ' && out.ends_with(' ') {
            continue;
        }
        out.push(c);
    }
    out
}

/// Only transform delimited math in prose. Keep Lean code and unfinished expressions literal.
pub fn segments(src: &str) -> Vec<(String, bool)> {
    scan(src).0
}

/// Whether more text could still close a delimiter, and so change how `src` reads.
pub fn unfinished(src: &str) -> bool {
    scan(src).1
}

fn scan(mut src: &str) -> (Vec<(String, bool)>, bool) {
    let mut open_end = false;
    let mut pieces = Vec::new();
    let mut out = String::new();
    while !src.is_empty() {
        if let Some(rest) = src.strip_prefix(r"\$") {
            out.push('$');
            src = rest;
            continue;
        }
        let delim = [
            ("```", "```"),
            ("`", "`"),
            ("$$", "$$"),
            ("$", "$"),
            (r"\(", r"\)"),
            (r"\[", r"\]"),
        ]
        .into_iter()
        .find(|(start, _)| src.starts_with(start));
        if let Some((open, close)) = delim {
            let rest = &src[open.len()..];
            let Some((body, after)) = rest.split_once(close) else {
                out.push_str(src);
                open_end = true;
                break;
            };
            if open.starts_with('`') {
                out.push_str(&src[..src.len() - after.len()]);
                src = after;
                continue;
            }
            if open != "$"
                || (!body.is_empty()
                    && !body.starts_with(char::is_whitespace)
                    && !body.ends_with(char::is_whitespace)
                    && !after.starts_with(|c: char| c.is_ascii_digit()))
            {
                if !out.is_empty() {
                    pieces.push((std::mem::take(&mut out), false));
                }
                pieces.push((to_unicode(body), true));
                src = after;
                continue;
            }
        }
        let c = src.chars().next().unwrap();
        out.push(c);
        src = &src[c.len_utf8()..];
    }
    if !out.is_empty() {
        pieces.push((out, false));
    }
    (pieces, open_end)
}

#[cfg(test)]
fn render(src: &str) -> String {
    segments(src).into_iter().map(|(s, _)| s).collect()
}

#[cfg(test)]
mod tests {
    use super::to_unicode as t;

    #[test]
    fn greek_and_sets() {
        assert_eq!(t(r"\alpha + \beta"), "α + β");
        assert_eq!(t(r"\mathbb{R}^3"), "ℝ³");
        assert_eq!(t(r"\mathbb N"), "ℕ");
        assert_eq!(t(r"x \in \mathbb{Z}"), "x ∈ ℤ");
        assert_eq!(t(r"\mathcal{F}"), "ℱ");
    }

    #[test]
    fn scripts() {
        assert_eq!(t("n^2"), "n²");
        assert_eq!(t("x_{i+1}"), "xᵢ₊₁");
        assert_eq!(t(r"\sum_{i=1}^{n} i^2"), "∑ᵢ₌₁ⁿ i²");
        assert_eq!(t("x^{(k)}"), "x⁽ᵏ⁾");
        assert_eq!(t("a_{\\beta}"), "aᵦ");
        assert_eq!(t("x^{y_1}"), "x^(y₁)");
        assert_eq!(t("e^{-x}"), "e⁻ˣ");
    }

    #[test]
    fn scripts_cover_the_unicode_tables() {
        assert_eq!(t("x^{CFQ}"), "xꟲꟳꟴ");
        assert_eq!(t("x^{hklm}"), "xʰᵏˡᵐ");
        assert_eq!(t("x^{βγθ}"), "xᵝᵞᶿ");
        assert_eq!(t("x^{α}"), "x^α", "Greek alpha has no superscript form");
        assert_eq!(t("x^{джы}"), "x𞀴𞀶𞁇");
        assert_eq!(t("x_{джы}"), "x𞁕𞁗𞁦");
        assert_eq!(t("x_{βγρφχ}"), "xᵦᵧᵨᵩᵪ");
        assert_eq!(t("x_{с}"), "x𞁞");
        assert_eq!(t("x^{中}"), "x㆗");
        assert_eq!(t("x^{𝼄}"), "x𐞜");
        assert_eq!(t("x^{ⵡ}"), "xⵯ");
        assert_eq!(t("x^{ɜ}"), "xᵌ", "Lean's choice, not ᶟ");
        assert_eq!(
            t("x_{abc}"),
            "x_(abc)",
            "b has no subscript, so the group stays literal"
        );
        // Existing aliases stay.
        assert_eq!(t("x^{*}"), "x*");
        assert_eq!(t("x^{ϕ}"), "xᵠ");
        assert_eq!(t("x_{ϕ}"), "xᵩ");
        assert_eq!(t("x_{−}"), "x₋");
    }

    #[test]
    fn fractions_and_roots() {
        assert_eq!(t(r"\frac{1}{2}"), "½");
        assert_eq!(t(r"\frac{a+b}{c}"), "(a+b)/c");
        assert_eq!(t(r"\frac{n(n+1)}{2}"), "n(n+1)/2");
        assert_eq!(t(r"\sqrt{2}"), "√2");
        assert_eq!(t(r"\sqrt{x+1}"), "√(x+1)");
        assert_eq!(t(r"\sqrt[3]{x}"), "∛x");
    }

    #[test]
    fn logic() {
        assert_eq!(t(r"\forall x, \exists y, x \le y"), "∀x, ∃y, x ≤ y");
        assert_eq!(t(r"P \to Q"), "P → Q");
        assert_eq!(t(r"\Gamma \vdash \varphi"), "Γ ⊢ φ");
        assert_eq!(t(r"x \not\in S"), "x ∉ S");
        assert_eq!(t(r"\neg P \lor Q"), "¬P ∨ Q");
    }

    #[test]
    fn text_and_operators() {
        assert_eq!(t(r"\sin x + \cos y"), "sin x + cos y");
        assert_eq!(t(r"\text{if } n \ge 0"), "if n ≥ 0");
        assert_eq!(t(r"\left( a \right)"), "( a )");
        assert_eq!(t(r"f'(x)"), "f′(x)");
        assert_eq!(t(r"\lim_{n \to \infty} a_n"), "lim_(n → ∞) aₙ");
    }

    #[test]
    fn unknown_commands_stay_visible() {
        assert_eq!(t(r"\foo{x}"), r"\foox");
    }

    #[test]
    fn streamed_math_respects_code_and_prices() {
        use super::render;
        assert_eq!(
            render(r"Let $x^2$ be \(y_1\) or \[\alpha\]."),
            "Let x² be y₁ or α."
        );
        assert_eq!(render("$$\n\\mathbb{N}^2\n$$"), "ℕ²");
        for literal in [
            "`$x^2$`",
            "```lean\n#eval $x^2$\n```",
            "$1.00 / $3.00",
            "a $x^",
        ] {
            assert_eq!(render(literal), literal);
        }
        // Truncated model output must not bring down the terminal.
        for partial in [r"x^\frac", r"x^\sqrt[", r"x^\mathbb{"] {
            t(partial);
        }
        t(&"{".repeat(10_000));
    }
}
