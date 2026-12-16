import SpecCommit.Model
import Mathlib.Tactic.IntervalCases

/-!
# Every change to a spec is atomic

`Model.lean` is the Aeneas translation of `src/spec/commit.rs`, the code that orders
every write Endo makes to a project's history and spec file. This file says what each
write does, and proves that stopping after any number of them leaves the old state or
the new one once the project is opened again.

A document `D` is the intent, the Lean and the links together. A revision stores all
three in one value.

## Assumptions

`exec` and `crash` are the assumptions. They say that

* SQLite applies a committed transaction whole, and an uncommitted one not at all.
* Renaming a file over another replaces it whole.
* `project.rs` performs each step as `exec` describes, and stops at the first failure.
* Writes reach the disk in the order they were made.

Nothing below is assumed about the order of the steps. That comes from the Rust.
-/

open Aeneas Aeneas.Std Result

-- The case splits below share one list of definitions. Not every case needs all of it.
set_option linter.unusedSimpArgs false

namespace spec_commit

/-- What the SQLite database holds. -/
@[ext] structure Db (D : Type) where
  /-- The document in each revision. -/
  revision : Nat → Option D
  parent : Nat → Nat
  /-- The child that redo follows. -/
  preferred : Nat → Nat
  /-- The id the next revision gets. -/
  next : Nat
  head : Nat
  /-- The document last known to be in the spec file. -/
  exported : D
  /-- A document that is about to replace the spec file. -/
  staged : Option D

/-- Everything a write can touch. -/
@[ext] structure World (D : Type) where
  db : Db D
  /-- The spec file. -/
  file : D
  /-- The open transaction. Lost in a crash. -/
  txn : Option (Db D)
  /-- The revision the operation works on. Lost in a crash. -/
  target : Nat

/-- The arguments of an operation. -/
structure Input (D : Type) where
  doc : D
  base : Nat
  target : Nat

variable {D : Type}

/-- Change the open transaction, or the database itself if none is open. -/
def World.write (w : World D) (f : Db D → Db D) : World D :=
  match w.txn with
  | some t => { w with txn := some (f t) }
  | none => { w with db := f w.db }

/-- The database as the running operation sees it. -/
def World.seen (w : World D) : Db D := w.txn.getD w.db

/-- What each step does. -/
def exec (i : Input D) (w : World D) : Step → World D
  | .Begin => { w with txn := some w.seen }
  | .Commit => { w with db := w.seen, txn := none }
  | .Insert =>
    let id := w.seen.next
    { w.write (fun d => { d with
        revision := Function.update d.revision id (some i.doc)
        parent := Function.update d.parent id i.base
        next := id + 1 }) with target := id }
  | .Prefer => w.write fun d =>
      { d with preferred := Function.update d.preferred (d.parent w.target) w.target }
  | .MoveHead => w.write fun d => { d with head := w.target }
  | .Rewrite => w.write fun d =>
      { d with revision := Function.update d.revision w.target (some i.doc) }
  | .Stage => w.write fun d => { d with staged := some i.doc }
  | .Replace => { w with file := i.doc }
  | .Settle => w.write fun d => { d with exported := d.staged.getD d.exported, staged := none }
  | .Unstage => w.write fun d => { d with staged := none }
  | .Adopt => w.write fun d => { d with exported := i.doc }
  | .Done => w

/-- The process stops. The database and the file survive. -/
def crash (w : World D) : World D := { w with txn := none, target := 0 }

/-! ## The Rust code -/

/-- The steps of each operation, read off the Rust by `step_spec`. -/
def program : Op → List Step
  | .Record => [.Begin, .Insert, .Prefer, .MoveHead, .Commit]
  | .Branch => [.Begin, .Insert, .Commit]
  | .Amend => [.Begin, .Rewrite, .Commit]
  | .Checkout => [.Begin, .Prefer, .MoveHead, .Commit]
  | .Import => [.Begin, .Insert, .Prefer, .MoveHead, .Adopt, .Unstage, .Commit]
  | .Export => [.Begin, .Stage, .Commit, .Replace, .Begin, .Settle, .Commit]
  | .Finish => [.Begin, .Settle, .Commit]
  | .Abandon => [.Begin, .Unstage, .Commit]

