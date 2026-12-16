// @arch module core: The order of every write to the history and the spec file, proved atomic
//! What to write, in what order, and how to recover, with no I/O.
//! `proofs/` translates this file to Lean with Aeneas and proves that stopping
//! after any step leaves either the old state or the new one. `project.rs`
//! performs the steps. Keep this file free of dependencies, and run
//! `proofs/check` after changing it.

/// A change to the project.
#[derive(Clone, Copy)]
pub enum Op {
    /// Add a revision under a base and move the head to it.
    Record,
    /// Add a revision under a base. The head stays.
    Branch,
    /// Replace the document in the head revision.
    Amend,
    /// Move the head to an existing revision.
    Checkout,
    /// Add the spec file as a revision, move the head to it and mark it exported.
    Import,
    /// Write the document to the spec file and mark it exported.
    Export,
    /// Recovery: the file was replaced, so mark the staged document exported.
    Finish,
    /// Recovery: the file was not replaced, so forget the staged document.
    Abandon,
}

/// One write. Each is atomic by itself: SQLite and the file system see to that.
#[derive(Clone, Copy)]
pub enum Step {
    /// Open a transaction, unless one is open.
    Begin,
    Commit,
    /// Insert the document as a new revision and make it the target.
    Insert,
    /// Make the target the preferred child of its parent.
    Prefer,
    /// Move the head to the target.
    MoveHead,
    /// Replace the document in the target revision.
    Rewrite,
    /// Remember the document that is about to replace the spec file.
    Stage,
    /// Replace the spec file by renaming a complete file over it.
    Replace,
    /// The staged document is now the exported one. Nothing stays staged.
    Settle,
    /// Nothing stays staged.
    Unstage,
    /// The document is now the exported one.
    Adopt,
    /// There is nothing left to do.
    Done,
}

// @arch node: The nth write of an operation
pub fn step(op: Op, n: u32) -> Step {
    match op {
        Op::Record => match n {
            0 => Step::Begin,
            1 => Step::Insert,
            2 => Step::Prefer,
            3 => Step::MoveHead,
            4 => Step::Commit,
            _ => Step::Done,
        },
        Op::Branch => match n {
            0 => Step::Begin,
            1 => Step::Insert,
            2 => Step::Commit,
            _ => Step::Done,
        },
        Op::Amend => match n {
            0 => Step::Begin,
            1 => Step::Rewrite,
            2 => Step::Commit,
            _ => Step::Done,
        },
        Op::Checkout => match n {
            0 => Step::Begin,
            1 => Step::Prefer,
            2 => Step::MoveHead,
            3 => Step::Commit,
            _ => Step::Done,
        },
        Op::Import => match n {
            0 => Step::Begin,
            1 => Step::Insert,
            2 => Step::Prefer,
            3 => Step::MoveHead,
            4 => Step::Adopt,
            5 => Step::Unstage,
            6 => Step::Commit,
            _ => Step::Done,
        },
        Op::Export => match n {
            0 => Step::Begin,
            1 => Step::Stage,
            2 => Step::Commit,
            3 => Step::Replace,
            4 => Step::Begin,
            5 => Step::Settle,
            6 => Step::Commit,
            _ => Step::Done,
        },
        Op::Finish => match n {
            0 => Step::Begin,
            1 => Step::Settle,
            2 => Step::Commit,
            _ => Step::Done,
        },
        Op::Abandon => match n {
            0 => Step::Begin,
            1 => Step::Unstage,
            2 => Step::Commit,
            _ => Step::Done,
        },
    }
}

/// What opening a project finds.
#[derive(Clone, Copy)]
pub struct Found {
    /// The spec file holds the document last marked exported.
    pub exported: bool,
    /// A document is staged: an export did not finish.
    pub staged: bool,
    /// The spec file holds the staged document.
    pub replaced: bool,
}

// @arch node: Finish or forget an interrupted save, or take in an outside edit
/// How to bring the history and the spec file back into agreement.
/// `None` means they already agree.
pub fn recover(f: Found) -> Option<Op> {
    if f.staged && f.replaced {
        Some(Op::Finish)
    } else if f.exported {
        if f.staged {
            Some(Op::Abandon)
        } else {
            None
        }
    } else {
        Some(Op::Import)
    }
}
