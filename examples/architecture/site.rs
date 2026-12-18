//! The documentation of one version for the web: the guide, the spec format, the changelog and
//! the architecture. infra's publish-endo uploads it beside that version's downloads.
use crate::code;
use crate::html::{headings, Html, GITHUB};
use crate::notes::Notes;
use crate::source::Source;
use anyhow::{Context, Result};
use std::path::Path;

/// File in the repository, file on the site, name in the navigation.
pub const PAGES: [(&str, &str, &str); 4] = [
    ("README.md", "index.html", "Guide"),
    ("docs/spec-format.md", "spec-format.html", "Spec format"),
    (crate::OUTPUT, "architecture.html", "Architecture"),
    ("CHANGELOG.md", "changelog.html", "Changelog"),
];

const TEMPLATE: &str = include_str!("site.html");
const VERSIONS: &str = include_str!("versions.html");

/// Where a file of the repository is on the site, or on GitHub at this version.
pub fn link(target: &str, tag: &str) -> String {
    let arch = target.starts_with(crate::DOCS).then_some(crate::OUTPUT);
    PAGES
        .iter()
        .find(|(file, ..)| *file == arch.unwrap_or(target))
        .map_or_else(
            || format!("{GITHUB}{tag}/{target}"),
            |(_, page, _)| (*page).to_owned(),
        )
}

pub fn nav(current: &str) -> String {
    PAGES
        .iter()
        .map(|(_, page, name)| {
            let here = if *page == current {
                " aria-current=\"page\""
            } else {
                ""
            };
            format!("  <a href=\"{page}\"{here}>{name}</a>\n")
        })
        .collect()
}

pub fn versions(tag: &str, page: &str) -> String {
    VERSIONS.replace("VERSION", tag).replace("PAGE", page)
}

/// (file name, HTML)
type Files = Vec<(String, String)>;

/// Every page, and the links that lead nowhere.
pub fn build(
    root: &Path,
    src: &Source,
    notes: &Notes,
    arch: &[(String, String)],
) -> Result<(Files, Vec<String>)> {
    let tag = concat!("v", env!("CARGO_PKG_VERSION"));
    let mut errors = Vec::new();
    let mut out = Vec::new();
    for (file, page, name) in PAGES {
        let html = if file == crate::OUTPUT {
            // Its broken links were reported when the copy in the repository was built.
            Html::new(src, notes, arch).at(tag).build()
        } else {
            let text =
                std::fs::read_to_string(root.join(file)).with_context(|| format!("read {file}"))?;
            let mut h = Html::new(src, notes, &[]).at(tag).alone(root);
            let body = h.markdown(file, &text);
            errors.append(&mut h.errors);
            let toc: String = headings(&body)
                .map(|(id, title)| format!("<a href=\"#{id}\">{title}</a>\n"))
                .collect();
            TEMPLATE
                .replace("/*LIGHT*/", &code::light())
                .replace("/*DARK*/", &code::dark())
                .replace("/*SYNTAX*/", &code::classes())
                .replace("<!--TITLE-->", name)
                .replace("<!--VERSIONS-->", &versions(tag, page))
                .replace("<!--VERSION-->", tag)
                .replace("<!--NAV-->", &nav(page))
                .replace("<!--TOC-->", &toc)
                .replace("<!--PAGE-->", &body)
        };
        out.push((page.to_owned(), html));
    }
    Ok((out, errors))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_files_lead_to_their_page_or_to_this_version_on_github() {
        assert_eq!(link("docs/spec-format.md", "v1.2.3"), "spec-format.html");
        assert_eq!(
            link("docs/architecture/README.md", "v1.2.3"),
            "architecture.html"
        );
        assert!(link("LICENSE", "v1.2.3").ends_with("/blob/v1.2.3/LICENSE"));
    }

    #[test]
    fn pages_link_each_other_and_report_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("docs")).unwrap();
        for (file, text) in [
            (
                "README.md",
                "# Endo\n\n## Use *it* `now`\n\n[format](docs/spec-format.md) and `a::b`\n",
            ),
            (
                "docs/spec-format.md",
                "# Format\n\n[guide](../README.md) [gone](gone.md)\n",
            ),
            ("CHANGELOG.md", "# Changelog\n\n## 1.0.0 (d)\n\n- x\n"),
        ] {
            std::fs::write(dir.path().join(file), text).unwrap();
        }
        let (pages, errors) =
            build(dir.path(), &Source::default(), &Notes::default(), &[]).unwrap();
        let guide = &pages[0].1;
        assert!(guide.contains("<a href=\"spec-format.html\">format</a>"));
        assert!(guide.contains("<h2 id=\"use-it-now\">Use <em>it</em> <code>now</code></h2>"));
        assert!(guide.contains("<a href=\"#use-it-now\">Use it now</a>"));
        assert!(guide.contains("<code>a::b</code>"));
        assert!(pages[1].1.contains("<a href=\"index.html\">guide</a>"));
        assert!(pages[2].1.contains("docs/architecture.html"));
        assert_eq!(errors.len(), 1, "{errors:?}");
    }
}
