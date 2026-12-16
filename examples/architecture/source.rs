//! A small lexical view of Endo's Rust: items, call edges and `// @arch` comments.
//! It knows enough about types to follow `self.gateway.post(..)`. It is not a compiler. A call it
//! cannot resolve is left out, and `// @arch calls:` adds the ones worth showing.
use anyhow::{ensure, Context, Result};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Ident,
    Punct,
    Str,
    Other,
}

#[derive(Clone, Debug)]
pub struct Tok {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
}

/// One `// @arch` comment, with the token that follows it.
pub struct Comment {
    pub line: usize,
    pub next: usize,
    pub text: String,
}

pub struct File {
    pub path: String,
    pub module: String,
    pub toks: Vec<Tok>,
    pub comments: Vec<Comment>,
    lines: Vec<String>,
    /// `use` names in this file. `None` is a name from another crate.
    aliases: HashMap<String, Option<String>>,
    globs: Vec<String>,
}

#[derive(Debug)]
pub struct Symbol {
    pub path: String,
    pub module: String,
    pub name: String,
    pub kind: &'static str,
    pub file: usize,
    pub line: usize,
    pub sig: String,
    pub doc: String,
    /// Tokens of the whole item, then of a function's body.
    pub item: std::ops::Range<usize>,
    pub body: Option<std::ops::Range<usize>>,
    /// The type an `impl` function belongs to, as a symbol path once resolved.
    owner: Option<String>,
    params: Vec<(String, Vec<String>)>,
    ret: Vec<String>,
    fields: Vec<(String, Vec<String>)>,
}

#[derive(Default)]
pub struct Source {
    pub files: Vec<File>,
    pub symbols: Vec<Symbol>,
    pub calls: BTreeSet<(usize, usize)>,
    by_path: HashMap<String, usize>,
    methods: HashMap<(String, String), usize>,
}

const COMMENT: &str = "// @arch";

