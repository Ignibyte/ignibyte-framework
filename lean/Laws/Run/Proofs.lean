import Laws.Run

/-!
# What a run's record shows

Every theorem here is of the model in `Laws/Run.lean`, for a record of any
length and hashes of any kind.
-/

namespace Laws

variable {T P : Type} [DecidableEq T] [DecidableEq P]

/-- `event` takes nothing back. -/
def Event.keeps (event : Event T P) : Prop :=
  event ≠ .begun ∧ ∀ phase, event ≠ .reopened phase

/-- In `events`, plan passed on `promise`, and was not gone back on since. -/
def Planned (events : List (Event T P)) (promise : P) : Prop :=
  ∃ before tree since,
    events = before ++ .passed .plan tree promise :: since ∧
    ∀ event ∈ since, event ≠ .begun ∧ event ≠ .reopened .plan

/-- In `events`, code passed on `tree`, with `promise` planned; nothing was
gone back on since; and each of `phases` passed since, in that order, on the
same tree and the same promise. -/
def Built (events : List (Event T P)) (promise : P) (tree : T) (phases : List Phase) : Prop :=
  ∃ before since,
    events = before ++ .passed .code tree promise :: since ∧
    Planned before promise ∧
    (∀ event ∈ since, event.keeps) ∧
    (phases.map fun phase => Event.passed phase tree promise).Sublist since

/-- What must have happened for a run to stand where it does. -/
def Earned (events : List (Event T P)) (run : Run T P) : Prop :=
  match run.standing with
  | .now .plan | .abandoned => True
  | .now .code => ∃ promise, run.promise = some promise ∧ Planned events promise
  | .now .test => ∃ promise tree, run.promise = some promise ∧ run.tree = some tree ∧
      Built events promise tree []
  | .now .document => ∃ promise tree, run.promise = some promise ∧ run.tree = some tree ∧
      Built events promise tree [.test]
  | .now .complete => ∃ promise tree, run.promise = some promise ∧ run.tree = some tree ∧
      Built events promise tree [.test, .document]
  | .completed => ∃ promise tree, run.promise = some promise ∧ run.tree = some tree ∧
      Built events promise tree [.test, .document, .complete]

omit [DecidableEq T] [DecidableEq P] in
theorem Planned.goes_on {events : List (Event T P)} {promise : P} {event : Event T P}
    (planned : Planned events promise)
    (kept : event ≠ .begun ∧ event ≠ .reopened .plan) :
    Planned (events ++ [event]) promise := by
  obtain ⟨before, tree, since, rfl, h⟩ := planned
  refine ⟨before, tree, since ++ [event], by simp, ?_⟩
  intro one among
  rcases List.mem_append.mp among with m | m
  · exact h one m
  · rw [List.mem_singleton.mp m]; exact kept

omit [DecidableEq T] [DecidableEq P] in
theorem Built.goes_on {events : List (Event T P)} {promise : P} {tree : T}
    {phases : List Phase} {event : Event T P}
    (built : Built events promise tree phases) (kept : event.keeps) :
    Built (events ++ [event]) promise tree phases := by
  obtain ⟨before, since, rfl, planned, h, passed⟩ := built
  refine ⟨before, since ++ [event], by simp, planned, ?_, ?_⟩
  · intro one among
    rcases List.mem_append.mp among with m | m
    · exact h one m
    · rw [List.mem_singleton.mp m]; exact kept
  · exact passed.trans (List.sublist_append_left _ _)

omit [DecidableEq T] [DecidableEq P] in
theorem Built.passes {events : List (Event T P)} {promise : P} {tree : T}
    {phases : List Phase} (phase : Phase)
    (built : Built events promise tree phases) :
    Built (events ++ [.passed phase tree promise]) promise tree (phases ++ [phase]) := by
  obtain ⟨before, since, rfl, planned, h, passed⟩ := built
  refine ⟨before, since ++ [.passed phase tree promise], by simp, planned, ?_, ?_⟩
  · intro one among
    rcases List.mem_append.mp among with m | m
    · exact h one m
    · rw [List.mem_singleton.mp m]; simp [Event.keeps]
  · simpa using passed.append (List.Sublist.refl [Event.passed phase tree promise])

omit [DecidableEq T] [DecidableEq P] in
/-- Going back on code keeps the plan. -/
theorem Built.planned {events : List (Event T P)} {promise : P} {tree : T}
    {phases : List Phase} (built : Built events promise tree phases) :
    Planned events promise := by
  obtain ⟨before, since, rfl, ⟨first, plan, between, rfl, h⟩, kept, _⟩ := built
  refine ⟨first, plan, between ++ .passed .code tree promise :: since, by simp, ?_⟩
  intro one among
  rcases List.mem_append.mp among with m | m
  · exact h one m
  · rcases List.mem_cons.mp m with rfl | m
    · simp
    · exact ⟨(kept one m).1, (kept one m).2 .plan⟩

