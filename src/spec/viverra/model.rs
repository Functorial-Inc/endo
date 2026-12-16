// @arch module core: Bind assertion insertions to Clang statements and build whole-program queries
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub(super) struct Site {
    pub id: usize,
    pub line: usize,
    pub offset: usize,
    pub ordinal: usize,
    pub predicate: String,
    pub digest: String,
    pub function: String,
}
#[derive(Serialize, Deserialize, Debug)]
pub(super) struct Program {
    pub source: String,
    pub reduced: String,
    pub sites: Vec<Site>,
    pub order: Vec<usize>,
    pub unreachable: Vec<String>,
}

pub(super) fn allowed(source: &str) -> Result<()> {
    ensure!(
        source.len() <= 65536
            && !source.contains(['\r', '\0'])
            && !source.lines().any(|l| l.trim_end().ends_with('\\'))
            && !source.contains("??")
            && !source.contains("%:")
            && !source.contains("__")
            && !source.contains("endo_")
            && !source.contains("assert")
            && !source.contains("NDEBUG"),
        "unsupported source, instrumentation or preprocessor construct"
    );
    ensure!(
        !source.contains("nondet_int") && !source.contains("_Pragma") && !source.contains("asm("),
        "reserved checker syntax"
    );
    ensure!(
        !source.replace("scanf(\"%d\",", "").contains("scanf")
            && !source.replace("printf(", "").contains("printf"),
        "only exact scanf(\"%d\", &value) and printf(...) calls are modeled"
    );
    for line in source.lines() {
        if line.contains('#') {
            let parts: Vec<_> = line.split_whitespace().collect();
            ensure!(
                matches!(
                    parts.as_slice(),
                    [
                        "#include",
                        "<stdio.h>" | "<limits.h>" | "<stdbool.h>" | "<stddef.h>" | "<stdint.h>"
                    ]
                ) || matches!(parts.as_slice(),["#define",name,value] if name.bytes().all(|b|b.is_ascii_uppercase()||b==b'_') && value.parse::<u32>().is_ok() && !value.starts_with('0')),
                "only standard headers and positive uppercase decimal caps are supported: {line}"
            );
        }
    }
    Ok(())
}
impl Program {
    pub fn new(
        source: String,
        checks: Vec<(usize, String)>,
        limits: BTreeMap<String, u32>,
        k: u32,
    ) -> Result<Self> {
        allowed(&source)?;
        ensure!(
            !checks.is_empty() && checks.len() <= 128,
            "need 1–128 assertions"
        );
        let mut reduced = source.clone();
        for (name, new) in limits {
            let prefix = format!("#define {name} ");
            let old = source
                .lines()
                .find_map(|l| l.strip_prefix(&prefix))
                .context("no such cap")?
                .parse::<u32>()?;
            ensure!(
                new > 0
                    && new <= k
                    && new < old
                    && name.bytes().all(|b| b.is_ascii_uppercase() || b == b'_'),
                "invalid reduction"
            );
            reduced = reduced.replacen(&format!("{prefix}{old}"), &format!("{prefix}{new}"), 1);
        }
        let mut sites = vec![];
        let mut ord = BTreeMap::new();
        for (line, p) in checks {
            let predicate = p.split_whitespace().collect::<Vec<_>>().join(" ");
            ensure!(
                line > 0 && source.lines().nth(line - 1).is_some(),
                "invalid line {line}"
            );
            ensure!(
                predicate.len() <= 512
                    && predicate
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_ []()!<>=&|+-*/".contains(&c))
                    && predicate.contains(['<', '>', '='])
                    && !predicate.contains("++")
                    && !predicate.contains("--")
                    && !predicate.contains("**")
                    && !predicate.contains("/*")
                    && !predicate.contains("//")
                    && !predicate.contains("*/"),
                "unsupported predicate {predicate}"
            );
            for op in ["==", "!=", ">=", "<="] {
                if let Some((a, b)) = predicate.split_once(op) {
                    ensure!(a.trim() != b.trim(), "trivial comparison")
                }
            }
            ensure!(
                predicate.bytes().any(|c| c.is_ascii_alphabetic()),
                "constant predicate"
            );
            let ordinal = ord.entry(line).or_insert(0);
            sites.push(Site {
                id: sites.len() + 1,
                line,
                offset: source
                    .split_inclusive('\n')
                    .take(line - 1)
                    .map(str::len)
                    .sum(),
                ordinal: *ordinal,
                digest: hash(&predicate),
                predicate,
                function: String::new(),
            });
            *ordinal += 1;
        }
        Ok(Self {
            source,
            reduced,
            sites,
            order: vec![],
            unreachable: vec![],
        })
    }
    pub fn insert(&self, source: &str, header: &str, render: impl Fn(&Site) -> String) -> String {
        let mut out = header.to_owned();
        for (i, line) in source.split_inclusive('\n').enumerate() {
            for s in self.sites.iter().filter(|s| s.line == i + 1) {
                out.push_str(&render(s))
            }
            out.push_str(line);
        }
        out
    }
    pub fn annotated(&self, src: &str) -> String {
        self.insert(src, "#include <assert.h>\n", |s| {
            format!("    assert({});\n", s.predicate)
        })
    }
    pub fn ast_input(&self) -> String {
        self.insert(&self.reduced, "extern void endo_site(int,int);\n", |s| {
            format!("endo_site({}, ({}));\n", s.id, s.predicate)
        })
    }
    pub fn query(&self, target: usize, assume: &[usize], cover: bool) -> String {
        let harness = r#"extern int nondet_int(void);
static int endo_write(const char *fmt, ...) { return 0; }
static int endo_read(int *p) {
    if (nondet_int()) return 0;
    *p = nondet_int();
    return 1;
}
"#;
        let src = self.insert(&self.reduced, harness, |s| {
            if s.id == target {
                format!(
                    "__CPROVER_assert(({}), \"endo_target\");\n",
                    if cover { "0" } else { &s.predicate }
                )
            } else if assume.contains(&s.id) {
                format!("__CPROVER_assume({});\n", s.predicate)
            } else {
                "(void)0;\n".into()
            }
        });
        src.replace("printf(", "endo_write(")
            .replace("scanf(\"%d\",", "endo_read(")
    }
    // @arch node: Visit direct callees once before subsequent assertions
    pub fn order(&mut self, ast: &Value) -> Result<()> {
        let mut graph = BTreeMap::new();
        for f in
            kids(ast).filter(|f| f["kind"] == "FunctionDecl" && f["loc"]["includedFrom"].is_null())
        {
            if let Some(body) = kids(f).find(|v| v["kind"] == "CompoundStmt") {
                let name = f["name"].as_str().context("unnamed function")?;
                ensure!(
                    !matches!(name, "scanf" | "printf"),
                    "redefined library function"
                );
                let mut events = vec![];
                walk(body, "", name, &mut self.sites, &mut events)?;
                graph.insert(name.to_owned(), events);
            }
        }
        ensure!(
            self.sites.iter().all(|s| !s.function.is_empty()),
            "missing assertion in AST"
        );
        let mut visited = BTreeSet::new();
        visit(
            "main",
            &graph,
            &mut visited,
            &mut BTreeSet::new(),
            &mut self.order,
        )?;
        self.unreachable = graph
            .keys()
            .filter(|f| !visited.contains(*f))
            .cloned()
            .collect();
        ensure!(!self.order.is_empty(), "no reachable checks");
        Ok(())
    }
}
fn kids(n: &Value) -> impl Iterator<Item = &Value> {
    n["inner"].as_array().into_iter().flatten()
}
enum Event {
    Call(String),
    Check(usize),
}
fn visit(
    f: &str,
    graph: &BTreeMap<String, Vec<Event>>,
    seen: &mut BTreeSet<String>,
    stack: &mut BTreeSet<String>,
    order: &mut Vec<usize>,
) -> Result<()> {
    ensure!(!stack.contains(f), "recursive call to {f}");
    if !seen.insert(f.into()) {
        return Ok(());
    }
    stack.insert(f.into());
    for event in graph
        .get(f)
        .with_context(|| format!("unresolved function {f}"))?
    {
        match event {
            Event::Check(id) => order.push(*id),
            Event::Call(g)
                if !graph.contains_key(g) && matches!(g.as_str(), "printf" | "scanf") => {}
            Event::Call(g) => visit(g, graph, seen, stack, order)?,
        }
    }
    stack.remove(f);
    Ok(())
}
fn pure(n: &Value) -> Result<()> {
    let k = n["kind"].as_str().unwrap_or("");
    ensure!(
        !n["type"]["qualType"]
            .as_str()
            .unwrap_or("")
            .contains("volatile")
            && match k {
                "BinaryOperator" if n["opcode"] == "/" =>
                    n["inner"][1]["kind"] == "IntegerLiteral" && n["inner"][1]["value"] != "0",
                "BinaryOperator" => matches!(
                    n["opcode"].as_str(),
                    Some("<" | ">" | "<=" | ">=" | "==" | "!=" | "&&" | "||" | "+" | "-" | "*")
                ),
                "UnaryOperator" => matches!(n["opcode"].as_str(), Some("!" | "-" | "+")),
                "ImplicitCastExpr" | "ParenExpr" | "ArraySubscriptExpr" | "DeclRefExpr"
                | "IntegerLiteral" => true,
                _ => false,
            },
        "unsafe predicate node {k}"
    );
    for child in kids(n) {
        pure(child)?;
    }
    Ok(())
}
fn walk(n: &Value, parent: &str, f: &str, sites: &mut [Site], out: &mut Vec<Event>) -> Result<()> {
    let kind = n["kind"].as_str().unwrap_or("");
    if kind == "CallExpr" {
        let decl = &n["inner"][0]["inner"][0]["referencedDecl"];
        ensure!(decl["kind"] == "FunctionDecl", "indirect call");
        let name = decl["name"].as_str().context("unknown callee")?;
        if name == "endo_site" {
            ensure!(
                parent == "CompoundStmt",
                "assertion must be a separate statement in braces"
            );
            let id = n["inner"][1]["value"]
                .as_str()
                .context("site id")?
                .parse::<usize>()?;
            let s = sites
                .get_mut(id.checked_sub(1).context("invalid id")?)
                .context("invalid id")?;
            ensure!(s.function.is_empty(), "duplicate assertion");
            pure(&n["inner"][2])?;
            s.function = f.into();
            out.push(Event::Check(id));
            return Ok(());
        }
        if name == "scanf" {
            ensure!(
                kids(n).count() == 3 && n["inner"][2]["type"]["qualType"] == "int *",
                "only one int per scanf"
            );
        }
        out.push(Event::Call(name.into()))
    }
    for child in kids(n) {
        walk(child, kind, f, sites, out)?
    }
    Ok(())
}
