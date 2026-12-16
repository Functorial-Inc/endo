// @arch module local: Every revision of a spec, in a private SQLite database
//! One private SQLite workspace per specification path. A revision has one parent
//! and any number of children. Moving the head never deletes a branch.
use super::commit::{self, Found, Op, Step};
use super::*;
use rusqlite::{params, Connection, OptionalExtension};

// @arch node: The whole editor state at one revision
#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Snapshot {
    pub doc: Document,
    pub logs: Vec<String>,
    pub checked: Option<bool>,
    pub sample: Option<(Document, Outcome)>,
    pub edits: usize,
    pub folds: usize,
    pub cursor: [usize; 2],
    pub focus: usize,
}

impl Snapshot {
    pub fn context(&self) -> String {
        Self::recent(&self.logs)
    }
    pub fn recent(logs: &[String]) -> String {
        // Preserve the most recent diagnostics when the transcript grows.
        let text = logs.join("\n");
        text[text.ceil_char_boundary(text.len().saturating_sub(16384))..].to_owned()
    }
}

/// Revisions from before links were stored get them here, from their own text.
fn load(data: &[u8]) -> Result<Snapshot> {
    let mut s: Snapshot = serde_json::from_slice(data)?;
    s.doc.sync();
    Ok(s)
}

fn same(stored: &[u8], doc: &Document) -> bool {
    Document::parse(stored).is_ok_and(|mut old| {
        let mut doc = doc.clone();
        old.sync();
        doc.sync();
        old == doc
    })
}

// @arch node: A revision tree and its head
// @arch external projects: Project database · One SQLite file per spec path in ~/.endo/projects
pub(super) struct Project {
    db: Connection,
    pub head: i64,
    /// Stop before this step, as a crash would.
    #[cfg(test)]
    crash: Option<u32>,
}

/// What an operation writes. Each uses only the parts its steps need.
#[derive(Default)]
struct Change<'a> {
    label: &'a str,
    /// The content of a revision.
    state: Vec<u8>,
    /// The content of the spec file.
    doc: Vec<u8>,
    base: Option<i64>,
    target: i64,
    file: Option<(&'a Document, &'a Path)>,
}

