//! One private SQLite workspace per editor session. A revision has one parent
//! and any number of children. Moving the head never deletes a branch.
use super::*;
use rusqlite::{params, Connection, OptionalExtension};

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
        // Preserve the most recent diagnostics when the transcript grows.
        let text = self.logs.join("\n");
        text[text.ceil_char_boundary(text.len().saturating_sub(16384))..].to_owned()
    }
}

pub(super) struct Project {
    db: Connection,
    _workspace: tempfile::TempDir,
    pub head: i64,
}

impl Project {
    pub fn new(path: &Path, initial: &Snapshot) -> Result<Self> {
        let workspace = tempfile::Builder::new().prefix("endo-project-").tempdir()?;
        let db = Connection::open(workspace.path().join("project.sqlite"))?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON;
            CREATE TABLE revision(id INTEGER PRIMARY KEY,parent INTEGER REFERENCES revision,
                label TEXT NOT NULL,state BLOB NOT NULL,preferred INTEGER REFERENCES revision);
            CREATE INDEX children ON revision(parent);
            CREATE TABLE project(path TEXT NOT NULL,head INTEGER REFERENCES revision);",
        )?;
        db.execute(
            "INSERT INTO project(path) VALUES(?)",
            [path.to_string_lossy()],
        )?;
        let mut project = Self {
            db,
            _workspace: workspace,
            head: 0,
        };
        project.record(0, "Opened", initial, true)?;
        Ok(project)
    }
    pub fn record(
        &mut self,
        base: i64,
        label: &str,
        state: &Snapshot,
        follow: bool,
    ) -> Result<i64> {
        let tx = self.db.transaction()?;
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
        let query = if redo {
            "SELECT COALESCE(preferred,(SELECT max(id) FROM revision WHERE parent=?1)) FROM revision WHERE id=?1"
        } else {
            "SELECT parent FROM revision WHERE id=?1"
        };
        Ok(self.db.query_row(query, [self.head], |r| r.get(0))?)
    }
    pub fn checkout(&mut self, id: i64) -> Result<Snapshot> {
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
