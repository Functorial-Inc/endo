//! docs/architecture/**/*.md: generated blocks between markers, prose around them.
//! Diagrams are Mermaid, so the pages also read well on GitHub.
use crate::notes::{top, Flow, Notes, Step, LAYERS};
use crate::source::{Source, Symbol};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub struct Page {
    /// Relative to docs/architecture.
    pub path: String,
    pub title: String,
    pub blocks: Vec<(&'static str, String)>,
}

/// Mermaid reads quotes, semicolons and hashes as syntax.
fn plain(s: &str) -> String {
    s.replace('"', "'")
        .replace(';', ",")
        .replace(['#', '`'], "")
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|")
}

pub fn id(path: &str) -> String {
    path.replace("::", "__").replace('-', "_")
}

struct Writer<'a> {
    src: &'a Source,
    notes: &'a Notes,
}

pub fn all(src: &Source, notes: &Notes) -> Vec<Page> {
    let w = Writer { src, notes };
    let mut pages = Vec::new();
    for (folder, flows) in [("sequences", &notes.sequences), ("states", &notes.states)] {
        for (id, flow) in flows {
            pages.push(Page {
                path: format!("{folder}/{id}.md"),
                title: flow.title.clone(),
                blocks: vec![
                    (
                        "diagram",
                        if folder == "states" {
                            w.states(flow)
                        } else {
                            w.sequence(flow)
                        },
                    ),
                    ("steps", w.steps(flow, folder == "states")),
                ],
            });
        }
    }
    let tops: BTreeSet<&str> = notes.modules.iter().map(|m| top(&m.name)).collect();
    for t in tops {
        pages.push(Page {
            path: format!("modules/{t}.md"),
            title: format!("`{t}`"),
            blocks: vec![
                ("files", w.files(t)),
                ("calls", w.calls(t)),
                ("items", w.items(t)),
            ],
        });
    }
    pages.push(Page {
        path: "externals.md".into(),
        title: "Outside the program".into(),
        blocks: vec![("externals", w.externals())],
    });
    pages.insert(
        0,
        Page {
            path: "README.md".into(),
            title: "Endo architecture".into(),
            blocks: vec![
                ("context", w.context()),
                ("dependencies", w.dependencies()),
                ("modules", w.modules()),
                ("configuration", w.configuration()),
                ("contents", contents(&pages)),
            ],
        },
    );
    pages
}

fn contents(pages: &[Page]) -> String {
    let mut s = String::new();
    for (folder, name) in [
        ("sequences/", "Sequence diagrams"),
        ("states/", "State machines"),
        ("modules/", "Modules and call graphs"),
    ] {
        writeln!(s, "**{name}**\n").unwrap();
        for p in pages.iter().filter(|p| p.path.starts_with(folder)) {
            writeln!(s, "- [{}]({})", p.title.replace('`', ""), p.path).unwrap();
        }
        s.push('\n');
    }
    s.push_str("**Reference**\n\n- [Outside the program](externals.md)\n");
    s
}