fn lex(text: &str) -> (Vec<Tok>, Vec<Comment>) {
    let c: Vec<char> = text.chars().collect();
    let (mut toks, mut comments) = (Vec::new(), Vec::new());
    let (mut i, mut line) = (0, 1);
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    let ident = |ch: char| ch.is_alphanumeric() || ch == '_';
    while i < c.len() {
        let start = i;
        let first = line;
        let kind = if c[i].is_whitespace() {
            line += usize::from(c[i] == '\n');
            i += 1;
            continue;
        } else if at(i) == '/' && at(i + 1) == '/' {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            let text: String = c[start..i].iter().collect();
            if let Some(note) = text.strip_prefix(COMMENT) {
                comments.push(Comment {
                    line,
                    next: toks.len(),
                    text: note.trim().to_owned(),
                });
            }
            continue;
        } else if at(i) == '/' && at(i + 1) == '*' {
            let mut depth = 0;
            loop {
                if at(i) == '/' && at(i + 1) == '*' {
                    depth += 1;
                    i += 2;
                } else if at(i) == '*' && at(i + 1) == '/' {
                    depth -= 1;
                    i += 2;
                } else {
                    line += usize::from(at(i) == '\n');
                    i += 1;
                }
                if depth == 0 || i >= c.len() {
                    break;
                }
            }
            continue;
        } else if let Some((skip, hashes)) = raw_string(&c, i) {
            i += skip;
            while i < c.len() && !(c[i] == '"' && (1..=hashes).all(|n| at(i + n) == '#')) {
                line += usize::from(c[i] == '\n');
                i += 1;
            }
            i += 1 + hashes;
            Kind::Str
        } else if at(i) == '"' || (matches!(at(i), 'b' | 'c') && at(i + 1) == '"') {
            i += if at(i) == '"' { 1 } else { 2 };
            while i < c.len() && c[i] != '"' {
                if c[i] == '\\' {
                    i += 1;
                }
                line += usize::from(at(i) == '\n');
                i += 1;
            }
            i += 1;
            Kind::Str
        } else if at(i) == '\'' || (at(i) == 'b' && at(i + 1) == '\'') {
            i += if at(i) == '\'' { 1 } else { 2 };
            if at(i) == '\\' {
                i += 2;
                while i < c.len() && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if at(i + 1) == '\'' {
                i += 2;
            } else {
                while ident(at(i)) {
                    i += 1;
                }
            }
            Kind::Other
        } else if c[i].is_ascii_digit() {
            while ident(at(i)) || (at(i) == '.' && at(i + 1).is_ascii_digit()) {
                i += 1;
            }
            Kind::Other
        } else if ident(c[i]) {
            while ident(at(i)) {
                i += 1;
            }
            Kind::Ident
        } else {
            let pair: String = [at(i), at(i + 1)].iter().collect();
            i += if matches!(pair.as_str(), "::" | "->" | "=>") {
                2
            } else {
                1
            };
            Kind::Punct
        };
        toks.push(Tok {
            kind,
            text: c[start..i.min(c.len())].iter().collect(),
            line: first,
        });
    }
    (toks, comments)
}

/// The length of a raw string's opening and its number of hashes.
fn raw_string(c: &[char], i: usize) -> Option<(usize, usize)> {
    let r = i + usize::from(matches!(c[i], 'b' | 'c'));
    if c.get(r) != Some(&'r') {
        return None;
    }
    let hashes = c[r + 1..].iter().take_while(|&&h| h == '#').count();
    (c.get(r + 1 + hashes) == Some(&'"')).then_some((r + 2 + hashes - i, hashes))
}

/// `src/auth/creds.rs` is `auth::creds`. The gateway's Nix worker is a program of its own.
pub fn module(path: &str) -> String {
    if path == "services/nix/main.rs" {
        return "nix_service".into();
    }
    path.trim_start_matches("src/")
        .trim_end_matches(".rs")
        .trim_end_matches("/mod")
        .replace('/', "::")
}

impl File {
    fn is(&self, i: usize, s: &str) -> bool {
        self.toks
            .get(i)
            .is_some_and(|t| t.kind != Kind::Str && t.text == s)
    }
    fn ident(&self, i: usize) -> Option<&str> {
        self.toks
            .get(i)
            .filter(|t| t.kind == Kind::Ident)
            .map(|t| t.text.as_str())
    }
    /// The index after the bracket that closes the one at `i`.
    fn close(&self, i: usize) -> usize {
        let mut depth = 0;
        for (j, t) in self.toks.iter().enumerate().skip(i) {
            if t.kind != Kind::Punct {
                continue;
            }
            match t.text.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return j + 1;
            }
        }
        self.toks.len()
    }
    /// The bracket that opens the one closed at `i`.
    fn open(&self, i: usize) -> usize {
        let mut depth = 0;
        for j in (0..=i).rev() {
            if self.toks[j].kind != Kind::Punct {
                continue;
            }
            match self.toks[j].text.as_str() {
                ")" | "]" | "}" => depth += 1,
                "(" | "[" | "{" => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return j;
            }
        }
        0
    }
    /// Skip `<..>` at `i`, if any.
    fn generics(&self, i: usize) -> usize {
        if !self.is(i, "<") {
            return i;
        }
        let mut depth = 0;
        for j in i..self.toks.len() {
            if self.is(j, "<") {
                depth += 1;
            } else if self.is(j, ">") {
                depth -= 1;
                if depth == 0 {
                    return j + 1;
                }
            }
        }
        i
    }
    /// The first of `stop` at bracket depth zero.
    fn find(&self, mut i: usize, end: usize, stop: &[&str]) -> usize {
        while i < end {
            if stop.iter().any(|s| self.is(i, s)) {
                return i;
            }
            i = if ["(", "[", "{"].iter().any(|s| self.is(i, s)) {
                self.close(i)
            } else {
                i + 1
            };
        }
        end
    }
    fn idents(&self, r: std::ops::Range<usize>) -> Vec<String> {
        r.filter_map(|i| self.ident(i).map(str::to_owned)).collect()
    }
    fn doc(&self, line: usize) -> String {
        let mut text = Vec::new();
        for l in self.lines[..line - 1].iter().rev() {
            let l = l.trim();
            if let Some(s) = l.strip_prefix("///") {
                text.push(s.trim());
            } else if !l.starts_with("#[") && !l.starts_with("//") {
                break;
            }
        }
        text.reverse();
        text.join(" ")
    }
    /// `name: Type` pairs between two brackets.
    fn pairs(&self, from: usize, to: usize) -> Vec<(String, Vec<String>)> {
        let mut out = Vec::new();
        let mut i = from;
        while i < to {
            let mut end = i;
            let mut angle = 0;
            while end < to && !(angle == 0 && self.is(end, ",")) {
                if self.is(end, "<") {
                    angle += 1;
                } else if self.is(end, ">") {
                    angle -= 1;
                }
                end = if ["(", "[", "{"].iter().any(|s| self.is(end, s)) {
                    self.close(end)
                } else {
                    end + 1
                };
            }
            let colon = (i..end).find(|&j| self.is(j, ":"));
            if let Some(colon) = colon {
                if let Some(name) = self.ident(colon - 1) {
                    out.push((name.to_owned(), self.idents(colon + 1..end)));
                }
            }
            i = end + 1;
        }
        out
    }
}

