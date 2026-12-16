import SpecCommit.Atomic

/-!
`proofs/check` runs this file and refuses any axiom beyond Lean's three standard ones.
-/

open spec_commit

#print axioms step_spec
#print axioms recover_spec
#print axioms run_end
#print axioms history_atomic
#print axioms export_atomic
#print axioms export_complete
#print axioms recovery_restarts
#print axioms outside_edit_kept
#print axioms revisions_kept
#print axioms never_torn
#print axioms record_complete
#print axioms amend_checkout_complete
