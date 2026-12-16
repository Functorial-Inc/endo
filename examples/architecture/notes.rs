//! The `// @arch` annotations: what they say, and whether the code still agrees.
//! AGENTS.md describes the grammar for the people and agents who write them.
use crate::source::Source;
use std::collections::{BTreeMap, BTreeSet};

pub const LAYERS: [(&str, &str); 6] = [
    ("entry", "Parses the command line and picks a mode"),
    ("ui", "Draws the terminal and turns keys into actions"),
    (
        "core",
        "Decides what happens: turns, specs, revisions, limits",
    ),
    ("remote", "Talks to a network service"),
    (
        "local",
        "Touches this machine: files, processes, the ledger",
    ),
    ("service", "Runs as a separate program behind the gateway"),
];

pub struct Module {
    pub name: String,
    pub layer: String,
    pub role: String,
}

pub struct External {
    pub name: String,
    pub about: String,
}

pub struct Io {
    pub symbol: usize,
    pub external: String,
    pub what: String,
}

pub enum Step {
    /// From, to, message, and whether it is a reply.
    Message(String, String, String, bool),
    /// `loop`, `opt`, `alt`, `else` or `end`, with its condition.
    Block(String, String),
    Note(String, String),
}

/// A sequence diagram's steps, or a state machine's transitions, in order.
pub struct Flow {
    pub title: String,
    pub steps: Vec<(u32, Step, usize)>,
}

#[derive(Default)]
pub struct Notes {
    pub modules: Vec<Module>,
    pub externals: BTreeMap<String, External>,
    /// Functions and types worth a place in a diagram, with their purpose.
    pub nodes: BTreeMap<usize, String>,
    pub io: Vec<Io>,
    pub sequences: BTreeMap<String, Flow>,
    pub states: BTreeMap<String, Flow>,
    /// Edges the scanner cannot see, such as a callback or a spawned executable.
    pub calls: BTreeSet<(usize, usize)>,
    pub errors: Vec<String>,
}