/-- A step leaves a run that earned its place with a run that earned its. -/
theorem earned_after {events : List (Event T P)} {run next : Run T P} {event : Event T P}
    (earned : Earned events run) (step : after (some run) event = .ok next) :
    Earned (events ++ [event]) next := by
  obtain ⟨standing, promise, tree, planned⟩ := run
  cases event with
  | begun =>
    cases standing <;> simp [after] at step
    subst step; simp [Earned, Run.start]
  | passed phase t p =>
    cases standing with
    | now here =>
      cases here <;> cases phase <;>
        simp [after, Run.pass, Standing.past, Phase.next] at step
      · subst step
        exact ⟨p, rfl, events, t, [], by simp, by simp⟩
      · split at step
        · next same =>
          subst same; cases step
          obtain ⟨_, one, plan⟩ := earned
          cases one
          exact ⟨p, t, rfl, rfl, events, [], by simp, plan, by simp, by simp⟩
        · cases step
      all_goals
        split at step
        · next same =>
          split at step
          · next built =>
            subst same; subst built; cases step
            obtain ⟨_, _, one, two, built⟩ := earned
            cases one; cases two
            exact ⟨p, t, rfl, rfl, built.passes _⟩
          · cases step
        · cases step
    | completed => simp [after] at step
    | abandoned => simp [after] at step
  | held phase =>
    cases standing with
    | now here =>
      simp only [after] at step
      split at step
      case isFalse => cases step
      case isTrue same =>
      subst same; cases step
      cases phase
      · trivial
      · obtain ⟨p, same, plan⟩ := earned
        exact ⟨p, same, plan.goes_on (by simp)⟩
      all_goals
        obtain ⟨p, t, one, two, built⟩ := earned
        exact ⟨p, t, one, two, built.goes_on (by simp [Event.keeps])⟩
    | completed => simp [after] at step
    | abandoned => simp [after] at step
  | noted | explained | read | returned | decided =>
    cases standing with
    | now here =>
      simp [after] at step
      subst step
      cases here
      · trivial
      · obtain ⟨p, same, plan⟩ := earned
        exact ⟨p, same, plan.goes_on (by simp)⟩
      all_goals
        obtain ⟨p, t, one, two, built⟩ := earned
        exact ⟨p, t, one, two, built.goes_on (by simp [Event.keeps])⟩
    | completed => simp [after] at step
    | abandoned => simp [after] at step
  | reopened phase =>
    cases standing with
    | now here =>
      cases here <;> cases phase <;> simp [after, Phase.place, Run.reopen] at step
      all_goals subst step
      all_goals first
        | trivial
        | (obtain ⟨p, t, one, _, built⟩ := earned
           exact ⟨p, one, built.planned.goes_on (by simp)⟩)
    | completed => simp [after] at step
    | abandoned => simp [after] at step
  | abandoned =>
    cases standing <;> simp [after] at step
    subst step; trivial

/-- Every run a record leaves earned its place. -/
theorem earned (events : List (Event T P)) (run : Run T P)
    (left : replay events = some (some run)) : Earned events run := by
  suffices every : ∀ reversed : List (Event T P), ∀ run,
      replay reversed.reverse = some (some run) → Earned reversed.reverse run by
    simpa using every events.reverse run (by simpa using left)
  intro reversed
  induction reversed with
  | nil => intro run left; simp [replay] at left
  | cons event rest ih =>
    intro run left
    rw [List.reverse_cons] at left ⊢
    simp only [replay, List.foldl_append, List.foldl_cons, List.foldl_nil] at left
    change (replay rest.reverse).bind _ = _ at left
    cases was : replay rest.reverse with
    | none => simp [was] at left
    | some before =>
      simp only [was, Option.bind_some] at left
      cases step : after before event with
      | error _ => simp [step, Except.toOption] at left
      | ok next =>
        simp [step, Except.toOption] at left
        subst left
        cases before with
        | none =>
          cases event <;> simp [after] at step
          subst step; trivial
        | some before => exact earned_after (ih before was) step

/-- **A completed run passed every phase.** Its record has plan passed on a
promise, then code passed on that promise and a tree, then test, document and
complete in that order, each on that promise and that tree, with nothing gone
back on between. -/
theorem a_completed_run_passed_every_phase (events : List (Event T P)) (run : Run T P)
    (left : replay events = some (some run)) (completed : run.standing = .completed) :
    ∃ promise tree, Built events promise tree [.test, .document, .complete] := by
  have place := earned events run left
  rw [Earned, completed] at place
  obtain ⟨promise, tree, _, _, built⟩ := place
  exact ⟨promise, tree, built⟩

/-- **Nothing follows a completed run.** -/
theorem nothing_follows_a_completed_run (run : Run T P) (event : Event T P)
    (completed : run.standing = .completed) :
    (after (some run) event).toOption = none := by
  obtain ⟨standing, _, _, _⟩ := run
  simp only at completed
  subst completed
  cases event <;> rfl

end Laws