impl Source {
    pub fn load(root: &Path, paths: &[String]) -> Result<Self> {
        let mut src = Self::default();
        for path in paths {
            let text = std::fs::read_to_string(root.join(path)).with_context(|| path.clone())?;
            let (toks, comments) = lex(&text);
            src.files.push(File {
                path: path.clone(),
                module: module(path),
                toks,
                comments,
                lines: text.lines().map(str::to_owned).collect(),
                aliases: HashMap::new(),
                globs: Vec::new(),
            });
        }
        for i in 0..src.files.len() {
            let end = src.files[i].toks.len();
            src.items(i, 0, end, None);
        }
        for (i, s) in src.symbols.iter().enumerate() {
            // A type and a function can share a name. Keep the first of each path.
            src.by_path.entry(s.path.clone()).or_insert(i);
        }
        for i in 0..src.symbols.len() {
            let s = &src.symbols[i];
            if let Some(owner) = s.owner.clone() {
                let ty = src.resolve(&s.module, &[owner]);
                if let Some(ty) = ty {
                    let ty = src.symbols[ty].path.clone();
                    src.methods.insert((ty.clone(), s.name.clone()), i);
                    src.symbols[i].owner = Some(ty);
                }
            }
        }
        for i in 0..src.symbols.len() {
            if src.symbols[i].body.is_some() {
                for j in src.body_calls(i) {
                    if i != j {
                        src.calls.insert((i, j));
                    }
                }
            }
        }
        ensure!(!src.symbols.is_empty(), "no Rust items found");
        Ok(src)
    }

    pub fn get(&self, path: &str) -> Option<usize> {
        self.by_path.get(path).copied()
    }

    /// A full path, or a unique tail of one such as `Agent::turn`.
    pub fn lookup(&self, name: &str) -> Option<usize> {
        if let Some(i) = self.get(name) {
            return Some(i);
        }
        let tail = format!("::{name}");
        let mut hits = (0..self.symbols.len()).filter(|&i| self.symbols[i].path.ends_with(&tail));
        let hit = hits.next()?;
        hits.next().is_none().then_some(hit)
    }

    pub fn file_of(&self, module: &str) -> Option<&File> {
        self.files.iter().find(|f| f.module == module)
    }