/-- The Rust `step` never fails, and lists exactly `program`, then `Done` forever. -/
theorem step_spec (op : Op) (n : U32) :
    step op n = ok ((program op).getD n.val .Done) := by
  have key : ∀ m : U32, n.val = m.val → n = m := fun m h => UScalar.eq_of_val_eq h
  by_cases h : n.val < 7
  · have : n = 0#u32 ∨ n = 1#u32 ∨ n = 2#u32 ∨ n = 3#u32 ∨ n = 4#u32 ∨ n = 5#u32 ∨ n = 6#u32 := by
      have h' : n.val = 0 ∨ n.val = 1 ∨ n.val = 2 ∨ n.val = 3 ∨ n.val = 4 ∨ n.val = 5 ∨
        n.val = 6 := by omega
      rcases h' with h | h | h | h | h | h | h
      · exact .inl (key _ h)
      · exact .inr (.inl (key _ h))
      · exact .inr (.inr (.inl (key _ h)))
      · exact .inr (.inr (.inr (.inl (key _ h))))
      · exact .inr (.inr (.inr (.inr (.inl (key _ h)))))
      · exact .inr (.inr (.inr (.inr (.inr (.inl (key _ h))))))
      · exact .inr (.inr (.inr (.inr (.inr (.inr (key _ h))))))
    rcases this with rfl | rfl | rfl | rfl | rfl | rfl | rfl <;> cases op <;> rfl
  · have len : (program op).length ≤ n.val := by
      have : (program op).length ≤ 7 := by cases op <;> simp [program]
      omega
    rw [List.getD_eq_default _ _ len]
    unfold step
    cases op <;> simp only <;> split <;> first | rfl | exact absurd (by decide) h

/-- What the Rust `recover` decides. -/
def decide' (exported staged replaced : Bool) : Option Op :=
  if staged && replaced then some .Finish
  else if exported then (if staged then some .Abandon else none)
  else some .Import