impl Writer<'_> {
    fn link(&self, s: &Symbol, depth: usize) -> String {
        format!(
            "[`{}`]({}{})",
            s.path,
            "../".repeat(depth + 2),
            self.src.files[s.file].path
        )
    }

    fn layer(&self, module: &str) -> &str {
        self.notes
            .modules
            .iter()
            .find(|m| m.name == module)
            .map_or("core", |m| &m.layer)
    }

    /// GitHub has no stylesheet for these, so the colors travel with each diagram.
    fn classes(&self, used: &BTreeSet<String>) -> String {
        let mut s = String::new();
        for (class, color) in [
            ("entry", "#6b4bd6"),
            ("ui", "#2f6bff"),
            ("core", "#1d6b45"),
            ("remote", "#c4742b"),
            ("local", "#8a5a00"),
            ("service", "#c43b45"),
            ("external", "#7b7f8c"),
        ] {
            if used.contains(class) {
                writeln!(s, "  classDef {class} stroke:{color},stroke-width:2px").unwrap();
            }
        }
        s
    }

    fn flowchart(
        &self,
        nodes: &BTreeMap<String, (String, String)>,
        edges: &BTreeSet<(String, String, bool)>,
    ) -> String {
        let mut s = String::from("```mermaid\nflowchart LR\n");
        for (id, (label, class)) in nodes {
            let label = plain(label);
            if class == "external" {
                writeln!(s, "  {id}([\"{label}\"]):::{class}").unwrap();
            } else {
                writeln!(s, "  {id}[\"{label}\"]:::{class}").unwrap();
            }
        }
        for (a, b, dotted) in edges {
            writeln!(s, "  {a} {} {b}", if *dotted { "-.->" } else { "-->" }).unwrap();
        }
        let used = nodes.values().map(|(_, c)| c.clone()).collect();
        s.push_str(&self.classes(&used));
        s.push_str("```\n");
        s
    }

    fn external(&self, id: &str) -> (String, (String, String)) {
        let name = self.notes.externals.get(id).map_or(id, |e| &e.name);
        (
            format!("ext_{}", self::id(id)),
            (name.into(), "external".into()),
        )
    }

    /// Which top-level module reaches which external.
    fn context(&self) -> String {
        let mut nodes = BTreeMap::new();
        let mut edges = BTreeSet::new();
        for io in &self.notes.io {
            let m = top(&self.src.symbols[io.symbol].module);
            let (ext, node) = self.external(&io.external);
            nodes.insert(ext.clone(), node);
            nodes.insert(id(m), (m.to_owned(), self.layer(m).to_owned()));
            edges.insert((id(m), ext, false));
        }
        self.flowchart(&nodes, &edges)
    }

    fn dependencies(&self) -> String {
        let mut nodes = BTreeMap::new();
        let mut edges = BTreeSet::new();
        for (a, b) in self.src.uses() {
            for m in [&a, &b] {
                nodes.insert(id(m), (m.clone(), self.layer(m).to_owned()));
            }
            edges.insert((id(&a), id(&b), false));
        }
        self.flowchart(&nodes, &edges)
    }

    fn modules(&self) -> String {
        let mut s = String::new();
        for (layer, about) in LAYERS {
            writeln!(
                s,
                "### {layer}\n\n{about}.\n\n| Module | Role |\n| --- | --- |"
            )
            .unwrap();
            for m in self.notes.modules.iter().filter(|m| m.layer == layer) {
                let f = self.src.file_of(&m.name).unwrap();
                writeln!(
                    s,
                    "| [`{}`](../../{}) | {} |",
                    m.name,
                    f.path,
                    cell(&m.role)
                )
                .unwrap();
            }
            s.push('\n');
        }
        s
    }

    fn configuration(&self) -> String {
        let mut s = String::from("| Variable | Read by |\n| --- | --- |\n");
        for (name, readers) in self.src.environment() {
            let by: Vec<_> = readers
                .iter()
                .map(|&i| self.link(&self.src.symbols[i], 0))
                .collect();
            writeln!(s, "| `{name}` | {} |", by.join(", ")).unwrap();
        }
        s
    }

    fn externals(&self) -> String {
        let mut s = String::new();
        for (id, e) in &self.notes.externals {
            writeln!(s, "## {}\n\n{}.\n", e.name, e.about).unwrap();
            let mut rows: Vec<_> = self
                .notes
                .io
                .iter()
                .filter(|io| io.external == *id)
                .map(|io| (self.link(&self.src.symbols[io.symbol], 0), cell(&io.what)))
                .collect();
            rows.sort();
            if !rows.is_empty() {
                s.push_str("| Where | What crosses the boundary |\n| --- | --- |\n");
                for (at, what) in rows {
                    writeln!(s, "| {at} | {what} |").unwrap();
                }
                s.push('\n');
            }
        }
        s
    }

    fn files(&self, t: &str) -> String {
        let mut s = String::from("| File | Layer | Role |\n| --- | --- | --- |\n");
        for m in self.notes.modules.iter().filter(|m| top(&m.name) == t) {
            let f = &self.src.file_of(&m.name).unwrap().path;
            writeln!(
                s,
                "| [`{}`](../../../{f}) | {} | {} |",
                m.name,
                m.layer,
                cell(&m.role)
            )
            .unwrap();
        }
        s
    }

    /// Edges between annotated functions. A path through unannotated helpers is dotted.
    fn annotated(&self) -> BTreeSet<(usize, usize, bool)> {
        let mut next: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &(a, b) in self.src.calls.iter().chain(&self.notes.calls) {
            next.entry(a).or_default().push(b);
        }
        let mut out = BTreeSet::new();
        for &from in self.notes.nodes.keys() {
            let mut seen = BTreeSet::from([from]);
            let mut queue: Vec<_> = vec![(from, false)];
            let mut found: BTreeMap<usize, bool> = BTreeMap::new();
            while let Some((at, indirect)) = queue.pop() {
                for &to in next.get(&at).into_iter().flatten() {
                    if self.notes.nodes.contains_key(&to) {
                        let e = found.entry(to).or_insert(indirect);
                        *e &= indirect;
                    } else if seen.insert(to) {
                        queue.push((to, true));
                    }
                }
            }
            found.remove(&from);
            out.extend(found.into_iter().map(|(to, indirect)| (from, to, indirect)));
        }
        out
    }

    fn calls(&self, t: &str) -> String {
        let mut nodes = BTreeMap::new();
        let mut edges = BTreeSet::new();
        let module = |i: usize| top(&self.src.symbols[i].module);
        let mut add = |i: usize| {
            let s = &self.src.symbols[i];
            let label = s
                .path
                .strip_prefix(t)
                .and_then(|p| p.strip_prefix("::"))
                .unwrap_or(&s.path);
            let key = id(&s.path);
            nodes.insert(
                key.clone(),
                (label.to_owned(), self.layer(&s.module).to_owned()),
            );
            key
        };
        let mut callers = BTreeSet::new();
        for (a, b, indirect) in self.annotated() {
            if module(a) == t {
                let (a, b) = (add(a), add(b));
                edges.insert((a, b, indirect));
            } else if module(b) == t {
                callers.insert((module(a).to_owned(), add(b)));
            }
        }
        for io in self.notes.io.iter().filter(|io| module(io.symbol) == t) {
            let a = add(io.symbol);
            edges.insert((a, self.external(&io.external).0, true));
        }
        for io in self.notes.io.iter().filter(|io| module(io.symbol) == t) {
            let (key, node) = self.external(&io.external);
            nodes.insert(key, node);
        }
        for (m, b) in callers {
            nodes.insert(id(&m), (m.clone(), self.layer(&m).to_owned()));
            edges.insert((id(&m), b, false));
        }
        if edges.is_empty() {
            return "No annotated calls cross this module.\n".into();
        }
        self.flowchart(&nodes, &edges)
    }

    fn items(&self, t: &str) -> String {
        let mut s = String::from("| Item | Purpose |\n| --- | --- |\n");
        let mut any = false;
        for (&i, why) in &self.notes.nodes {
            let sym = &self.src.symbols[i];
            if top(&sym.module) == t {
                any = true;
                writeln!(s, "| {} | {} |", self.link(sym, 1), cell(why)).unwrap();
            }
        }
        if any {
            s
        } else {
            "Nothing here is annotated beyond its role.\n".into()
        }
    }

    fn sequence(&self, flow: &Flow) -> String {
        let mut s = String::from("```mermaid\nsequenceDiagram\n  autonumber\n");
        let mut seen = Vec::new();
        let mut body = String::new();
        let mut join = |who: &str| {
            let (key, label) = match self.notes.externals.get(who) {
                Some(e) => (self.external(who).0, e.name.clone()),
                None => (id(who), who.to_owned()),
            };
            if !seen.iter().any(|(k, _)| *k == key) {
                seen.push((key.clone(), label));
            }
            key
        };
        for (_, step, at) in &flow.steps {
            let pad = "  ";
            match step {
                Step::Message(a, b, text, reply) => {
                    let (a, b) = (join(a), join(b));
                    let arrow = if *reply { "-->>" } else { "->>" };
                    writeln!(body, "{pad}%% {}", self.src.symbols[*at].path).unwrap();
                    writeln!(body, "{pad}{a}{arrow}{b}: {}", plain(text)).unwrap();
                }
                Step::Note(who, text) => {
                    let who = join(who);
                    writeln!(body, "{pad}Note over {who}: {}", plain(text)).unwrap();
                }
                Step::Block(b, why) => {
                    writeln!(body, "{}", format!("{pad}{b} {}", plain(why)).trim_end()).unwrap();
                }
            }
        }
        for (key, label) in seen {
            writeln!(s, "  participant {key} as {}", plain(&label)).unwrap();
        }
        s + &body + "```\n"
    }

    fn states(&self, flow: &Flow) -> String {
        let mut s = String::from("```mermaid\nstateDiagram-v2\n  direction LR\n");
        for (_, step, _) in &flow.steps {
            if let Step::Message(a, b, text, _) = step {
                writeln!(s, "  {a} --> {b}: {}", plain(text)).unwrap();
            }
        }
        s + "```\n"
    }

    fn steps(&self, flow: &Flow, states: bool) -> String {
        let mut s = format!(
            "| # | {} | In the code |\n| --- | --- | --- |\n",
            if states { "Transition" } else { "Step" }
        );
        let name = |who: &str| {
            self.notes
                .externals
                .get(who)
                .map_or_else(|| format!("`{who}`"), |e| e.name.clone())
        };
        let mut n = 0;
        for (_, step, at) in &flow.steps {
            if let Step::Message(a, b, text, _) = step {
                n += 1;
                let (a, b) = if states {
                    (a.clone(), b.clone())
                } else {
                    (name(a), name(b))
                };
                writeln!(
                    s,
                    "| {n} | {a} → {b}: {} | {} |",
                    cell(text),
                    self.link(&self.src.symbols[*at], 1)
                )
                .unwrap();
            }
        }
        s
    }
}

