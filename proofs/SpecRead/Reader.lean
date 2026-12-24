import SpecRead.Model

/-!
# The reader never crashes

`Model.lean` is the Aeneas translation of `src/spec/read.rs`, the first code that touches a spec
file. In that translation a panic, an arithmetic overflow or an index out of bounds is a value
other than `ok`, and so is a loop that does not end. `never_crashes` says that every input gives
`ok`.

It assumes that Charon, Aeneas, `rustc` and the Lean kernel are correct. It says nothing about the
code that runs after the reader, about memory, or about how long that code takes.
-/

open Aeneas Aeneas.Std Result ControlFlow

namespace spec_read

/-- A next state nests no deeper than the limit. -/
def Bounded (n : Next) : Prop := ∀ r, n = .Go r → r.depth.val ≤ 64

@[step] theorem space_spec (b : U8) : space b ⦃ _ => True ⦄ := by
  unfold space; (repeat' split) <;> simp
@[step] theorem digit_spec (b : U8) : digit b ⦃ _ => True ⦄ := by
  unfold digit; (repeat' split) <;> simp
@[step] theorem hex_spec (b : U8) : hex b ⦃ _ => True ⦄ := by
  unfold hex; step*
@[step] theorem go_spec (r : Reader) (a : At) (h : r.depth.val ≤ 64) : go r a ⦃ n => Bounded n ⦄ := by
  simp [go, Bounded, h]
@[step] theorem when_spec (c : Bool) (r : Reader) (a : At) (h : r.depth.val ≤ 64) :
    when c r a ⦃ n => Bounded n ⦄ := by
  unfold when; split
  · step*
  · simp [Bounded]
@[step] theorem enter_spec (r : Reader) (o : Bool) (_h : r.depth.val ≤ 64) :
    enter r o ⦃ n => Bounded n ⦄ := by
  unfold enter; simp only [DEPTH]; step* <;> simp_all [Bounded]
@[step] theorem leave_spec (r : Reader) (o : Bool) (h : r.depth.val ≤ 64) :
    leave r o ⦃ n => Bounded n ⦄ := by
  unfold leave; step* <;> simp_all [Bounded] <;> scalar_tac
@[step] theorem value_spec (r : Reader) (b : U8) (h : r.depth.val ≤ 64) :
    value r b ⦃ n => Bounded n ⦄ := by
  unfold value; (repeat' split) <;> step*
@[step] theorem after_spec (r : Reader) (b : U8) (h : r.depth.val ≤ 64) :
    after r b ⦃ n => Bounded n ⦄ := by
  unfold after; step* <;> simp [Bounded]
@[step] theorem lead_spec (r : Reader) (b : U8) (c : Bool) (h : r.depth.val ≤ 64) :
    lead r b c ⦃ n => Bounded n ⦄ := by
  unfold lead; (repeat' split) <;> first | (simp [Bounded]; done) | step*
@[step] theorem tail_spec (r : Reader) (b : U8) (c : Bool) (m l u : U8) (h : r.depth.val ≤ 64) :
    tail r b c m l u ⦃ n => Bounded n ⦄ := by
  unfold tail; step* <;> simp [Bounded]
@[step] theorem text_spec (r : Reader) (b : U8) (c : Bool) (h : r.depth.val ≤ 64) :
    text r b c ⦃ n => Bounded n ⦄ := by
  unfold text; (repeat' split) <;> step*
@[step] theorem escape_spec (r : Reader) (b : U8) (c : Bool) (h : r.depth.val ≤ 64) :
    escape r b c ⦃ n => Bounded n ⦄ := by
  unfold escape; (repeat' split) <;> first | (simp [Bounded]; done) | step*
@[step] theorem number_spec (r : Reader) (b : U8) (a : At) (p e : Bool) (h : r.depth.val ≤ 64) :
    number r b a p e ⦃ n => Bounded n ⦄ := by
  unfold number; (repeat' split) <;> step*

/-- One byte never breaks the reader, and never nests it deeper than the limit. -/
@[step] theorem step_spec (r : Reader) (b : U8) (h : r.depth.val ≤ 64) :
    step r b ⦃ n => Bounded n ⦄ := by
  obtain ⟨a, depth, objects⟩ := r
  cases a <;> simp only [step] <;> step* <;> simp_all [Bounded]

@[step] theorem complete_spec (r : Reader) : complete r ⦃ _ => True ⦄ := by
  unfold complete; (repeat' split) <;> simp

/-- What a verdict promises about the input. -/
def Honest (data : Slice U8) : Verdict → Prop
  | .Accept => data.length < 67108864
  | .TooLarge => 67108864 ≤ data.length
  | .TooDeep i | .Malformed i => i.val < data.length
  | .Unfinished => data.length < 67108864

/-- The loop ends, because each round moves one byte closer to the end. -/
theorem loop_spec (data : Slice U8) (r : Reader) (i : Usize)
    (small : data.length < 67108864) (hr : r.depth.val ≤ 64) (hi : i.val ≤ data.length) :
    check_loop data r i ⦃ v => Honest data v ⦄ := by
  unfold check_loop
  apply loop.spec_decr_nat (measure := fun (_, i) => data.length - i.val)
    (inv := fun (r, i) => r.depth.val ≤ 64 ∧ i.val ≤ data.length)
  · rintro ⟨r, i⟩ ⟨hr, hi⟩
    simp only [check_loop.body]
    step* <;> simp_all [Honest, Bounded] <;> scalar_tac
  · exact ⟨hr, hi⟩

/-- What `check` answers is true of the input. -/
theorem check_spec (data : Slice U8) : check data ⦃ v => Honest data v ⦄ := by
  unfold check
  simp only [LIMIT]
  split
  · simp only [Std.WP.spec_ok, Honest]; scalar_tac
  · apply loop_spec <;> scalar_tac

/-- An accepted file is smaller than 64 MiB. -/
theorem accepted_is_small (data : Slice U8) (h : check data = ok .Accept) :
    data.length < 67108864 := by
  have s := check_spec data
  simpa [h, Honest] using s

/-- The reader returns a verdict for every input: it never panics, overflows, reads out of bounds
or runs forever. -/
theorem never_crashes (data : Slice U8) : ∃ v, check data = ok v := by
  have h := check_spec data
  cases e : check data <;> simp_all

end spec_read
