/-!
# Who may see a row

A model of what `ignibyte make:crud` writes for an entity with an owner, and
what follows from it for any table and any request. Two decisions here, `access`
and `fresh`, are the Rust's `access` and `save` in
`crates/recipes/recipes/crud/templates/core.rs`, and Kani proves the Rust says
the same (`crates/proofs/src/crud.rs`). The queries around them are modeled
from `entity.rs.tmpl` and are not proved to be this: the scenarios and the
browser suite hold those.
-/

namespace Laws

/-- A row of an entity's table: its fields are of any type. -/
structure Row (F : Type) where
  id : Nat
  owner : Nat
  version : Nat
  fields : F

/-- What a signed-in user may ask of a crud. -/
inductive Request (F : Type) where
  | list
  | show (id : Nat)
  | create (fields : F)
  | save (id : Nat) (read : Option Nat) (fields : F)
  | delete (id : Nat)

/-- What the user is told. -/
inductive Answer (F : Type) where
  | rows (rows : List (Row F))
  | row (row : Row F)
  | missing
  | stale
  | done

/-- Whether `user` may read or change a row that `owner` owns. -/
def access (owner user : Nat) : Bool := owner == user

/-- Whether an edit whose form read the version `read` may be written to a row
whose version is `current`. -/
def fresh (current : Nat) (read : Option Nat) : Bool := read == some current

variable {F : Type}

/-- `user`'s row `id`; none when there is none, or it is another's. -/
def find (user : Nat) (table : List (Row F)) (id : Nat) : Option (Row F) :=
  match table.find? (·.id == id) with
  | some row => if access row.owner user then some row else none
  | none => none

/-- The rows `user` owns. -/
def own (user : Nat) (table : List (Row F)) : List (Row F) :=
  table.filter fun row => access row.owner user

/-- The rows others own. -/
def others (user : Nat) (table : List (Row F)) : List (Row F) :=
  table.filter fun row => !access row.owner user

/-- Every row has an id of its own, as a primary key has it. -/
def Keyed (table : List (Row F)) : Prop :=
  table.Pairwise fun one other => one.id ≠ other.id

/-- What becomes of the table, and what `user` is told. The database gives the
row it makes `key`, and the row it writes the version `time`. -/
def respond (user key time : Nat) (table : List (Row F)) :
    Request F → List (Row F) × Answer F
  | .list => (table, .rows (own user table))
  | .show id =>
    match find user table id with
    | some row => (table, .row row)
    | none => (table, .missing)
  | .create fields =>
    (table ++ [{ id := key, owner := user, version := time, fields }], .done)
  | .save id read fields =>
    match find user table id with
    | some row =>
      if fresh row.version read then
        (table.map fun one =>
          if one.id == id then { one with version := time, fields } else one, .done)
      else (table, .stale)
    | none => (table, .missing)
  | .delete id =>
    match find user table id with
    | some _ => (table.filter (·.id != id), .done)
    | none => (table, .missing)

end Laws