    fn items(&mut self, file: usize, mut i: usize, end: usize, ty: Option<&str>) {
        let mut test = false;
        while i < end {
            let f = &self.files[file];
            if f.is(i, "#") {
                let open = if f.is(i + 1, "!") { i + 2 } else { i + 1 };
                let close = f.close(open);
                let words = f.idents(open..close);
                test |= words.last().is_some_and(|w| w == "test")
                    && (words.len() == 1
                        || words[0] == "tokio"
                        || (words[0] == "cfg" && words.len() == 2));
                i = close;
                continue;
            }
            let Some(word) = f.ident(i).map(str::to_owned) else {
                i += 1;
                continue;
            };
            let next = match word.as_str() {
                "use" => {
                    let stop = f.find(i, end, &[";"]);
                    if !test {
                        self.import(file, i + 1, stop);
                    }
                    stop + 1
                }
                "mod" => {
                    let stop = f.find(i, end, &["{", ";"]);
                    f.close(stop).max(stop + 1)
                }
                "impl" | "trait" => {
                    let open = f.find(i, end, &["{"]);
                    let mut at = f.generics(i + 1);
                    if let Some(j) = (at..open).find(|&j| f.is(j, "for")) {
                        at = j + 1;
                    }
                    // The type is the last segment before any generics.
                    let stop = (at..open)
                        .find(|&j| f.is(j, "<") || f.is(j, "where"))
                        .unwrap_or(open);
                    let name = f.idents(at..stop).pop().unwrap_or_default();
                    let close = f.close(open);
                    if !test {
                        self.items(file, open + 1, close - 1, Some(&name));
                    }
                    close
                }
                "fn" => self.function(file, i, end, ty, test),
                "struct" | "enum" | "union" => {
                    let stop = f.find(i + 2, end, &["{", ";"]);
                    let stop = if f.is(stop, "{") {
                        f.close(stop)
                    } else {
                        stop + 1
                    };
                    if !test {
                        self.plain(
                            file,
                            i,
                            stop,
                            if word == "enum" { "enum" } else { "struct" },
                        );
                    }
                    stop
                }
                "const" | "static" | "type" if !f.is(i + 1, "fn") => {
                    let stop = f.find(i, end, &[";"]) + 1;
                    if !test && ty.is_none() && f.ident(i + 1).is_some() {
                        let kind = match word.as_str() {
                            "const" => "const",
                            "static" => "static",
                            _ => "type",
                        };
                        self.plain(file, i, stop, kind);
                    }
                    stop
                }
                _ => {
                    i += 1;
                    continue;
                }
            };
            test = false;
            i = next;
        }
    }

    fn plain(&mut self, file: usize, i: usize, end: usize, kind: &'static str) {
        let f = &self.files[file];
        let Some(name) = f.ident(i + 1).map(str::to_owned) else {
            return;
        };
        let body = (i..end).find(|&j| f.is(j, "{"));
        let fields = match body {
            Some(open) if kind == "struct" => f.pairs(open + 1, end - 1),
            _ => Vec::new(),
        };
        let line = f.toks[i].line;
        self.symbols.push(Symbol {
            path: format!("{}::{name}", f.module),
            module: f.module.clone(),
            sig: f.lines[line - 1].trim().trim_end_matches('{').trim().into(),
            doc: f.doc(line),
            name,
            kind,
            file,
            line,
            item: i..end,
            body: None,
            owner: None,
            params: Vec::new(),
            ret: Vec::new(),
            fields,
        });
    }

    fn function(
        &mut self,
        file: usize,
        i: usize,
        end: usize,
        ty: Option<&str>,
        test: bool,
    ) -> usize {
        let f = &self.files[file];
        let stop = f.find(i, end, &["{", ";"]);
        let close = if f.is(stop, "{") {
            f.close(stop)
        } else {
            stop + 1
        };
        let Some(name) = f.ident(i + 1).map(str::to_owned).filter(|_| !test) else {
            return close;
        };
        let open = f.generics(i + 2);
        let params_end = f.close(open);
        let line = f.toks[i].line;
        let last = f.toks[stop.min(f.toks.len() - 1)].line;
        let sig = f.lines[line - 1..last]
            .iter()
            .map(|l| l.trim())
            .collect::<Vec<_>>()
            .join(" ")
            .trim_end_matches('{')
            .replace("( ", "(")
            .replace(", )", ")");
        let mut path = f.module.clone();
        if let Some(t) = ty {
            path.push_str("::");
            path.push_str(t);
        }
        self.symbols.push(Symbol {
            path: format!("{path}::{name}"),
            module: f.module.clone(),
            name,
            kind: if ty.is_some() { "method" } else { "fn" },
            file,
            line,
            sig: sig.trim().into(),
            doc: f.doc(line),
            item: i..close,
            body: f.is(stop, "{").then_some(stop..close),
            owner: ty.map(str::to_owned),
            params: f.pairs(open + 1, params_end - 1),
            ret: f.idents(params_end..stop),
            fields: Vec::new(),
        });
        close
    }

    fn import(&mut self, file: usize, from: usize, to: usize) {
        let mut found = Vec::new();
        tree(&self.files[file], from, to, &mut Vec::new(), &mut found);
        for (path, name) in found {
            let module = self.files[file].module.clone();
            let full = self.absolute(&module, &path);
            let f = &mut self.files[file];
            if name == "*" {
                f.globs.extend(full);
            } else {
                f.aliases.entry(name).or_insert(full);
            }
        }
    }

