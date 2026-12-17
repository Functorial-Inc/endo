// @arch module core: Which agent answers the model calls, and where Lean checks run
//! The choice is made in the first-run dialog, with `endo setup` or with `/agents`, and is read
//! again for each call, so a change takes effect at once. A `/agents` choice in this process wins,
//! then the environment, then the saved choice.
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::PathBuf,
    sync::Mutex,
};

// @arch node: The agent that writes the next message. Endo keeps the conversation and runs the tools
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(into = "String")]
pub enum Inference {
    #[default]
    Functorial,
    Claude,
    Codex,
    /// A command named in `~/.endo/agents.json`.
    Custom(&'static str),
}

impl From<Inference> for String {
    fn from(p: Inference) -> Self {
        p.id().into()
    }
}

// Derived, this would borrow the name from the input.
impl<'de> Deserialize<'de> for Inference {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        Self::try_from(String::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

impl TryFrom<String> for Inference {
    type Error = String;
    /// Accepts any well-formed name, so a removed agent does not make the saved file unreadable.
    fn try_from(s: String) -> std::result::Result<Self, String> {
        Ok(match s.trim().to_lowercase().as_str() {
            "functorial" | "endo" | "ergo" => Self::Functorial,
            "claude" | "claude-code" => Self::Claude,
            "codex" => Self::Codex,
            name if well_formed(name) => Self::Custom(intern(name)),
            _ => return Err(format!("{s:?} is not an agent name")),
        })
    }
}

fn well_formed(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_.".contains(&b))
}

/// Keep one copy of each name, so that a choice stays a small `Copy` value.
fn intern(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap();
    if let Some(known) = names.get(name) {
        return known;
    }
    let kept: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.insert(kept);
    kept
}

// @arch node: A command from agents.json that reads the conversation on stdin and answers on stdout
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Program {
    /// The program and its arguments. `{system}` becomes the path of a file with the instructions.
    pub command: Vec<String>,
    #[serde(default)]
    pub about: String,
    /// The context window, in tokens.
    #[serde(default = "window")]
    pub window: u32,
}

fn window() -> u32 {
    128_000
}

// @arch node: The agents that the user added. A project cannot add one, because it is a command to run
// @arch io dot-endo: Reads agents.json
pub fn programs() -> Result<BTreeMap<String, Program>> {
    let path = crate::toolchain::home()?.join("agents.json");
    match std::fs::read(&path) {
        Ok(data) => parse_programs(&data).with_context(|| format!("{}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(e).with_context(|| format!("{}", path.display())),
    }
}

fn parse_programs(data: &[u8]) -> Result<BTreeMap<String, Program>> {
    let all: BTreeMap<String, Program> = serde_json::from_slice(data)?;
    for (name, p) in &all {
        let known = Inference::try_from(name.clone());
        ensure!(
            matches!(known, Ok(Inference::Custom(n)) if n == name),
            "{name:?} must be a new lowercase name"
        );
        ensure!(
            p.command.first().is_some_and(|c| !c.is_empty()),
            "{name} needs a command"
        );
        ensure!(p.window >= 8_000, "{name} needs a window of at least 8000");
    }
    Ok(all)
}

// @arch node: One row of /agents
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: &'static str,
    pub provider: Inference,
    pub about: String,
    pub installed: bool,
}

// @arch node: Every agent that /agents offers, and what is wrong with agents.json, if anything
pub fn agents() -> (Vec<Entry>, Option<String>) {
    let mut all: Vec<_> = [
        (Inference::Functorial, "Ergo on Functorial (default)"),
        (Inference::Claude, "Claude Code, with its own sign-in"),
        (Inference::Codex, "Codex, with its own sign-in"),
    ]
    .into_iter()
    .map(|(provider, about)| Entry {
        id: provider.short(),
        provider,
        about: about.into(),
        installed: provider.program().is_none_or(|p| find(p).is_some()),
    })
    .collect();
    let (custom, error) = match programs() {
        Ok(p) => (p, None),
        Err(e) => (BTreeMap::new(), Some(format!("{e:#}"))),
    };
    all.extend(custom.into_iter().map(|(name, p)| {
        let provider = Inference::Custom(intern(&name));
        Entry {
            id: provider.short(),
            provider,
            installed: find(&p.command[0]).is_some(),
            about: if p.about.is_empty() {
                crate::auth::clean(&p.command.join(" "))
            } else {
                crate::auth::clean(&p.about)
            },
        }
    }));
    (all, error)
}

// @arch node: The agents as text, with the current one marked
pub fn listing() -> String {
    let (all, error) = agents();
    let now = current().inference;
    let mut lines = vec!["Agents · /agents NAME switches".to_owned()];
    for a in all {
        let mark = if a.provider == now { "●" } else { " " };
        let missing = if a.installed { "" } else { " · not installed" };
        lines.push(format!("{mark} {:<12} {}{missing}", a.id, a.about));
    }
    lines.push(match error {
        Some(e) => format!("× {}", crate::auth::clean(&e)),
        None => "Add your own in ~/.endo/agents.json".into(),
    });
    lines.join("\n")
}

/// What `/agents` chose in this process.
static SESSION: Mutex<Option<Inference>> = Mutex::new(None);

// @arch node: Swap the agent for the next message. The conversation and the document stay
pub fn switch(name: &str) -> Result<String> {
    let provider = known(name)?;
    let (all, _) = agents();
    let entry = all.iter().find(|a| a.provider == provider);
    ensure!(
        entry.is_some_and(|a| a.installed),
        "{} is not installed on this computer",
        provider.agent()
    );
    let mut note = format!("Agent · {}", provider.agent());
    if std::env::var("ENDO_INFERENCE").is_ok_and(|v| !v.trim().is_empty()) {
        note.push_str(" for this session. ENDO_INFERENCE decides the next one");
    } else {
        save(Backends {
            inference: provider,
            ..saved().unwrap_or_default()
        })?;
    }
    *SESSION.lock().unwrap() = Some(provider);
    Ok(note)
}

/// An agent that exists, from what a person typed.
fn known(name: &str) -> Result<Inference> {
    let choices = || {
        let (all, _) = agents();
        all.iter().map(|a| a.id).collect::<Vec<_>>().join(", ")
    };
    let provider = Inference::try_from(name.to_owned()).map_err(anyhow::Error::msg)?;
    if let Inference::Custom(id) = provider {
        ensure!(
            programs()?.contains_key(id),
            "There is no agent {id}. Choose {}, or add it to ~/.endo/agents.json",
            choices()
        );
    }
    Ok(provider)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lean {
    #[default]
    Functorial,
    Local,
}

// @arch node: The chosen providers. Without a choice, everything runs on Functorial
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Backends {
    #[serde(default)]
    pub inference: Inference,
    #[serde(default)]
    pub lean: Lean,
}

impl Backends {
    /// Whether any part needs a Functorial account.
    pub fn account(self) -> bool {
        self.inference == Inference::Functorial || self.lean == Lean::Functorial
    }
}

impl Inference {
    pub fn name(self) -> &'static str {
        match self {
            Self::Functorial => "Functorial",
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Custom(name) => name,
        }
    }
    /// The spelling in settings, flags and the environment.
    pub fn id(self) -> &'static str {
        match self {
            Self::Functorial => "functorial",
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Custom(name) => name,
        }
    }
    /// The spelling `/agents` shows.
    pub fn short(self) -> &'static str {
        match self {
            Self::Functorial => "endo",
            other => other.id(),
        }
    }
    /// Who signs a reply in the transcript and the history.
    pub fn agent(self) -> &'static str {
        match self {
            Self::Functorial => "Endo",
            other => other.name(),
        }
    }
    /// The program a built-in local provider runs.
    pub fn program(self) -> Option<&'static str> {
        match self {
            Self::Functorial => None,
            Self::Claude => Some("claude"),
            Self::Codex => Some("codex"),
            Self::Custom(_) => None,
        }
    }
}

