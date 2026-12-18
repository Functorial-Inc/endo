// @arch module core: What each release changed, compiled in from CHANGELOG.md
//! The text ships inside the executable, so it always describes the version that is running
//! and needs no network.
use anyhow::{bail, Result};

const TEXT: &str = include_str!("../CHANGELOG.md");
const RECENT: usize = 5;

/// The sections that say something, newest first, each without its `## `.
fn sections(text: &str) -> Vec<&str> {
    text.split("\n## ")
        .skip(1)
        .map(str::trim)
        .filter(|s| s.contains('\n'))
        .collect()
}

// @arch node: The Markdown /changelog shows. Newest last, because a transcript is read from the bottom
pub fn show(arg: &str) -> Result<String> {
    let all = sections(TEXT);
    let shown = match arg {
        "" => &all[..all.len().min(RECENT)],
        "all" => &all[..],
        _ => bail!("Use /changelog or /changelog all."),
    };
    let mut out = String::from("Changelog\n");
    for s in shown.iter().rev() {
        out.push_str(&format!("\n## {s}\n"));
    }
    out.push_str(&format!("\nThis is Endo {}.", env!("CARGO_PKG_VERSION")));
    if shown.len() < all.len() {
        out.push_str(" `/changelog all` shows every release.");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_release_is_listed_in_order() {
        let versions: Vec<_> = sections(TEXT)
            .iter()
            .map(|s| s.split_whitespace().next().unwrap())
            .filter(|v| *v != "Unreleased")
            .map(|v| semver::Version::parse(v).unwrap())
            .collect();
        assert_eq!(versions[0].to_string(), env!("CARGO_PKG_VERSION"));
        assert!(versions.windows(2).all(|w| w[0] > w[1]));
    }

    #[test]
    fn empty_sections_are_hidden_and_the_newest_comes_last() {
        assert_eq!(
            sections("# C\n\n## Unreleased\n\n## 2.0.0 (d)\n\n- b\n\n## 1.0.0 (d)\n\n- a\n"),
            ["2.0.0 (d)\n\n- b", "1.0.0 (d)\n\n- a"]
        );
        let (recent, all) = (show("").unwrap(), show("all").unwrap());
        assert!(recent.contains("/changelog all") && !recent.contains("## 0.13.0"));
        assert!(all.find("## 0.13.0").unwrap() < all.find("## 0.20.0").unwrap());
        assert!(show("0.1").is_err());
    }
}