    fn is_module(&self, m: &str) -> bool {
        self.files.iter().any(|f| f.module == m)
    }

    /// A `use` path from the crate root, or None for another crate.
    fn absolute(&self, module: &str, path: &[String]) -> Option<String> {
        let mut at: Vec<&str> = match path.first()?.as_str() {
            "crate" => vec![],
            "self" => module.split("::").collect(),
            "super" => module.split("::").collect(),
            first => {
                let child = format!("{module}::{first}");
                if self.is_module(&child) {
                    module.split("::").collect()
                } else if module == "main" && self.is_module(first) {
                    vec![]
                } else {
                    return None;
                }
            }
        };
        for p in path {
            match p.as_str() {
                "crate" | "self" => {}
                "super" => {
                    at.pop();
                }
                p => at.push(p),
            }
        }
        Some(at.join("::"))
    }

    /// The item `segs` names when written in `module`.
    fn resolve(&self, module: &str, segs: &[String]) -> Option<usize> {
        self.resolve_from(module, segs, 0)
    }

    fn resolve_from(&self, module: &str, segs: &[String], depth: usize) -> Option<usize> {
        let local = format!("{module}::{}", segs.join("::"));
        if let Some(i) = self.get(&local) {
            return Some(i);
        }
        if let Some(i) = self.absolute(module, segs).and_then(|p| self.get(&p)) {
            return Some(i);
        }
        let f = self.file_of(module)?;
        if let Some(alias) = f.aliases.get(&segs[0]) {
            let mut path = alias.clone()?;
            for s in &segs[1..] {
                path.push_str("::");
                path.push_str(s);
            }
            return self.get(&path);
        }
        if depth > 4 {
            return None;
        }
        f.globs
            .iter()
            .find_map(|g| self.resolve_from(g, segs, depth + 1))
    }

    /// The first of Endo's own types in a written type. `Option<Vec<Work>>` is `Work`.
    fn type_in(&self, module: &str, owner: Option<&str>, words: &[String]) -> Option<String> {
        words.iter().enumerate().find_map(|(n, w)| {
            if w == "Self" {
                return owner.map(str::to_owned);
            }
            if !w.starts_with(char::is_uppercase) {
                return None;
            }
            // The type may carry its module, as in `feedback::Feedback`.
            let i = self
                .resolve(module, std::slice::from_ref(w))
                .or_else(|| self.resolve(module, &words[n.checked_sub(1)?..=n]))?;
            matches!(self.symbols[i].kind, "struct" | "enum").then(|| self.symbols[i].path.clone())
        })
    }

    /// The function a path such as `auth::clean` or `Self::init` calls.
    fn callee(&self, caller: &Symbol, segs: &[String]) -> Option<usize> {
        let n = segs.len();
        if n > 1 && segs[n - 2].starts_with(char::is_uppercase) {
            let ty = if segs[n - 2] == "Self" {
                caller.owner.clone()?
            } else {
                let i = self.resolve(&caller.module, &segs[..n - 1])?;
                self.symbols[i].path.clone()
            };
            return self.methods.get(&(ty, segs[n - 1].clone())).copied();
        }
        let i = self.resolve(&caller.module, segs)?;
        self.symbols[i].body.is_some().then_some(i)
    }

    /// The path that ends at token `i`, oldest segment first.
    fn path_at(&self, f: &File, i: usize) -> Vec<String> {
        let mut segs = vec![f.toks[i].text.clone()];
        let mut i = i;
        while i >= 2 && f.is(i - 1, "::") && f.ident(i - 2).is_some() {
            i -= 2;
            segs.insert(0, f.toks[i].text.clone());
        }
        segs
    }