impl Lean {
    pub fn name(self) -> &'static str {
        match self {
            Self::Functorial => "Functorial",
            Self::Local => "this computer",
        }
    }
}

// @arch node: Change the parts of the choice that were named
pub fn choose(inference: Option<&str>, lean: Option<&str>) -> Result<Backends> {
    let mut b = saved().unwrap_or_default();
    if let Some(s) = inference {
        b.inference = known(s).context(format!("--inference is {NAMES}"))?;
    }
    if let Some(s) = lean {
        b.lean = serde_json::from_value(s.to_lowercase().into())
            .map_err(|_| anyhow::anyhow!("--lean is functorial or local"))?;
    }
    Ok(b)
}

const NAMES: &str = "functorial, claude, codex or a name in ~/.endo/agents.json";

fn file() -> Result<PathBuf> {
    Ok(crate::toolchain::home()?.join("backend.json"))
}

fn variable<T: serde::de::DeserializeOwned>(name: &str) -> Option<T> {
    let value = std::env::var(name).ok()?.trim().to_lowercase();
    serde_json::from_value(value.into()).ok()
}

// @arch node: The saved choice, if there is a readable one
// @arch io dot-endo: Reads backend.json
fn saved() -> Option<Backends> {
    // Unit tests must not follow, or spend, the choice of whoever runs them.
    if cfg!(test) {
        return None;
    }
    serde_json::from_slice(&std::fs::read(file().ok()?).ok()?).ok()
}

