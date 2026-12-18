//! Compile the Markdown pages into one self-contained HTML file. Backticked Rust names link to
//! the file and line that define them.
use crate::code::{self, escape};
use crate::notes::Notes;
use crate::source::Source;
use serde_json::json;
use std::fmt::Write;
use std::path::{Path, PathBuf};

pub const GITHUB: &str = "https://github.com/functorial-inc/endo/blob/";
const TEMPLATE: &str = include_str!("template.html");

pub struct Html<'a> {
    src: &'a Source,
    notes: &'a Notes,
    pages: &'a [(String, String)],
    /// The release tag this is published under, or nothing for the copy in the repository.
    tag: Option<&'a str>,
    /// Set for a page that is not about the source. Its links start at the repository root.
    alone: Option<PathBuf>,
    pub errors: Vec<String>,
}

/// The sections of a compiled page, as (id, plain title). Headings that are links are titles of
/// something else.
pub fn headings(html: &str) -> impl Iterator<Item = (&str, String)> {
    html.lines().filter_map(|l| {
        let (id, rest) = l.strip_prefix("<h2 id=\"")?.split_once("\">")?;
        let title = rest.strip_suffix("</h2>")?;
        (!title.contains("<a ")).then(|| (id, plain(title)))
    })
}

fn plain(html: &str) -> String {
    let mut tag = false;
    html.chars()
        .filter(|c| {
            let was = tag;
            tag = *c == '<' || (tag && *c != '>');
            !tag && !was
        })
        .collect()
}

fn slug(path: &str) -> String {
    path.trim_end_matches(".md").replace("README", "overview")
}

/// `../src/a.rs` written in `docs/x.md`, from the repository root.
fn join(page: &str, href: &str) -> String {
    let mut at: Vec<_> = page.split('/').collect();
    at.pop();
    for part in href.split('/') {
        match part {
            ".." => {
                at.pop();
            }
            "." => {}
            p => at.push(p),
        }
    }
    at.join("/")
}

impl<'a> Html<'a> {
    pub fn new(src: &'a Source, notes: &'a Notes, pages: &'a [(String, String)]) -> Self {
        Self {
            src,
            notes,
            pages,
            tag: None,
            alone: None,
            errors: Vec::new(),
        }
    }

    pub fn at(mut self, tag: &'a str) -> Self {
        self.tag = Some(tag);
        self
    }

    pub fn alone(mut self, root: &Path) -> Self {
        self.alone = Some(root.to_owned());
        self
    }

    /// Where a file that is not one of these pages can be read.
    fn elsewhere(&self, target: &str) -> String {
        self.tag
            .map_or_else(|| format!("../{target}"), |t| crate::site::link(target, t))
    }

    pub fn build(&mut self) -> String {
        let pages = self.pages;
        let mut nav = String::new();
        let mut body = String::new();
        let mut group = "";
        for (path, text) in pages {
            let title = text
                .lines()
                .find_map(|l| l.strip_prefix("# "))
                .unwrap_or(path)
                .replace('`', "");
            let next = path.split_once('/').map_or("", |(g, _)| g);
            if next != group {
                if !group.is_empty() {
                    nav.push_str("</details>\n");
                }
                if !next.is_empty() {
                    let (first, rest) = next.split_at(1);
                    let name = first.to_uppercase() + rest;
                    writeln!(nav, "<details open><summary>{name}</summary>").unwrap();
                }
                group = next;
            }
            let id = slug(path);
            if path != "README.md" {
                writeln!(nav, "<a href=\"#{id}\">{}</a>", escape(&title)).unwrap();
            }
            let html = self.markdown(path, text);
            writeln!(
                body,
                "<article id=\"page-{id}\" data-page=\"{id}\">\n{html}</article>"
            )
            .unwrap();
        }
        if !group.is_empty() {
            nav.push_str("</details>\n");
        }
        // A closing script tag inside the data would end it early.
        let data = self
            .data()
            .to_string()
            .replace("</", "<\\/")
            .replace("<!", "\\u003c!");
        let page = "architecture.html";
        let site = self.tag.map_or(String::new(), |t| {
            format!(
                "<a class=\"home\" href=\"/docs/\">⟳ Endo docs</a>\n{}{}",
                crate::site::nav(page),
                crate::site::versions(t, page)
            )
        });
        TEMPLATE
            .replace("<!--SITE-->", &site)
            .replace("<!--VERSION-->", env!("CARGO_PKG_VERSION"))
            .replace("\"REF\"", &format!("'{}'", self.tag.unwrap_or("main")))
            .replace("/*LIGHT*/", &code::light())
            .replace("/*DARK*/", &code::dark())
            .replace("/*SYNTAX*/", &code::classes())
            .replace("<!--NAV-->", &nav)
            .replace("<!--PAGES-->", &body)
            .replace("\"DATA\"", &data)
    }

