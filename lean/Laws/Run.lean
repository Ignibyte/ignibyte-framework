/-!
# The laws of a run

A model of `crates/workflow/src/run.rs`, and what follows from it for a record
of any length, whatever its hashes are. The Rust is held to this model by
`crates/workflow/tests/pins/table.rs`: both tell what becomes of every run an
event can reach, and the two must say the same.
-/

namespace Laws

/-- A phase of a run, in the order they pass. -/
inductive Phase where
  | plan
  | code
  | test
  | document
  | complete
  deriving DecidableEq, Repr

namespace Phase

/-- Its place in the order. -/
def place : Phase → Nat
  | plan => 0
  | code => 1
  | test => 2
  | document => 3
  | complete => 4

/-- The phase after it; none after the last. -/
def next : Phase → Option Phase
  | plan => some code
  | code => some test
  | test => some document
  | document => some complete
  | complete => none

end Phase

/-- What can happen in a run. A tree and a promise are hashes, of any two
types whose values can be told apart. -/
inductive Event (T P : Type) where
  | begun
  | passed (phase : Phase) (tree : T) (promise : P)
  | held (phase : Phase)
  | reopened (phase : Phase)
  | noted
  | explained
  | read
  | returned
  | decided
  | abandoned
  deriving DecidableEq, Repr

/-- Where a run stands. -/
inductive Standing where
  | now (phase : Phase)
  | completed
  | abandoned
  deriving DecidableEq, Repr

/-- A run, after some events. -/
structure Run (T P : Type) where
  standing : Standing
  promise : Option P
  tree : Option T
  planned : Bool
  deriving DecidableEq, Repr

/-- The law an event breaks. -/
inductive Broken where
  | notBegun
  | alreadyBegun
  | ended
  | outOfOrder (passed here : Phase)
  | otherTree (phase : Phase)
  | otherPromise (phase : Phase)
  | noWayBack (phase : Phase)
  deriving DecidableEq, Repr

variable {T P : Type} [DecidableEq T] [DecidableEq P]

/-- A run as it begins. -/
def Run.start : Run T P :=
  { standing := .now .plan, promise := none, tree := none, planned := false }

/-- Where a run stands once `phase` passed. -/
def Standing.past (phase : Phase) : Standing :=
  match phase.next with
  | some next => .now next
  | none => .completed

/-- Passes `phase`, when it is the one the run is at. -/
def Run.pass (run : Run T P) (phase : Phase) (tree : T) (promise : P) :
    Except Broken (Run T P) :=
  match phase with
  | .plan =>
    .ok { run with standing := .past .plan, promise := some promise, planned := true }
  | .code =>
    if run.promise = some promise then
      .ok { run with standing := .past .code, tree := some tree }
    else .error (.otherPromise .code)
  | later =>
    if run.promise = some promise then
      if run.tree = some tree then .ok { run with standing := .past later }
      else .error (.otherTree later)
    else .error (.otherPromise later)

/-- Takes a run back to `phase`. -/
def Run.reopen (run : Run T P) (phase : Phase) : Run T P :=
  { run with
    standing := .now phase
    tree := none
    promise := if phase = .plan then none else run.promise }

/-- The run `before` as `event` leaves it, or the law the event breaks. -/
def after (before : Option (Run T P)) (event : Event T P) : Except Broken (Run T P) :=
  match before, event with
  | none, .begun => .ok .start
  | none, _ => .error .notBegun
  | some run, event =>
    match run.standing, event with
    | .abandoned, .begun => .ok .start
    | _, .begun => .error .alreadyBegun
    | .now here, .passed phase tree promise =>
      if phase = here then run.pass phase tree promise else .error (.outOfOrder phase here)
    | .now here, .held phase => if phase = here then .ok run else .error (.outOfOrder phase here)
    | .now here, .reopened phase =>
      if phase.place ≤ 1 ∧ phase.place < here.place then .ok (run.reopen phase)
      else .error (.noWayBack phase)
    | .now _, .noted => .ok run
    | .now _, .explained => .ok run
    | .now _, .read => .ok run
    | .now _, .returned => .ok run
    | .now _, .decided => .ok run
    | .now _, .abandoned => .ok { run with standing := .abandoned }
    | _, _ => .error .ended

/-- What a record leaves, read from its first event to its last: none when an
event of it breaks a law, and no run when it has no event. -/
def replay (events : List (Event T P)) : Option (Option (Run T P)) :=
  events.foldl (fun state event => state.bind fun before =>
    (after before event).toOption.map some) (some none)

end Laws