/// Put fresh blocks into a page and keep everything written around them.
pub fn merge(page: &Page, old: Option<&str>) -> Result<String, String> {
    let begin = |name: &str| format!("<!-- arch:begin {name} -->");
    let end = |name: &str| format!("<!-- arch:end {name} -->");
    let Some(old) = old else {
        let mut s = format!("# {}\n", page.title);
        for (name, body) in &page.blocks {
            write!(s, "\n{}\n{}\n{}\n", begin(name), body.trim_end(), end(name)).unwrap();
        }
        return Ok(s);
    };
    let mut text = old.to_owned();
    for (name, body) in &page.blocks {
        let (b, e) = (begin(name), end(name));
        let range = text
            .find(&b)
            .map(|i| i + b.len())
            .zip(text.find(&e))
            .filter(|(i, j)| i <= j)
            .ok_or_else(|| format!("docs/architecture/{}: missing `{b}` or `{e}`", page.path))?;
        text.replace_range(range.0..range.1, &format!("\n{}\n", body.trim_end()));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_keeps_prose_and_needs_markers() {
        let page = |body: &str| Page {
            path: "a.md".into(),
            title: "A".into(),
            blocks: vec![("x", body.into())],
        };
        let first = merge(&page("one"), None).unwrap();
        let edited = first.replace("# A\n", "# A\n\nMy prose.\n");
        let next = merge(&page("two"), Some(&edited)).unwrap();
        assert!(next.contains("My prose.") && next.contains("\ntwo\n") && !next.contains("one"));
        assert_eq!(merge(&page("two"), Some(&next)).unwrap(), next);
        assert!(merge(&page("two"), Some("# A")).is_err());
    }
}