    /// The type of the expression that ends at token `i`.
    fn type_at(
        &self,
        s: &Symbol,
        vars: &HashMap<String, Option<String>>,
        i: usize,
    ) -> Option<String> {
        let f = &self.files[s.file];
        if i == 0 || i <= s.item.start {
            return None;
        }
        if f.is(i, "?") {
            return self.type_at(s, vars, i - 1);
        }
        if f.is(i, "await") {
            return self.type_at(s, vars, i.checked_sub(2)?);
        }
        if f.is(i, "]") {
            return self.type_at(s, vars, f.open(i).checked_sub(1)?);
        }
        if f.is(i, "}") {
            let name = f.open(i).checked_sub(1)?;
            f.ident(name)
                .filter(|n| n.starts_with(char::is_uppercase))?;
            return self.type_in(&s.module, s.owner.as_deref(), &self.path_at(f, name));
        }
        if f.is(i, ")") {
            let name = f.open(i).checked_sub(1)?;
            let word = f.ident(name)?;
            let hit = if f.is(name - 1, ".") {
                let on = self.type_at(s, vars, name.checked_sub(2)?)?;
                match self.methods.get(&(on.clone(), word.to_owned())) {
                    Some(&m) => m,
                    // Wrappers such as Option keep the type inside them.
                    None => {
                        return matches!(
                            word,
                            "as_ref"
                                | "as_mut"
                                | "clone"
                                | "unwrap"
                                | "expect"
                                | "context"
                                | "iter"
                                | "iter_mut"
                                | "get"
                                | "get_mut"
                                | "pop"
                                | "last"
                                | "first"
                                | "remove"
                                | "take"
                                | "into_iter"
                                | "ok_or_else"
                                | "find"
                                | "enumerate"
                                | "filter"
                        )
                        .then_some(on)
                    }
                }
            } else {
                self.callee(s, &self.path_at(f, name))?
            };
            let m = &self.symbols[hit];
            return self.type_in(&m.module, m.owner.as_deref(), &m.ret);
        }
        let word = f.ident(i)?;
        if f.is(i - 1, ".") {
            let on = self.type_at(s, vars, i.checked_sub(2)?)?;
            let on = &self.symbols[self.get(&on)?];
            let (_, ty) = on.fields.iter().find(|(n, _)| n == word)?;
            return self.type_in(&on.module, None, ty);
        }
        if word == "self" {
            return s.owner.clone();
        }
        vars.get(word).cloned().flatten()
    }

    fn body_calls(&self, at: usize) -> BTreeSet<usize> {
        let s = &self.symbols[at];
        let f = &self.files[s.file];
        let body = s.body.clone().unwrap();
        let mut vars: HashMap<String, Option<String>> = s
            .params
            .iter()
            .map(|(n, t)| (n.clone(), self.type_in(&s.module, s.owner.as_deref(), t)))
            .collect();
        let mut out = BTreeSet::new();
        for i in body.clone() {
            // Learn a binding before the calls that use it.
            if f.is(i, "let") || f.is(i, "for") {
                let sep = if f.is(i, "let") { "=" } else { "in" };
                let eq = f.find(i + 1, body.end, &[sep, ";"]);
                if f.is(eq, sep) {
                    let stop = f.find(eq + 1, body.end, &[";", "else"]);
                    let brace = f.find(eq + 1, body.end, &["{"]);
                    let literal = f
                        .ident(brace - 1)
                        .is_some_and(|w| w.starts_with(char::is_uppercase));
                    let stop = if brace < stop && !literal {
                        brace
                    } else {
                        stop
                    };
                    let colon = (i + 1..eq).find(|&j| f.is(j, ":"));
                    let names: Vec<_> = f
                        .idents(i + 1..colon.unwrap_or(eq))
                        .into_iter()
                        .filter(|w| !matches!(w.as_str(), "mut" | "ref"))
                        .filter(|w| !w.starts_with(char::is_uppercase))
                        .collect();
                    let ty = match colon {
                        Some(c) => self.type_in(&s.module, s.owner.as_deref(), &f.idents(c..eq)),
                        None => self.type_at(s, &vars, stop - 1),
                    };
                    let one = names.len() == 1;
                    for n in names {
                        vars.insert(n, ty.clone().filter(|_| one));
                    }
                }
            }
            let Some(word) = f.ident(i) else { continue };
            // Skip a turbofish between the name and its arguments.
            let mut open = i + 1;
            if f.is(open, "::") && f.is(open + 1, "<") {
                open = f.generics(open + 1);
            }
            let called = f.is(open, "(");
            let hit = if f.is(i - 1, ".") {
                if !called {
                    continue;
                }
                match self.type_at(s, &vars, i - 2) {
                    Some(ty) => self.methods.get(&(ty, word.to_owned())).copied(),
                    // An unusual name defined once is safe without the type.
                    None if word.contains('_') && !matches!(word, "is_empty" | "insert_str") => {
                        let mut all = self.methods.iter().filter(|((_, n), _)| n == word);
                        let first = all.next().map(|(_, &m)| m);
                        first.filter(|_| all.next().is_none())
                    }
                    None => None,
                }
            } else if f.is(i + 1, "::") || f.is(i - 1, "fn") || f.is(i + 1, "!") {
                None
            } else {
                let segs = self.path_at(f, i);
                // A function can also be passed by name, as in `.filter(Answer::ok)`.
                let value = (f.is(i + 1, ")") || f.is(i + 1, ","))
                    && (segs.len() > 1 || (f.is(i - 1, "(") && !vars.contains_key(word)));
                (called || value).then(|| self.callee(s, &segs)).flatten()
            };
            out.extend(hit);
        }
        out
    }

