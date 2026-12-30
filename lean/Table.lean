import Laws

/-!
# The model, told

Prints every run the model can reach from nothing, with what becomes of it on
each event. The laws ask of two hashes only whether they are the same, so two
trees and two promises show each case. `crates/workflow/tests/pins/table.rs`
tells the Rust's in the same words, in the same order.
-/

open Laws

abbrev Told := Event (Fin 2) (Fin 2)
abbrev Kept := Run (Fin 2) (Fin 2)

def phases : List Phase := [.plan, .code, .test, .document, .complete]

def Laws.Phase.name : Phase → String
  | .plan => "plan"
  | .code => "code"
  | .test => "test"
  | .document => "document"
  | .complete => "complete"

/-- Every event there is, less the words the laws do not read. -/
def events : List Told :=
  [.begun]
    ++ phases.flatMap (fun phase => [0, 1].flatMap fun tree =>
      [0, 1].map fun promise => .passed phase tree promise)
    ++ phases.map .held
    ++ phases.map .reopened
    ++ [.noted, .explained, .read, .returned, .decided, .abandoned]

def eventName : Told → String
  | .begun => "begun"
  | .passed phase tree promise => s!"passed {phase.name} tree-{tree} promise-{promise}"
  | .held phase => s!"held {phase.name}"
  | .reopened phase => s!"reopened {phase.name}"
  | .noted => "noted"
  | .explained => "explained"
  | .read => "read"
  | .returned => "returned"
  | .decided => "decided"
  | .abandoned => "abandoned"

def runName : Option Kept → String
  | none => "nothing"
  | some run =>
    let standing := match run.standing with
      | .now phase => s!"at {phase.name}"
      | .completed => "completed"
      | .abandoned => "abandoned"
    let promise := run.promise.elim "no-promise" fun one => s!"promise-{one}"
    let tree := run.tree.elim "no-tree" fun one => s!"tree-{one}"
    s!"{standing} {promise} {tree} {if run.planned then "planned" else "unplanned"}"

def lawName : Broken → String
  | .notBegun => "NotBegun"
  | .alreadyBegun => "AlreadyBegun"
  | .ended => "Ended"
  | .outOfOrder passed here => s!"OutOfOrder {passed.name} {here.name}"
  | .otherTree phase => s!"OtherTree {phase.name}"
  | .otherPromise phase => s!"OtherPromise {phase.name}"
  | .noWayBack phase => s!"NoWayBack {phase.name}"

/-- Tells each run of `waiting`, then each run those lead to. `seen` is every
run told or waiting. -/
partial def tell (seen waiting : List (Option Kept)) : IO Unit := do
  match waiting with
  | [] => pure ()
  | run :: rest =>
    IO.println s!"{runName run}:"
    let mut seen := seen
    let mut waiting := rest
    for event in events do
      match after run event with
      | .error law => IO.println s!"  {eventName event} -> refused: {lawName law}"
      | .ok next =>
        IO.println s!"  {eventName event} -> {runName (some next)}"
        unless seen.contains (some next) do
          seen := seen ++ [some next]
          waiting := waiting ++ [some next]
    tell seen waiting

def main : IO Unit := tell [none] [none]