impl Project {
    fn directory() -> Result<PathBuf> {
        Ok(match std::env::var_os("ENDO_PROJECTS_DIR") {
            Some(root) => PathBuf::from(root),
            None => std::env::home_dir()
                .context("no home directory")?
                .join(".endo/projects"),
        })
    }
    // @arch node: List recently edited paths without checking out any revisions
    // @arch io projects: Reads path metadata from private SQLite histories in modification order
    pub fn recent() -> Result<Vec<PathBuf>> {
        Self::recent_in(&Self::directory()?)
    }
    // @arch node: Ignore unrelated or unreadable databases in the history folder
    // @arch io projects: Opens existing histories read-only
    fn recent_in(dir: &Path) -> Result<Vec<PathBuf>> {
        let mut paths = vec![];
        for entry in std::fs::read_dir(dir)?.flatten() {
            let file = entry.path();
            if file.extension().is_none_or(|ext| ext != "sqlite")
                || !entry.file_type().is_ok_and(|t| t.is_file())
            {
                continue;
            }
            let Ok(db) =
                Connection::open_with_flags(&file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            else {
                continue;
            };
            let Ok(path) = db.query_row("SELECT path FROM project WHERE id=1", [], |row| {
                row.get::<_, String>(0)
            }) else {
                continue;
            };
            let path = PathBuf::from(path);
            if path.is_absolute() && file == Self::database(dir, &path) {
                paths.push((
                    std::cmp::Reverse(entry.metadata().and_then(|m| m.modified()).ok()),
                    path,
                ));
            }
        }
        paths.sort();
        Ok(paths.into_iter().map(|(_, p)| p).collect())
    }
    fn database(dir: &Path, path: &Path) -> PathBuf {
        use sha2::{Digest, Sha256};
        let key = Sha256::digest(path.as_os_str().as_encoded_bytes());
        dir.join(format!("{key:x}.sqlite"))
    }
    // @arch node: Find the database for a path
    // @arch sequence history: Revisions: open, edit, undo and save
    pub fn open(path: &Path, initial: &Snapshot) -> Result<Self> {
        Self::open_in(&Self::directory()?, path, initial)
    }
    // @arch node: Create the private folder and file, and open them
    // @arch io projects: Opens the database, mode 0600
    fn open_in(dir: &Path, path: &Path, initial: &Snapshot) -> Result<Self> {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        let mut options = std::fs::OpenOptions::new();
        options.create(true).write(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
            builder.mode(0o700);
            options.mode(0o600);
        }
        builder.create(dir)?;
        let path = std::path::absolute(path)?;
        let path = if path.exists() {
            path.canonicalize()?
        } else {
            let parent = path
                .ancestors()
                .find(|p| p.exists())
                .context("missing project root")?;
            parent.canonicalize()?.join(path.strip_prefix(parent)?)
        };
        let file = Self::database(dir, &path);
        options.open(&file)?;
        Self::init(Connection::open(file)?, &path, initial)
    }
    #[cfg(test)]
    pub fn new(path: &Path, initial: &Snapshot) -> Result<Self> {
        Self::init(Connection::open_in_memory()?, path, initial)
    }
    // @arch node: Resume the head, or record an edit made outside Endo
    // @arch io projects: Creates the schema and compares the last exported document
    fn init(db: Connection, path: &Path, initial: &Snapshot) -> Result<Self> {
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        db.execute_batch("PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS revision(id INTEGER PRIMARY KEY,parent INTEGER REFERENCES revision,
                label TEXT NOT NULL,state BLOB NOT NULL,preferred INTEGER REFERENCES revision);
            CREATE INDEX IF NOT EXISTS children ON revision(parent);
            CREATE TABLE IF NOT EXISTS project(id INTEGER PRIMARY KEY CHECK(id=1),path TEXT NOT NULL,head INTEGER REFERENCES revision,disk BLOB NOT NULL);
            CREATE TABLE IF NOT EXISTS staged(id INTEGER PRIMARY KEY CHECK(id=1),doc BLOB NOT NULL);")?;
        let mut p = Self {
            db,
            head: 0,
            #[cfg(test)]
            crash: None,
        };
        // Hold the write lock from this look at the project until the repair commits.
        p.db.execute_batch("BEGIN IMMEDIATE")?;
        let result = p.agree(path, initial);
        p.close(result)?;
        Ok(p)
    }

    // @arch node: Bring the history and the spec file back into agreement
    fn agree(&mut self, path: &Path, initial: &Snapshot) -> Result<()> {
        // @arch step history 20: spec::project -> projects: compare the file with the last export
        // @arch step history 22: note projects: An interrupted save is finished or forgotten
        // @arch step history 25: note projects: A file changed outside Endo becomes a new revision
        let row: Option<(i64, Vec<u8>)> = self
            .db
            .query_row("SELECT head,disk FROM project WHERE id=1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        let staged = self.staged()?;
        // Compare documents, not bytes. A file that only gained derived links
        // was not edited, and must not displace an unexported revision.
        let found = Found {
            exported: row.as_ref().is_some_and(|(_, d)| same(d, &initial.doc)),
            staged: staged.is_some(),
            replaced: staged.is_some_and(|d| same(&d, &initial.doc)),
        };
        let base = row.map(|(id, _)| id);
        self.head = base.unwrap_or_default();
        let Some(op) = commit::recover(found) else {
            return Ok(());
        };
        if base.is_none() {
            self.db.execute(
                "INSERT INTO project(id,path,head,disk) VALUES(1,?,NULL,x'')",
                [path.to_string_lossy()],
            )?;
        }
        let id = self.perform(
            op,
            Change {
                label: if base.is_some() {
                    "External edit"
                } else {
                    "Opened"
                },
                state: serde_json::to_vec(initial)?,
                doc: serde_json::to_vec(&initial.doc)?,
                base,
                ..Change::default()
            },
        )?;
        if matches!(op, Op::Import) {
            self.head = id;
        }
        Ok(())
    }

    fn staged(&self) -> Result<Option<Vec<u8>>> {
        Ok(self
            .db
            .query_row("SELECT doc FROM staged", [], |r| r.get(0))
            .optional()?)
    }

    /// Commit an open transaction if all went well, and roll it back otherwise.
    fn close<T>(&self, result: Result<T>) -> Result<T> {
        if !self.db.is_autocommit() {
            let end = if result.is_ok() { "COMMIT" } else { "ROLLBACK" };
            let closed = self.db.execute_batch(end);
            if result.is_ok() {
                closed?;
            }
        }
        result
    }

    // @arch node: Run one operation, and roll it back if a step fails
    /// `proofs/SpecCommit/Atomic.lean` assumes that each arm does what `exec` says there.
    /// Returns the revision the operation worked on.
    fn perform(&mut self, op: Op, c: Change) -> Result<i64> {
        let result = self.steps(op, c);
        self.close(result)
    }

    // @arch node: Carry out the steps of an operation, in the order that is proved atomic
    // @arch io projects: Every write to the history
    fn steps(&mut self, op: Op, c: Change) -> Result<i64> {
        let db = &self.db;
        let mut target = c.target;
        for n in 0.. {
            let step = commit::step(op, n);
            #[cfg(test)]
            ensure!(self.crash != Some(n), "crashed");
            match step {
                Step::Begin => {
                    if db.is_autocommit() {
                        db.execute_batch("BEGIN IMMEDIATE")?;
                    }
                }
                Step::Commit => db.execute_batch("COMMIT")?,
                Step::Insert => {
                    // @arch step generate 150: spec::project -> projects: INSERT the revision
                    db.execute(
                        "INSERT INTO revision(parent,label,state) VALUES(?,?,?)",
                        params![c.base, c.label, c.state],
                    )?;
                    target = db.last_insert_rowid();
                }
                Step::Prefer => {
                    db.execute(
                        "UPDATE revision SET preferred=?1
                         WHERE id=(SELECT parent FROM revision WHERE id=?1)",
                        [target],
                    )?;
                }
                Step::MoveHead => {
                    db.execute("UPDATE project SET head=?", [target])?;
                }
                Step::Rewrite => {
                    let changed = db.execute(
                        "UPDATE revision SET state=?1,label=?2 WHERE id=?3 AND parent IS NOT NULL
                         AND NOT EXISTS(SELECT 1 FROM revision WHERE parent=?3)",
                        params![c.state, c.label, target],
                    )?;
                    ensure!(changed == 1, "cannot change a branch point");
                }
                Step::Stage => {
                    // @arch step history 107: spec::project -> projects: note the document about to be written
                    db.execute("INSERT OR REPLACE INTO staged VALUES(1,?)", [&c.doc])?;
                }
                Step::Replace => {
                    let (doc, path) = c.file.context("missing spec path")?;
                    doc.save(path)?;
                }
                Step::Settle => {
                    // @arch step history 120: spec::project -> projects: note that it was written
                    db.execute(
                        "UPDATE project SET disk=COALESCE((SELECT doc FROM staged),disk)",
                        [],
                    )?;
                    db.execute("DELETE FROM staged", [])?;
                }
                Step::Unstage => {
                    db.execute("DELETE FROM staged", [])?;
                }
                Step::Adopt => {
                    db.execute("UPDATE project SET disk=?", [&c.doc])?;
                }
                Step::Done => break,
            }
        }
        Ok(target)
    }

    // @arch node: Save the document to the spec file and note that it was saved
    // @arch io worktree: Replaces the spec JSON
    pub fn export(&mut self, doc: &Document, path: &Path) -> Result<()> {
        // The proof needs a project with nothing staged. An earlier save in this
        // session may have failed between its two transactions.
        if let Some(staged) = self.staged()? {
            let replaced = std::fs::read(path)
                .ok()
                .and_then(|data| Document::parse(&data).ok())
                .is_some_and(|file| same(&staged, &file));
            let op = if replaced { Op::Finish } else { Op::Abandon };
            self.perform(op, Change::default())?;
        }
        self.perform(
            Op::Export,
            Change {
                doc: serde_json::to_vec(doc)?,
                file: Some((doc, path)),
                ..Change::default()
            },
        )?;
        Ok(())
    }

    // @arch node: Add a child revision, and perhaps move the head to it
    pub fn record(
        &mut self,
        base: i64,
        label: &str,
        state: &Snapshot,
        follow: bool,
    ) -> Result<i64> {
        let id = self.perform(
            if follow { Op::Record } else { Op::Branch },
            Change {
                label,
                state: serde_json::to_vec(state)?,
                base: (base != 0).then_some(base),
                ..Change::default()
            },
        )?;
        if follow {
            self.head = id
        }
        Ok(id)
    }
    // @arch node: Fold a burst of typing into one revision
    pub fn amend_typing(&mut self, label: &str, state: &Snapshot) -> Result<()> {
        self.perform(
            Op::Amend,
            Change {
                label,
                state: serde_json::to_vec(state)?,
                target: self.head,
                ..Change::default()
            },
        )?;
        Ok(())
    }
    pub fn adjacent(&self, redo: bool) -> Result<Option<i64>> {
        self.neighbor(self.head, redo)
    }
    pub fn preview(&self, id: i64) -> Result<Snapshot> {
        let data: Vec<u8> =
            self.db
                .query_row("SELECT state FROM revision WHERE id=?", [id], |r| r.get(0))?;
        load(&data)
    }
    pub fn neighbor(&self, id: i64, redo: bool) -> Result<Option<i64>> {
        let query = if redo {
            "SELECT COALESCE(preferred,(SELECT max(id) FROM revision WHERE parent=?1)) FROM revision WHERE id=?1"
        } else {
            "SELECT parent FROM revision WHERE id=?1"
        };
        Ok(self.db.query_row(query, [id], |r| r.get(0))?)
    }
    // @arch node: Move the head. No branch is ever deleted
    // @arch io projects: Reads a revision
    pub fn checkout(&mut self, id: i64) -> Result<Snapshot> {
        // @arch step history 80: spec::project -> projects: move the head, and keep every branch
        let data: Vec<u8> = self
            .db
            .query_row("SELECT state FROM revision WHERE id=?", [id], |r| r.get(0))
            .optional()?
            .context("unknown revision")?;
        let state = load(&data)?;
        self.perform(
            Op::Checkout,
            Change {
                target: id,
                ..Change::default()
            },
        )?;
        self.head = id;
        Ok(state)
    }
    // @arch node: The revision tree as text
    // @arch io projects: Reads every revision label
    pub fn graph(&self) -> Result<Vec<(i64, String)>> {
        let mut q = self
            .db
            .prepare("SELECT id,parent,label FROM revision ORDER BY id")?;
        let mut children = std::collections::BTreeMap::<i64, Vec<(i64, String)>>::new();
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let parent: Option<i64> = row.get(1)?;
            children
                .entry(parent.unwrap_or(0))
                .or_default()
                .push((row.get(0)?, row.get(2)?));
        }
        // Keep linear stretches in a single column. Fork only at branch points.
        let mut view = Vec::new();
        let mut stack = vec![(0, String::new(), String::new())];
        while let Some((id, prefix, line)) = stack.pop() {
            if id != 0 {
                view.push((id, line))
            }
            let Some(nodes) = children.remove(&id) else {
                continue;
            };
            let fork = nodes.len() > 1;
            let end = nodes.len() - 1;
            for (i, (child, label)) in nodes.into_iter().enumerate().rev() {
                let edge = if !fork {
                    "│ "
                } else if i == end {
                    "╰─"
                } else {
                    "├─"
                };
                let mut next = prefix.clone();
                if fork && prefix.len() < 60 {
                    next.push_str(if i == end { "  " } else { "│ " })
                }
                let line = format!("{prefix}{edge}● {child:<4}  {label}");
                stack.push((child, next, line));
            }
        }
        Ok(view)
    }
}

#[test]
fn branches_keep_separate_context() {
    let a = Snapshot::default();
    let mut p = Project::new(Path::new("test"), &a).unwrap();
    let mut b = a.clone();
    b.doc.spec = "intent".into();
    b.doc.lean = "old".into();
    b.logs.push("old log".into());
    b.checked = Some(true);
    p.record(1, "old", &b, true).unwrap();
    let mut c = p.checkout(p.adjacent(false).unwrap().unwrap()).unwrap();
    assert!(
        c.doc.spec.is_empty()
            && c.doc.lean.is_empty()
            && c.context().is_empty()
            && c.checked.is_none()
    );
    c.logs.push("new log".into());
    p.record(1, "new", &c, true).unwrap();
    p.checkout(1).unwrap();
    assert_eq!(p.adjacent(true).unwrap(), Some(3));
    assert_eq!(p.checkout(3).unwrap().context(), "new log");
    assert_eq!(p.checkout(2).unwrap().context(), "old log");
    assert_eq!(p.graph().unwrap().len(), 3);
}

#[test]
fn reopen_preserves_drafts_exports_and_all_branches() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("doc.json");
    let a = Snapshot::default();
    let mut b = a.clone();
    b.doc.spec = "draft".into();
    b.logs.push("chat".repeat(6000));
    let open = |s: &Snapshot| Project::open_in(root.path(), &path, s);
    let mut p = open(&a)?;
    p.record(1, "draft", &b, true)?;
    p.record(1, "other", &a, false)?;
    drop(p);
    let mut p = open(&a)?;
    assert_eq!(p.head, 2);
    assert_eq!(p.checkout(p.head)?.logs, b.logs);
    assert_eq!(p.graph()?.len(), 3);
    p.export(&b.doc, &path)?;
    p.checkout(1)?;
    drop(p);
    assert_eq!(open(&b)?.head, 1);
    let mut p = open(&a)?;
    assert_eq!(p.head, 4);
    assert_eq!(p.checkout(2)?.logs, b.logs);
    Ok(())
}