    /// The function an annotation is in, else the item right after it.
    pub fn owner(&self, file: usize, next: usize) -> Option<usize> {
        let mine = || (0..self.symbols.len()).filter(move |&i| self.symbols[i].file == file);
        mine()
            .find(|&i| {
                let s = &self.symbols[i];
                s.body
                    .as_ref()
                    .is_some_and(|b| b.contains(&next) && next > b.start)
            })
            .or_else(|| {
                // Visibility and attributes sit between the comment and the item's keyword.
                mine()
                    .filter(|&i| self.symbols[i].item.start >= next)
                    .min_by_key(|&i| self.symbols[i].item.start)
            })
    }

    pub fn mentions(&self, symbol: usize, word: &str) -> bool {
        let s = &self.symbols[symbol];
        let f = &self.files[s.file];
        s.item.clone().any(|i| f.ident(i) == Some(word))
    }

    /// Top-level modules that name each other, through `use`, a full path or a call.
    pub fn uses(&self) -> BTreeSet<(String, String)> {
        let top = |m: &str| m.split("::").next().unwrap().to_owned();
        let mut out = BTreeSet::new();
        for f in &self.files {
            let targets = f.aliases.values().flatten().chain(&f.globs);
            for t in targets {
                out.insert((top(&f.module), top(t)));
            }
        }
        for s in &self.symbols {
            let f = &self.files[s.file];
            for i in s.item.clone() {
                if f.is(i, "crate") && f.is(i + 1, "::") {
                    if let Some(m) = f.ident(i + 2) {
                        out.insert((top(&s.module), m.to_owned()));
                    }
                }
            }
        }
        for &(a, b) in &self.calls {
            out.insert((top(&self.symbols[a].module), top(&self.symbols[b].module)));
        }
        out.retain(|(a, b)| a != b && self.is_module(b));
        out
    }

    /// Environment variables a function reads, from the literals next to `env::var`.
    pub fn environment(&self) -> BTreeMap<String, BTreeSet<usize>> {
        let mut out: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for (i, s) in self.symbols.iter().enumerate() {
            let Some(body) = &s.body else { continue };
            let f = &self.files[s.file];
            if !body.clone().any(|t| f.is(t, "var") || f.is(t, "var_os")) {
                continue;
            }
            for t in body.clone().filter(|&t| f.toks[t].kind == Kind::Str) {
                let name = f.toks[t].text.trim_matches('"');
                if name.len() > 3
                    && !name.starts_with("CARGO_")
                    && name.bytes().all(|b| b.is_ascii_uppercase() || b == b'_')
                {
                    out.entry(name.into()).or_default().insert(i);
                }
            }
        }
        out
    }

    /// What a function does that leaves the process, as a token to show in an error.
    pub fn boundary(&self, symbol: usize) -> Option<String> {
        let s = &self.symbols[symbol];
        let f = &self.files[s.file];
        s.body.clone()?.find_map(|i| {
            let t = &f.toks[i];
            if t.kind == Kind::Str {
                return ["/v1/", "/oauth/", "/releases/"]
                    .iter()
                    .any(|p| t.text.contains(p))
                    .then(|| t.text.chars().take(60).collect());
            }
            let call = |j: usize| f.is(j + 1, "::").then(|| f.ident(j + 2)).flatten();
            let name = call(i)?;
            let hit = match t.text.as_str() {
                "Command" | "OpenOptions" | "DirBuilder" => name == "new",
                "TcpListener" => name == "bind",
                "Connection" => name == "open",
                "File" => matches!(name, "open" | "create" | "create_new"),
                "fs" => matches!(
                    name,
                    "read"
                        | "write"
                        | "rename"
                        | "read_to_string"
                        | "read_dir"
                        | "remove_file"
                        | "create_dir_all"
                        | "set_permissions"
                ),
                _ => false,
            };
            hit.then(|| format!("{}::{name}", t.text))
        })
    }
}