/-- The Rust `recover` never fails, and computes `decide'`. -/
theorem recover_spec (f : Found) :
    recover f = ok (decide' f.exported f.staged f.replaced) := by
  obtain ⟨a, b, c⟩ := f
  cases a <;> cases b <;> cases c <;> rfl

/-! ## Running an operation -/

/-- The state after the first `k` steps. -/
def run (i : Input D) (op : Op) (k : Nat) (w : World D) : World D :=
  ((program op).take k).foldl (exec i) { w with target := i.target }

/-- The state after every step. -/
def complete (i : Input D) (op : Op) (w : World D) : World D :=
  crash (run i op (program op).length w)

variable [DecidableEq D]

/-- What `recover` says about the file and the database. -/
def verdict (w : World D) : Option Op :=
  decide' (w.file = w.db.exported) w.db.staged.isSome (w.db.staged = some w.file)

/-- The arguments that recovery gives its operation. -/
def World.input (w : World D) : Input D := ⟨w.file, w.db.head, w.db.head⟩

/-- Open the project: do what `recover` says. -/
def reopen (w : World D) : World D :=
  match verdict w with
  | none => crash w
  | some op => complete w.input op w

/-! ## The theorems -/

omit [DecidableEq D] in
/-- Stopping past the end is stopping at the end. -/
theorem run_end (i : Input D) (op : Op) (w : World D) {k : Nat} (h : 7 ≤ k) :
    crash (run i op k w) = complete i op w := by
  have : (program op).length ≤ 7 := by cases op <;> simp [program]
  simp [complete, run, List.take_of_length_le, show (program op).length ≤ k by omega]

omit [DecidableEq D] in
/-- Every change to the history alone is all or nothing, from any state and at any
point: nothing needs repair afterwards. -/
theorem history_atomic (i : Input D) (op : Op) (hop : op ≠ .Export) (w : World D)
    (rest : w.txn = none) (k : Nat) :
    crash (run i op k w) = crash w ∨ crash (run i op k w) = complete i op w := by
  by_cases h : 7 ≤ k
  · exact .inr (run_end i op w h)
  · obtain ⟨db, file, txn, target⟩ := w
    subst rest
    have : k < 7 := by omega
    interval_cases k <;> cases op <;>
      simp_all [run, complete, program, exec, crash, World.write, World.seen]

/-- Saving is all or nothing. Whatever step it stops after, the next open finds either
what it would have found without the save, or the finished save. `w.file` is
arbitrary, so this holds even if another program changed the file in the meantime. -/
theorem export_atomic (i : Input D) (w : World D) (rest : w.txn = none)
    (clean : w.db.staged = none) (k : Nat) :
    reopen (crash (run i .Export k w)) = reopen w ∨
    reopen (crash (run i .Export k w)) = complete i .Export w := by
  obtain ⟨⟨rev, par, pref, next, head, exported, staged⟩, file, txn, target⟩ := w
  simp only at rest clean
  subst rest clean
  by_cases h : 7 ≤ k
  · right
    rw [run_end i .Export _ h]
    simp [reopen, verdict, World.input, decide', run, complete, program, exec, crash, World.write, World.seen]
  · have : k < 7 := by omega
    interval_cases k <;>
      by_cases h1 : file = exported <;> by_cases h2 : i.doc = file <;>
      simp_all [reopen, verdict, World.input, decide', run, complete, program, exec, crash, World.write, World.seen]

/-- A finished save needs no repair, and leaves the head and the history alone. -/
theorem export_complete (i : Input D) (w : World D) (rest : w.txn = none) :
    let w' := complete i .Export w
    reopen w' = w' ∧ w'.file = i.doc ∧ w'.db.exported = i.doc ∧
      w'.db.head = w.db.head ∧ w'.db.revision = w.db.revision := by
  obtain ⟨db, file, txn, target⟩ := w
  subst rest
  simp [reopen, verdict, World.input, decide', run, complete, program, exec, crash, World.write, World.seen]

/-- The operation that `reopen` runs may itself be interrupted at any step. Opening
the project again gives the same result as if it had not been. -/
theorem recovery_restarts (w : World D) (rest : w.txn = none) (op : Op)
    (h : verdict w = some op) (k : Nat) :
    reopen (crash (run w.input op k w)) = reopen w := by
  have hop : op ≠ .Export := by
    rintro rfl
    revert h
    unfold verdict decide'
    split <;> [skip; split] <;> [skip; split; skip] <;> simp
  have same : reopen (crash w) = reopen w := by
    have e : verdict (crash w) = verdict w := rfl
    unfold reopen
    rw [e, h]
    obtain ⟨db, file, txn, target⟩ := w
    subst rest
    rfl
  have done : reopen w = complete w.input op w := by
    simp only [reopen, h]
  rcases history_atomic w.input op hop w rest k with e | e <;> rw [e]
  · exact same
  · rw [done]
    obtain ⟨⟨rev, par, pref, next, head, exported, staged⟩, file, txn, target⟩ := w
    simp only at rest h
    subst rest
    cases staged with
    | none =>
      by_cases h1 : file = exported <;> simp [verdict, decide', h1] at h
      subst h
      simp [reopen, verdict, World.input, decide', run, complete, program, exec, crash, World.write, World.seen]
    | some s =>
      by_cases h2 : s = file
      · subst h2
        simp [verdict, decide'] at h
        subst h
        simp [reopen, verdict, World.input, decide', run, complete, program, exec, crash, World.write, World.seen]
      · by_cases h1 : file = exported <;> simp [verdict, decide', h1, h2] at h
        · have h3 : ¬ s = exported := h1 ▸ h2
          simp [h3] at h
          subst h
          simp [reopen, verdict, World.input, decide', run, complete, program, exec, crash, World.write, World.seen, h1]
        · subst h
          simp [reopen, verdict, World.input, decide', run, complete, program, exec, crash, World.write, World.seen, h1,
            h2]

/-- A spec file that another program changed is never dropped: it becomes the head. -/
theorem outside_edit_kept (w : World D) (rest : w.txn = none)
    (h1 : w.file ≠ w.db.exported) (h2 : w.db.staged ≠ some w.file) :
    let w' := reopen w
    w'.db.revision w'.db.head = some w.file ∧ w'.db.exported = w.file ∧ w'.file = w.file := by
  obtain ⟨db, file, txn, target⟩ := w
  subst rest
  simp_all [reopen, verdict, World.input, decide', run, complete, program, exec, crash, World.write, World.seen]

omit [DecidableEq D] in
/-- Operations are not atomic by doing nothing. Recording puts the document in a new
revision under its base, makes it the head, and makes redo lead to it. -/
theorem record_complete (i : Input D) (w : World D) (rest : w.txn = none) :
    let d := (complete i .Record w).db
    d.head = w.db.next ∧ d.revision d.head = some i.doc ∧ d.parent d.head = i.base ∧
      d.preferred i.base = d.head := by
  obtain ⟨db, file, txn, target⟩ := w
  subst rest
  simp [run, complete, program, exec, crash, World.write, World.seen]

omit [DecidableEq D] in
/-- Amending puts the document in its target. Checking out makes its target the head. -/
theorem amend_checkout_complete (i : Input D) (w : World D) (rest : w.txn = none) :
    (complete i .Amend w).db.revision i.target = some i.doc ∧
      (complete i .Checkout w).db.head = i.target := by
  obtain ⟨db, file, txn, target⟩ := w
  subst rest
  simp [run, complete, program, exec, crash, World.write, World.seen]

omit [DecidableEq D] in
/-- Only `Amend` replaces a document, and only in its target. Every other operation
keeps every earlier revision, at every step. -/
theorem revisions_kept (i : Input D) (op : Op) (w : World D) (rest : w.txn = none) (k n : Nat)
    (hn : n < w.db.next) (h : op ≠ .Amend ∨ n ≠ i.target) :
    (crash (run i op k w)).db.revision n = w.db.revision n := by
  have hk : crash (run i op k w) = crash (run i op (min k 7) w) := by
    rcases Nat.le_total 7 k with h7 | h7
    · rw [run_end i op w h7, Nat.min_eq_right h7, run_end i op w le_rfl]
    · rw [Nat.min_eq_left h7]
  rw [hk]
  obtain ⟨db, file, txn, target⟩ := w
  subst rest
  have : n ≠ db.next := by simp at hn; omega
  have : min k 7 ≤ 7 := Nat.min_le_right _ _
  generalize min k 7 = m at *
  interval_cases m <;> cases op <;>
    simp_all [run, program, exec, crash, World.write, World.seen]

omit [DecidableEq D] in
/-- Intent, Lean and links are never mixed between two versions: after a crash at any
step of any operation, each revision holds a document it held before, or the new one. -/
theorem never_torn {Intent Lean Links : Type} (i : Input (Intent × Lean × Links)) (op : Op)
    (w : World (Intent × Lean × Links)) (rest : w.txn = none) (k n : Nat) :
    let w' := crash (run i op k w)
    (w'.db.revision n = w.db.revision n ∨ w'.db.revision n = some i.doc) ∧
    (w'.file = w.file ∨ w'.file = i.doc) := by
  have hk : crash (run i op k w) = crash (run i op (min k 7) w) := by
    rcases Nat.le_total 7 k with h7 | h7
    · rw [run_end i op w h7, Nat.min_eq_right h7, run_end i op w le_rfl]
    · rw [Nat.min_eq_left h7]
  simp only [hk]
  obtain ⟨db, file, txn, target⟩ := w
  subst rest
  have : min k 7 ≤ 7 := Nat.min_le_right _ _
  generalize min k 7 = m at *
  interval_cases m <;> cases op <;>
    simp [run, program, exec, crash, World.write, World.seen, Function.update_apply] <;>
    by_cases e : n = db.next <;> by_cases e' : n = i.target <;> simp_all

end spec_commit