#[test]
fn migrated_links_keep_the_unexported_head_and_reach_old_revisions() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("doc.json");
    // As 0.16.8 stored them: no version and no derived links.
    let old = |lean: &str| Snapshot {
        doc: Document {
            spec: "double it".into(),
            lean: lean.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let saved = old("def d := 2 -- @spec double");
    let mut p = Project::open_in(root.path(), &path, &saved)?;
    p.record(1, "draft", &old("def e := 2 -- @spec double"), true)?;
    drop(p);
    let mut synced = saved.clone();
    synced.doc.sync();
    assert!(synced.doc != saved.doc);
    let mut p = Project::open_in(root.path(), &path, &synced)?;
    assert_eq!((p.head, p.graph()?.len()), (2, 2));
    assert_eq!(p.preview(1)?.doc.bindings[0].declaration, "d");
    assert_eq!(p.checkout(2)?.doc.bindings[0].declaration, "e");
    Ok(())
}

/// The proof assumes that the steps do what it says. This stops the real code
/// before every step of every operation, and looks at the real database and file.
#[test]
fn stopping_at_any_step_leaves_the_old_state_or_the_new_one() -> Result<()> {
    type State = (Vec<(i64, Option<i64>, Option<i64>, Vec<u8>)>, i64, Vec<u8>);
    let state = |text: &str| {
        let mut s = Snapshot::default();
        s.doc.spec = text.into();
        s.doc.lean = format!("def d := 0 -- @spec {text}");
        s.doc.sync();
        s
    };
    let root = tempfile::tempdir()?;
    let mut case = 0;
    // Returns the state before, after a stop at `stop`, and after one more restart.
    let mut run = |op: &str, stop: Option<u32>| -> Result<[State; 3]> {
        case += 1;
        let dir = root.path().join(case.to_string());
        std::fs::create_dir(&dir)?;
        let path = dir.join("doc.json");
        let open = || -> Result<Project> {
            let mut s = Snapshot::default();
            if path.exists() {
                s.doc = Document::parse(&std::fs::read(&path)?)?;
            }
            Project::open_in(&dir, &path, &s)
        };
        let look = || -> Result<State> {
            let p = open()?;
            assert!(p.staged()?.is_none());
            let mut q =
                p.db.prepare("SELECT id,parent,preferred,state FROM revision ORDER BY id")?;
            let rows = q
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?;
            Ok((rows, p.head, std::fs::read(&path)?))
        };
        let mut p = open()?;
        p.record(1, "a", &state("first"), true)?;
        p.export(&state("first").doc, &path)?;
        p.record(p.head, "b", &state("second"), true)?;
        drop(p);
        let before = look()?;
        let mut p = open()?;
        p.crash = stop;
        let done = match op {
            "record" => p.record(3, "c", &state("third"), true).map(|_| ()),
            "branch" => p.record(2, "c", &state("third"), false).map(|_| ()),
            "amend" => p.amend_typing("c", &state("third")),
            "checkout" => p.checkout(2).map(|_| ()),
            _ => p.export(&state("second").doc, &path),
        };
        assert!(stop.is_some() || done.is_ok());
        drop(p);
        Ok([before, look()?, look()?])
    };
    for op in ["record", "branch", "amend", "checkout", "export"] {
        let [old, new, _] = run(op, None)?;
        assert!(old != new, "{op}");
        let mut seen = [false; 2];
        for n in 0..=7 {
            let [before, after, again] = run(op, Some(n))?;
            assert!(before == old && (after == old || after == new), "{op} {n}");
            assert!(after == again, "{op} {n}");
            seen[usize::from(after == new)] = true;
        }
        assert_eq!(seen, [true; 2], "{op}");
    }
    Ok(())
}

#[test]
fn a_failed_save_is_retried_and_an_outside_edit_survives_one() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("doc.json");
    let doc = |text: &str| {
        let mut d = Document {
            spec: text.into(),
            ..Default::default()
        };
        d.sync();
        d
    };
    let mut p = Project::open_in(root.path(), &path, &Snapshot::default())?;
    // Stopped after the rename, and then saved again without a restart.
    p.crash = Some(5);
    assert!(p.export(&doc("one"), &path).is_err());
    p.crash = None;
    p.export(&doc("two"), &path)?;
    assert!(p.staged()?.is_none());
    // Stopped before the rename, and then another program writes the file.
    p.crash = Some(3);
    assert!(p.export(&doc("three"), &path).is_err());
    drop(p);
    doc("outside").save(&path)?;
    let file = Snapshot {
        doc: doc("outside"),
        ..Default::default()
    };
    let p = Project::open_in(root.path(), &path, &file)?;
    assert_eq!(p.preview(p.head)?.doc.spec, "outside");
    assert!(p.staged()?.is_none() && p.graph()?[1].1.contains("External edit"));
    Ok(())
}

#[test]
fn recent_projects_include_unexported_drafts_without_mixing_heads() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let initial = Snapshot::default();
    for name in ["one", "two"] {
        let path = root.join(format!("{name}.spec.json"));
        let mut p = Project::open_in(&root, &path, &initial)?;
        let mut draft = initial.clone();
        draft.doc.spec = name.into();
        draft.logs.push(name.into());
        p.record(p.head, "edit", &draft, true)?;
        assert!(!path.exists());
    }
    std::fs::write(root.join("bad.sqlite"), "unrelated")?;
    let recent = Project::recent_in(&root)?;
    assert_eq!(recent.len(), 2);
    for path in recent {
        let mut p = Project::open_in(&root, &path, &initial)?;
        let draft = p.checkout(p.head)?;
        assert_eq!(path, root.join(format!("{}.spec.json", draft.doc.spec)));
        assert_eq!(draft.logs, vec![draft.doc.spec]);
    }
    Ok(())
}
