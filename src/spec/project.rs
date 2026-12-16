// @arch module local: Every revision of a spec, in a private SQLite database
//! One private SQLite workspace per specification path. A revision has one parent
//! and any number of children. Moving the head never deletes a branch.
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

// @arch node: A revision tree and its head
// @arch external projects: Project database · One SQLite file per spec path in ~/.endo/projects
pub(super) struct Project {
    db: Connection,
    pub head: i64,
}

impl Project {
    // @arch node: Find the database for a path
    // @arch sequence history: Revisions: open, edit, undo and save
    pub fn open(path: &Path, initial: &Snapshot) -> Result<Self> {
        let dir = match std::env::var_os("ENDO_PROJECTS_DIR") {
            Some(root) => PathBuf::from(root),
            None => std::env::home_dir()
                .context("no home directory")?
                .join(".endo/projects"),
        };
        Self::open_in(&dir, path, initial)
    }
    // @arch node: Create the private folder and file, and open them
    // @arch io projects: Opens the database, mode 0600
    fn open_in(dir: &Path, path: &Path, initial: &Snapshot) -> Result<Self> {
        use sha2::{Digest, Sha256};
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
        let key = Sha256::digest(path.as_os_str().as_encoded_bytes());
        let file = dir.join(format!("{key:x}.sqlite"));
        options.open(&file)?;
        Self::init(Connection::open(file)?, &path, initial)
    }
    #[cfg(test)]
    pub fn new(path: &Path, initial: &Snapshot) -> Result<Self> {
        Self::init(Connection::open_in_memory()?, path, initial)
    }
    // @arch node: Resume the head, or record an edit made outside Endo
    // @arch io projects: Creates the schema and compares the last exported document
    fn init(mut db: Connection, path: &Path, initial: &Snapshot) -> Result<Self> {
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        db.execute_batch("PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS revision(id INTEGER PRIMARY KEY,parent INTEGER REFERENCES revision,
                label TEXT NOT NULL,state BLOB NOT NULL,preferred INTEGER REFERENCES revision);
            CREATE INDEX IF NOT EXISTS children ON revision(parent);
            CREATE TABLE IF NOT EXISTS project(id INTEGER PRIMARY KEY CHECK(id=1),path TEXT NOT NULL,head INTEGER REFERENCES revision,disk BLOB NOT NULL);")?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let disk = serde_json::to_vec(&initial.doc)?;
        // @arch step history 20: spec::project -> projects: compare the file with the last export
        // @arch step history 25: note projects: A file changed outside Endo becomes a new revision
        let row: Option<(i64, Vec<u8>)> = tx
            .query_row("SELECT head,disk FROM project WHERE id=1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        let head = match row {
            Some((id, last)) if last == disk => id,
            other => {
                let parent = other.map(|(id, _)| id);
                let label = if parent.is_some() {
                    "External edit"
                } else {
                    "Opened"
                };
                tx.execute(
                    "INSERT INTO revision(parent,label,state) VALUES(?,?,?)",
                    params![parent, label, serde_json::to_vec(initial)?],
                )?;
                let id = tx.last_insert_rowid();
                tx.execute(
                    "UPDATE revision SET preferred=? WHERE id=?",
                    params![id, parent],
                )?;
                tx.execute(
                    "INSERT OR REPLACE INTO project VALUES(1,?,?,?)",
                    params![path.to_string_lossy(), id, disk],
                )?;
                id
            }
        };
        tx.commit()?;
        Ok(Self { db, head })
    }
    pub fn saved(&self, doc: &Document) -> Result<()> {
        self.db
            .execute("UPDATE project SET disk=?", [serde_json::to_vec(doc)?])?;
        Ok(())
    }
    // @arch node: Add a child revision, and perhaps move the head to it
    // @arch io projects: INSERT a revision
    pub fn record(
        &mut self,
        base: i64,
        label: &str,
        state: &Snapshot,
        follow: bool,
    ) -> Result<i64> {
        let tx = self.db.transaction()?;
        // @arch step generate 150: spec::project -> projects: INSERT the revision
        tx.execute(
            "INSERT INTO revision(parent,label,state) VALUES(NULLIF(?,0),?,?)",
            params![base, label, serde_json::to_vec(state)?],
        )?;
        let id = tx.last_insert_rowid();
        if follow {
            tx.execute(
                "UPDATE revision SET preferred=? WHERE id=?",
                params![id, base],
            )?;
            tx.execute("UPDATE project SET head=?", [id])?;
        }
        tx.commit()?;
        if follow {
            self.head = id
        }
        Ok(id)
    }
    // @arch node: Fold a burst of typing into one revision
    // @arch io projects: UPDATE a leaf revision
    pub fn amend_typing(&self, label: &str, state: &Snapshot) -> Result<()> {
        let changed = self.db.execute(
            "UPDATE revision SET state=?1,label=?2 WHERE id=?3 AND parent IS NOT NULL
             AND NOT EXISTS(SELECT 1 FROM revision WHERE parent=?3)",
            params![serde_json::to_vec(state)?, label, self.head],
        )?;
        ensure!(changed == 1, "cannot change a branch point");
        Ok(())
    }
    pub fn adjacent(&self, redo: bool) -> Result<Option<i64>> {
        self.neighbor(self.head, redo)
    }
    pub fn preview(&self, id: i64) -> Result<Snapshot> {
        let data: Vec<u8> =
            self.db
                .query_row("SELECT state FROM revision WHERE id=?", [id], |r| r.get(0))?;
        Ok(serde_json::from_slice(&data)?)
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
    // @arch io projects: Reads a revision and moves the head
    pub fn checkout(&mut self, id: i64) -> Result<Snapshot> {
        // @arch step history 80: spec::project -> projects: move the head, and keep every branch
        let tx = self.db.transaction()?;
        let data: Vec<u8> = tx
            .query_row("SELECT state FROM revision WHERE id=?", [id], |r| r.get(0))
            .optional()?
            .context("unknown revision")?;
        let state = serde_json::from_slice(&data)?;
        tx.execute(
            "UPDATE revision SET preferred=?1 WHERE id=(SELECT parent FROM revision WHERE id=?1)",
            [id],
        )?;
        tx.execute("UPDATE project SET head=?", [id])?;
        tx.commit()?;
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
    b.doc.save(&path)?;
    p.saved(&b.doc)?;
    p.checkout(1)?;
    drop(p);
    assert_eq!(open(&b)?.head, 1);
    let mut p = open(&a)?;
    assert_eq!(p.head, 4);
    assert_eq!(p.checkout(2)?.logs, b.logs);
    Ok(())
}