    fn data(&self) -> serde_json::Value {
        let src = self.src;
        let symbols: Vec<_> = src
            .symbols
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let node = self.notes.nodes.get(&i);
                json!([
                    s.path,
                    s.kind,
                    s.file,
                    s.line,
                    code::rust(&s.sig),
                    node.unwrap_or(&s.doc),
                    u8::from(node.is_some())
                ])
            })
            .collect();
        let calls: Vec<_> = src.calls.iter().chain(&self.notes.calls).collect();
        json!({
            "files": src.files.iter().map(|f| {
                let m = self.notes.modules.iter().find(|m| m.name == f.module);
                json!([f.path, f.module, m.map(|m| &m.layer), m.map(|m| &m.role)])
            }).collect::<Vec<_>>(),
            "symbols": symbols,
            "calls": calls,
            "externals": self.notes.externals.iter()
                .map(|(id, e)| json!([format!("ext_{}", crate::pages::id(id)), e.name, e.about]))
                .collect::<Vec<_>>(),
        })
    }

    fn source_link(&self, path: &str, line: usize, inner: &str, symbol: Option<usize>) -> String {
        let data = symbol.map_or(String::new(), |i| format!(" data-s=\"{i}\""));
        format!(
            "<a class=\"src\" data-file=\"{}\" data-line=\"{line}\"{data} href=\"{}#L{line}\">{inner}</a>",
            escape(path),
            escape(&self.elsewhere(path))
        )
    }

    /// A code span, linked when it names something in the source.
    fn code(&mut self, page: &str, text: &str) -> String {
        let html = format!("<code>{}</code>", escape(text));
        if self.alone.is_some() {
            return html;
        }
        let name = text.trim_end_matches("()");
        if let Some(f) = self
            .src
            .files
            .iter()
            .find(|f| f.path == name || f.module == name)
        {
            return self.source_link(&f.path, 1, &html, None);
        }
        let ident = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | ':'));
        // One lowercase word is as likely a command or a field as a function.
        let rust = name.contains("::") || name.starts_with(char::is_uppercase) || text != name;
        if !ident || !rust {
            return html;
        }
        if let Some(i) = self.src.lookup(name) {
            let s = &self.src.symbols[i];
            return self.source_link(&self.src.files[s.file].path, s.line, &html, Some(i));
        }
        let other = ["std::", "tokio::"].iter().any(|p| name.starts_with(p));
        if name.contains("::") && !other {
            self.errors.push(format!(
                "docs/architecture/{page}: `{text}` names nothing in the source, or more than one thing"
            ));
        }
        html
    }

    fn inline(&mut self, page: &str, s: &str) -> String {
        let mut out = String::new();
        let mut rest = s;
        while let Some(c) = rest.chars().next() {
            if let Some((code, tail)) = rest.strip_prefix('`').and_then(|r| r.split_once('`')) {
                out.push_str(&self.code(page, code));
                rest = tail;
                continue;
            }
            if let Some((bold, tail)) = rest.strip_prefix("**").and_then(|r| r.split_once("**")) {
                write!(out, "<strong>{}</strong>", self.inline(page, bold)).unwrap();
                rest = tail;
                continue;
            }
            let em = rest.strip_prefix('*').filter(|_| self.alone.is_some());
            if let Some((em, tail)) = em.and_then(|r| r.split_once('*')) {
                if !em.is_empty() && em.trim() == em {
                    write!(out, "<em>{}</em>", self.inline(page, em)).unwrap();
                    rest = tail;
                    continue;
                }
            }
            if let Some((label, tail)) = rest.strip_prefix('[').and_then(|r| r.split_once("](")) {
                if let Some((href, tail)) = tail.split_once(')') {
                    out.push_str(&self.anchor(page, label, href));
                    rest = tail;
                    continue;
                }
            }
            if rest.starts_with("\\|") {
                rest = &rest[1..];
                continue;
            }
            out.push_str(&escape(&c.to_string()));
            rest = &rest[c.len_utf8()..];
        }
        out
    }

    fn anchor(&mut self, page: &str, label: &str, href: &str) -> String {
        if href.starts_with("https://") {
            return format!(
                "<a href=\"{}\">{}</a>",
                escape(href),
                self.inline(page, label)
            );
        }
        if let Some(root) = &self.alone {
            let target = join(page, href);
            if !root.join(&target).exists() && target != crate::OUTPUT {
                self.errors.push(format!("{page}: broken link to {href}"));
            }
            let href = escape(&self.elsewhere(&target));
            return format!("<a href=\"{href}\">{}</a>", self.inline(page, label));
        }
        let target = join(&format!("{}/{page}", crate::DOCS), href);
        if target.ends_with(".rs") {
            let name = label.trim_matches('`');
            let html = format!("<code>{}</code>", escape(name));
            return match self.src.lookup(name) {
                Some(i) => {
                    let s = &self.src.symbols[i];
                    self.source_link(&self.src.files[s.file].path, s.line, &html, Some(i))
                }
                None => self.source_link(&target, 1, &html, None),
            };
        }
        let inner = self.inline(page, label);
        if target == crate::OUTPUT {
            return format!("<a href=\"#overview\">{inner}</a>");
        }
        match target.strip_prefix("docs/architecture/") {
            Some(p) if self.pages.iter().any(|(path, _)| path == p) => {
                format!("<a href=\"#{}\">{inner}</a>", slug(p))
            }
            _ if target.ends_with(".md") && !target.starts_with("docs/architecture/") => {
                let href = escape(&self.elsewhere(&target));
                format!("<a href=\"{href}\">{inner}</a>")
            }
            _ => {
                self.errors
                    .push(format!("docs/architecture/{page}: broken link to {href}"));
                inner
            }
        }
    }

    /// The Markdown these pages use: headings, paragraphs, lists, tables and fences.
    pub fn markdown(&mut self, page: &str, text: &str) -> String {
        let mut out = String::new();
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            let l = lines[i];
            let item = |l: &str| {
                l.strip_prefix("- ")
                    .map(|s| ("ul", s.to_owned()))
                    .or_else(|| {
                        let (n, s) = l.split_once(". ")?;
                        n.parse::<u32>().ok().map(|_| ("ol", s.to_owned()))
                    })
            };
            if l.trim().is_empty() || l.starts_with("<!--") {
                i += 1;
            } else if let Some(lang) = l.strip_prefix("```") {
                let end = (i + 1..lines.len())
                    .find(|&j| lines[j].starts_with("```"))
                    .unwrap_or(lines.len());
                let text = lines[i + 1..end].join("\n");
                if lang == "mermaid" {
                    let body = escape(&text);
                    writeln!(out, "<figure class=\"diagram\"><pre>{body}</pre></figure>").unwrap();
                } else {
                    let body = code::block(lang, &text);
                    writeln!(out, "<pre class=\"code\"><code>{body}</code></pre>").unwrap();
                }
                i = end + 1;
            } else if l.starts_with('#') {
                let n = l.bytes().take_while(|&b| b == b'#').count();
                let inner = self.inline(page, l[n..].trim());
                let id = plain(&inner)
                    .split(|c: char| !c.is_alphanumeric() && c != '.')
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("-")
                    .to_lowercase();
                // In the architecture a fragment names a page, so its headings have none.
                if self.alone.is_some() {
                    writeln!(out, "<h{n} id=\"{id}\">{inner}</h{n}>").unwrap();
                } else {
                    writeln!(out, "<h{n}>{inner}</h{n}>").unwrap();
                }
                i += 1;
            } else if l.starts_with('|') {
                out.push_str("<div class=\"table\"><table>\n");
                let mut row = 0;
                while i < lines.len() && lines[i].starts_with('|') {
                    if row != 1 {
                        let tag = if row == 0 { "th" } else { "td" };
                        let safe = lines[i].replace("\\|", "\u{1}");
                        let cells: Vec<String> = safe
                            .trim_matches('|')
                            .split('|')
                            .map(|c| c.trim().replace('\u{1}', "|"))
                            .collect();
                        out.push_str("<tr>");
                        for c in cells {
                            write!(out, "<{tag}>{}</{tag}>", self.inline(page, &c)).unwrap();
                        }
                        out.push_str("</tr>\n");
                    }
                    row += 1;
                    i += 1;
                }
                out.push_str("</table></div>\n");
            } else if let Some((tag, _)) = item(l) {
                writeln!(out, "<{tag}>").unwrap();
                while let Some((_, mut s)) = lines.get(i).and_then(|l| item(l)) {
                    i += 1;
                    while let Some(more) = lines.get(i).filter(|l| l.starts_with("  ")) {
                        s.push(' ');
                        s.push_str(more.trim());
                        i += 1;
                    }
                    writeln!(out, "<li>{}</li>", self.inline(page, &s)).unwrap();
                }
                writeln!(out, "</{tag}>").unwrap();
            } else {
                let start = i;
                while i < lines.len()
                    && !lines[i].trim().is_empty()
                    && !lines[i].starts_with(['|', '#', '`', '<'])
                    && (i == start || item(lines[i]).is_none())
                {
                    i += 1;
                }
                // A line that opens with a code span is still a paragraph.
                i = i.max(start + 1);
                while i < lines.len() && lines[i].starts_with('`') && !lines[i].starts_with("```") {
                    i += 1;
                }
                let text = lines[start..i].join(" ");
                writeln!(out, "<p>{}</p>", self.inline(page, &text)).unwrap();
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_code_spans_and_rejects_stale_names() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(
            dir.path().join("src/a.rs"),
            "\npub struct Gate;\nimpl Gate { fn go() {} }",
        )
        .unwrap();
        let src = Source::load(dir.path(), &["src/a.rs".into()]).unwrap();
        let notes = Notes::default();
        let pages = [(
            "modules/a.md".to_owned(),
            "# A\n\n`Gate::go` and `Gate` and [`a::Gate`](../../../src/a.rs)\nbut `plain` <b>\n"
                .to_owned(),
        )];
        let mut h = Html::new(&src, &notes, &pages);
        let html = h.markdown(&pages[0].0, &pages[0].1);
        assert_eq!(html.matches("href=\"../src/a.rs#L").count(), 3, "{html}");
        assert!(html.contains("<code>plain</code> &lt;b&gt;"));
        assert!(h.errors.is_empty());
        h.markdown("modules/a.md", "`Gate::gone` [x](y.md)");
        assert_eq!(h.errors.len(), 2);
    }
}