// @arch node: The providers for the next call
pub fn current() -> Backends {
    let saved = saved().unwrap_or_default();
    Backends {
        inference: SESSION
            .lock()
            .unwrap()
            .or_else(|| variable("ENDO_INFERENCE"))
            .unwrap_or(saved.inference),
        lean: variable("ENDO_LEAN").unwrap_or(saved.lean),
    }
}

// @arch node: Check for a Functorial sign-in only if the next step needs one
pub fn ready(id: &crate::auth::Gateway, inference: bool) -> Result<()> {
    let b = current();
    let needed = b.lean == Lean::Functorial || inference && b.inference == Inference::Functorial;
    anyhow::ensure!(
        !needed || id.signed_in()?,
        "Run endo auth login first, or endo setup to work without an account"
    );
    Ok(())
}

// @arch node: Has anyone chosen yet, here or in the environment
pub fn chosen() -> bool {
    saved().is_some()
        || (variable::<Inference>("ENDO_INFERENCE").is_some()
            && variable::<Lean>("ENDO_LEAN").is_some())
}

// @arch node: Reject a misspelled environment choice instead of using another provider
pub fn validate() -> Result<()> {
    let set = |name: &str| std::env::var(name).is_ok_and(|v| !v.trim().is_empty());
    if set("ENDO_INFERENCE") {
        let name = std::env::var("ENDO_INFERENCE")?;
        known(&name).with_context(|| format!("ENDO_INFERENCE is {NAMES}"))?;
    }
    anyhow::ensure!(
        !set("ENDO_LEAN") || variable::<Lean>("ENDO_LEAN").is_some(),
        "ENDO_LEAN is functorial or local"
    );
    Ok(())
}

// @arch node: Remember the choice
// @arch io dot-endo: Replaces backend.json
pub fn save(choice: Backends) -> Result<()> {
    let path = file()?;
    let dir = path.parent().context("invalid settings path")?;
    std::fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut tmp, &choice)?;
    tmp.flush()?;
    tmp.persist(path)?;
    Ok(())
}

// @arch node: Move Lean to Functorial after a sign-in, if it was local
/// True if that changed anything.
pub fn upgrade_lean() -> Result<bool> {
    let Some(old) = saved().filter(|b| b.lean == Lean::Local) else {
        return Ok(false);
    };
    save(Backends {
        lean: Lean::Functorial,
        ..old
    })?;
    Ok(true)
}

// @arch node: Find a program on the PATH
pub fn find(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return Some(PathBuf::from(program)).filter(|p| p.is_absolute() && p.is_file());
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(program))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_keeps_its_spelling_and_an_old_file_still_opens() {
        let b = Backends {
            inference: Inference::Claude,
            lean: Lean::Local,
        };
        let text = serde_json::to_string(&b).unwrap();
        assert_eq!(text, r#"{"inference":"claude","lean":"local"}"#);
        assert!(!b.account());
        assert_eq!(
            serde_json::from_str::<Backends>("{}").unwrap(),
            Backends::default()
        );
        assert!(Backends::default().account());
        assert!(Backends {
            lean: Lean::Functorial,
            ..b
        }
        .account());
    }

    #[test]
    fn added_agents_keep_the_saved_choice_small_and_readable() {
        let b: Backends = serde_json::from_str(r#"{"inference":"my-llm","lean":"local"}"#).unwrap();
        assert_eq!(b.inference, Inference::Custom(intern("my-llm")));
        assert_eq!(
            serde_json::to_string(&b).unwrap(),
            r#"{"inference":"my-llm","lean":"local"}"#
        );
        for (typed, agent) in [("endo", "Endo"), ("Claude", "Claude Code"), ("x1", "x1")] {
            assert_eq!(
                Inference::try_from(typed.to_owned()).unwrap().agent(),
                agent
            );
        }
        assert!(Inference::try_from("a b".to_owned()).is_err());
        let ok = br#"{"my-llm":{"command":["llm","-m","x"]}}"#;
        assert_eq!(parse_programs(ok).unwrap()["my-llm"].window, 128_000);
        for bad in [
            r#"{"claude":{"command":["x"]}}"#,
            r#"{"endo":{"command":["x"]}}"#,
            r#"{"Big":{"command":["x"]}}"#,
            r#"{"x":{"command":[]}}"#,
            r#"{"x":{"command":["x"],"shell":true}}"#,
        ] {
            assert!(parse_programs(bad.as_bytes()).is_err(), "{bad}");
        }
    }
}
