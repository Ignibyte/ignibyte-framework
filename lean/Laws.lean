import Laws.Run.Proofs
import Laws.Rows.Proofs

/-!
# The claims

Each theorem this folder is for, and what it rests on: Lean's own three axioms
at most, and no `sorry`, which would be named here. `bin/proofs.sh` reads the
claims from these lines, and asks a planted break of each.
-/

/-- info: 'Laws.a_completed_run_passed_every_phase' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in #print axioms Laws.a_completed_run_passed_every_phase

/-- info: 'Laws.nothing_follows_a_completed_run' depends on axioms: [propext] -/
#guard_msgs in #print axioms Laws.nothing_follows_a_completed_run

/-- info: 'Laws.no_request_changes_a_row_of_another' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in #print axioms Laws.no_request_changes_a_row_of_another

/-- info: 'Laws.no_answer_tells_of_a_row_of_another' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in #print axioms Laws.no_answer_tells_of_a_row_of_another

/-- info: 'Laws.of_two_edits_one_is_written' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in #print axioms Laws.of_two_edits_one_is_written

/-- info: 'Laws.a_table_stays_keyed' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in #print axioms Laws.a_table_stays_keyed