fn slug(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// `A -> B: text` or `A --> B: text`.
fn arrow(s: &str) -> Option<(String, String, String, bool)> {
    let (ends, text) = s.split_once(": ")?;
    let (from, to, reply) = match ends.split_once(" --> ") {
        Some((a, b)) => (a, b, true),
        None => {
            let (a, b) = ends.split_once(" -> ")?;
            (a, b, false)
        }
    };
    let part = |s: &str| !s.is_empty() && !s.contains(char::is_whitespace);
    (part(from) && part(to) && !text.trim().is_empty())
        .then(|| (from.into(), to.into(), text.trim().into(), reply))
}

pub fn top(module: &str) -> &str {
    module.split("::").next().unwrap()
}

impl Notes {
    pub fn read(src: &Source) -> Self {
        let mut n = Self::default();
        let mut late = Vec::new();
        for (file, f) in src.files.iter().enumerate() {
            let before = n.modules.len();
            for c in &f.comments {
                let at = format!("{}:{}", f.path, c.line);
                let owner = src.owner(file, c.next);
                if let Err(e) = n.one(src, &f.module, &c.text, owner, &at, &mut late) {
                    n.errors.push(format!("{at}: {e}"));
                }
            }
            if n.modules.len() != before + 1 {
                n.errors.push(format!(
                    "{}:1: expected one `// @arch module LAYER: ROLE`, found {}",
                    f.path,
                    n.modules.len() - before
                ));
            }
        }
        n.finish(src, late);
        n
    }

    fn one(
        &mut self,
        src: &Source,
        module: &str,
        text: &str,
        owner: Option<usize>,
        at: &str,
        late: &mut Vec<(String, usize, String)>,
    ) -> Result<(), String> {
        let (head, body) = text
            .split_once(": ")
            .ok_or("expected `// @arch TAG: TEXT`")?;
        let body = body.trim();
        let words: Vec<&str> = head.split_whitespace().collect();
        let owner = owner.ok_or("no Rust item follows this annotation");
        match words.as_slice() {
            ["module", layer] => {
                if !LAYERS.iter().any(|(l, _)| l == layer) {
                    let all: Vec<_> = LAYERS.iter().map(|l| l.0).collect();
                    return Err(format!("unknown layer {layer}. Use {}", all.join(", ")));
                }
                self.modules.push(Module {
                    name: module.into(),
                    layer: (*layer).into(),
                    role: body.into(),
                });
            }
            ["external", id] if slug(id) => {
                let (name, about) = body
                    .split_once(" · ")
                    .ok_or("expected `external ID: NAME · WHAT IT IS`")?;
                let new = External {
                    name: name.into(),
                    about: about.into(),
                };
                if src.file_of(id).is_some() {
                    return Err(format!("{id} is already a module"));
                }
                if self.externals.insert((*id).into(), new).is_some() {
                    return Err(format!("external {id} is defined twice"));
                }
            }
            ["node"] => {
                if self.nodes.insert(owner?, body.into()).is_some() {
                    return Err("this item already has a node annotation".into());
                }
            }
            ["io", id] => self.io.push(Io {
                symbol: owner?,
                external: (*id).into(),
                what: body.into(),
            }),
            ["calls"] => late.push((at.into(), owner?, body.into())),
            ["sequence", id] | ["states", id] if slug(id) => {
                let map = if words[0] == "sequence" {
                    &mut self.sequences
                } else {
                    &mut self.states
                };
                let flow = map.entry((*id).into()).or_insert_with(|| Flow {
                    title: String::new(),
                    steps: Vec::new(),
                });
                if !flow.title.is_empty() {
                    return Err(format!("{} {id} is titled twice", words[0]));
                }
                flow.title = body.into();
            }
            ["step", id, order] => {
                let order = order.parse().map_err(|_| "expected a step number")?;
                let owner = owner?;
                let step = match body.split_once(' ').unwrap_or((body, "")) {
                    (b @ ("loop" | "opt" | "alt" | "else"), why) if !why.is_empty() => {
                        Step::Block(b.into(), why.into())
                    }
                    ("end", "") => Step::Block("end".into(), String::new()),
                    ("note", rest) => {
                        let (who, text) =
                            rest.split_once(": ").ok_or("expected `note WHO: TEXT`")?;
                        Step::Note(who.into(), text.into())
                    }
                    _ => {
                        let (a, b, text, reply) =
                            arrow(body).ok_or("expected `A -> B: TEXT` or `A --> B: TEXT`")?;
                        // Keep a step next to the code that does it.
                        let here =
                            |who: &str| module == who || module.starts_with(&format!("{who}::"));
                        if !here(&a) && !here(&b) {
                            return Err(format!(
                                "neither {a} nor {b} is this module ({module}). Move the step to the code that does it"
                            ));
                        }
                        Step::Message(a, b, text, reply)
                    }
                };
                self.flow(false, id).steps.push((order, step, owner));
            }
            ["state", id] => {
                let (a, b, text, _) = arrow(body).ok_or("expected `A -> B: EVENT`")?;
                let owner = owner?;
                let flow = self.flow(true, id);
                let order = flow.steps.len() as u32;
                flow.steps
                    .push((order, Step::Message(a, b, text, false), owner));
            }
            _ => return Err(format!("unknown annotation `{head}`. AGENTS.md lists them")),
        }
        Ok(())
    }

    fn flow(&mut self, states: bool, id: &str) -> &mut Flow {
        let map = if states {
            &mut self.states
        } else {
            &mut self.sequences
        };
        map.entry(id.into()).or_insert_with(|| Flow {
            title: String::new(),
            steps: Vec::new(),
        })
    }

    /// The checks that need every annotation.
    fn finish(&mut self, src: &Source, late: Vec<(String, usize, String)>) {
        let mut errors = std::mem::take(&mut self.errors);
        let place = |i: usize| {
            let s = &src.symbols[i];
            format!("{}:{}: {}", src.files[s.file].path, s.line, s.path)
        };
        for (at, owner, body) in late {
            let names = body.split_once(" · ").map_or(body.as_str(), |(n, _)| n);
            for name in names.split(", ") {
                match src.lookup(name) {
                    None => errors.push(format!("{at}: no unique item called {name}")),
                    Some(to) if !src.mentions(owner, &src.symbols[to].name) => {
                        errors.push(format!(
                            "{at}: {} no longer mentions {name}",
                            src.symbols[owner].path
                        ));
                    }
                    Some(to) => {
                        self.calls.insert((owner, to));
                    }
                }
            }
        }
        let mut busy = BTreeSet::new();
        for io in &self.io {
            busy.insert(io.symbol);
            if !self.externals.contains_key(&io.external) {
                errors.push(format!(
                    "{} uses undefined external {}",
                    place(io.symbol),
                    io.external
                ));
            }
        }
        for (id, e) in &self.externals {
            let used =
                self.io.iter().any(|io| io.external == *id)
                    || self.sequences.values().flat_map(|f| &f.steps).any(
                        |(_, s, _)| matches!(s, Step::Message(a, b, ..) if a == id || b == id),
                    );
            if !used {
                errors.push(format!("external {id} ({}) is never used", e.name));
            }
        }
        for (kind, flows) in [
            ("sequence", &mut self.sequences),
            ("states", &mut self.states),
        ] {
            for (id, flow) in flows {
                if flow.title.is_empty() {
                    errors.push(format!("{kind} {id} has no `// @arch {kind} {id}: TITLE`"));
                }
                if flow.steps.is_empty() {
                    errors.push(format!("{kind} {id} has no steps"));
                }
                flow.steps.sort_by_key(|(n, ..)| *n);
                for w in flow.steps.windows(2).filter(|w| w[0].0 == w[1].0) {
                    errors.push(format!("{} repeats {id} step {}", place(w[1].2), w[1].0));
                }
                let mut open = Vec::new();
                for (n, step, owner) in &flow.steps {
                    busy.insert(*owner);
                    let mut check = |who: &str| {
                        if kind == "sequence"
                            && src.file_of(who).is_none()
                            && !self.externals.contains_key(who)
                        {
                            errors.push(format!(
                                "{} step {id} {n}: {who} is not a module or external",
                                place(*owner)
                            ));
                        }
                    };
                    match step {
                        Step::Message(a, b, ..) => {
                            check(a);
                            check(b);
                        }
                        Step::Note(who, _) => check(who),
                        Step::Block(b, _) => {
                            let fine = match b.as_str() {
                                "end" => open.pop().is_some(),
                                "else" => open.last().is_some_and(|o| *o == "alt"),
                                b => {
                                    open.push(b);
                                    true
                                }
                            };
                            if !fine {
                                errors.push(format!("{id} step {n}: `{b}` closes nothing"));
                            }
                        }
                    }
                }
                if !open.is_empty() {
                    errors.push(format!("{id}: {} is never ended", open.join(", ")));
                }
            }
        }
        for i in busy {
            if !self.nodes.contains_key(&i) {
                errors.push(format!("{} needs `// @arch node: PURPOSE`", place(i)));
            }
        }
        for i in 0..src.symbols.len() {
            if let Some(what) = src.boundary(i) {
                if !self.io.iter().any(|io| io.symbol == i) {
                    errors.push(format!(
                        "{} uses {what}. Add `// @arch io EXTERNAL: WHAT`",
                        place(i)
                    ));
                }
            }
        }
        errors.sort();
        self.errors = errors;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Notes {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/a.rs"), text).unwrap();
        Notes::read(&Source::load(dir.path(), &["src/a.rs".into()]).unwrap())
    }

    #[test]
    fn accepts_a_complete_file() {
        let n = read(
            "// @arch module local: Files\n// @arch external disk: Disk · Where files live\n\
             // @arch sequence save: Save\n// @arch node: Save it\n// @arch io disk: Writes it\n\
             fn save() {\n// @arch step save 10: a -> disk: write\nstd::fs::write(p, q);\n}",
        );
        assert_eq!(n.errors, Vec::<String>::new());
        assert_eq!((n.nodes.len(), n.io.len()), (1, 1));
        assert_eq!(n.sequences["save"].steps.len(), 1);
    }

    #[test]
    fn reports_drift() {
        let has = |text: &str, want: &str| {
            let n = read(text);
            assert!(
                n.errors.iter().any(|e| e.contains(want)),
                "{want}: {:?}",
                n.errors
            );
        };
        let m = "// @arch module local: Files\n";
        has("fn a() {}", "expected one `// @arch module");
        has(
            &format!("{m}fn a() {{ Command::new(x) }}"),
            "uses Command::new",
        );
        has(
            &format!("{m}// @arch oops: x\nfn a() {{}}"),
            "unknown annotation",
        );
        has(
            &format!("{m}// @arch calls: b\nfn a() {{}}\nfn b() {{}}"),
            "no longer mentions",
        );
        has(
            &format!("{m}// @arch calls: gone\nfn a() {{}}"),
            "no unique item",
        );
        has(
            &format!("{m}// @arch node: A\n// @arch io web: x\nfn a() {{}}"),
            "undefined external",
        );
        has(
            &format!("{m}// @arch step s 1: b -> c: x\nfn a() {{}}"),
            "neither b nor c",
        );
        has(
            &format!("{m}// @arch step s 1: loop x\nfn a() {{}}"),
            "never ended",
        );
    }
}