fn tree(
    f: &File,
    from: usize,
    to: usize,
    prefix: &mut Vec<String>,
    out: &mut Vec<(Vec<String>, String)>,
) {
    let depth = prefix.len();
    let mut i = from;
    while i < to {
        if f.is(i, "{") {
            let close = f.close(i);
            let mut at = i + 1;
            while at < close - 1 {
                let end = f.find(at, close - 1, &[","]);
                tree(f, at, end, prefix, out);
                at = end + 1;
            }
            prefix.truncate(depth);
            return;
        }
        if f.is(i, "as") {
            out.push((prefix.clone(), f.ident(i + 1).unwrap_or("_").to_owned()));
            prefix.truncate(depth);
            return;
        }
        if f.is(i, "*") {
            out.push((prefix.clone(), "*".into()));
            prefix.truncate(depth);
            return;
        }
        if let Some(w) = f.ident(i) {
            prefix.push(w.to_owned());
        }
        i += 1;
    }
    if prefix.len() > depth {
        if prefix.last().is_some_and(|p| p == "self") {
            prefix.pop();
        }
        if let Some(name) = prefix.last().cloned() {
            out.push((prefix.clone(), name));
        }
    }
    prefix.truncate(depth);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(files: &[(&str, &str)]) -> Source {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let paths: Vec<_> = files.iter().map(|(p, _)| p.to_string()).collect();
        Source::load(dir.path(), &paths).unwrap()
    }

    fn edges(s: &Source) -> Vec<String> {
        let name = |i: usize| s.symbols[i].path.clone();
        s.calls
            .iter()
            .map(|&(a, b)| format!("{} > {}", name(a), name(b)))
            .collect()
    }

    #[test]
    fn follows_types_through_fields_and_imports() {
        let s = load(&[
            (
                "src/auth.rs",
                "pub struct Gateway; impl Gateway { pub fn open() -> Result<Self> { x() } \
                 pub fn send(&self) {} }\n fn x() {}",
            ),
            (
                "src/agent.rs",
                "use crate::auth::{self, Gateway};\nstruct Agent { gateway: Gateway }\n\
                 impl Agent { fn turn(&self) { self.gateway.send(); tx.send(1); } }\n\
                 fn go() { let g = Gateway::open()?; let s = \"g.open()\"; g.send(); }",
            ),
        ]);
        assert_eq!(
            edges(&s),
            [
                "auth::Gateway::open > auth::x",
                "agent::Agent::turn > auth::Gateway::send",
                "agent::go > auth::Gateway::open",
                "agent::go > auth::Gateway::send",
            ]
        );
    }

    #[test]
    fn skips_tests_strings_and_shadowed_names() {
        let s = load(&[(
            "src/a.rs",
            "fn chat() {}\nfn draw() { let (chat, b) = two(); show(chat); /* chat() */ 'x: loop {} }\n\
             #[cfg(test)] mod tests { fn t() { chat() } }\n#[tokio::test] async fn u() { chat() }",
        )]);
        assert!(edges(&s).is_empty());
        assert_eq!(s.symbols.len(), 2);
    }

    #[test]
    fn annotation_owner_is_the_enclosing_or_next_item() {
        let s = load(&[(
            "src/a.rs",
            "// @arch node: one\n#[inline]\npub(super) fn one() {\n  // @arch io disk: w\n  go();\n}\nfn two() {}",
        )]);
        let owners: Vec<_> = s.files[0]
            .comments
            .iter()
            .map(|c| s.symbols[s.owner(0, c.next).unwrap()].name.as_str())
            .collect();
        assert_eq!(owners, ["one", "one"]);
    }
}
