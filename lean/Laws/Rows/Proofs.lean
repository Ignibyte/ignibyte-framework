import Laws.Rows

/-!
# What a crud keeps to its owner

Every theorem here is of the model in `Laws/Rows.lean`, for a table of any size
and any request of any user.
-/

namespace Laws

variable {F : Type}

/-- A row that is found is in the table, has the id, and is the user's. -/
theorem found {user id : Nat} {table : List (Row F)} {row : Row F}
    (here : find user table id = some row) :
    row ∈ table ∧ row.id = id ∧ row.owner = user := by
  unfold find at here
  split at here
  · next one first =>
    split at here
    · next may =>
      cases here
      exact ⟨List.mem_of_find?_eq_some first, by simpa using List.find?_some first,
        by simpa [access] using may⟩
    · cases here
  · cases here

/-- In a keyed table an id has one row. -/
theorem Keyed.one {table : List (Row F)} (keyed : Keyed table) {one other : Row F}
    (first : one ∈ table) (second : other ∈ table) (same : one.id = other.id) :
    one = other := by
  induction table with
  | nil => cases first
  | cons row rest ih =>
    obtain ⟨head, tail⟩ := List.pairwise_cons.mp keyed
    rcases List.mem_cons.mp first with is | one_rest <;>
      rcases List.mem_cons.mp second with its | other_rest
    · exact is.trans its.symm
    · exact absurd (is ▸ same) (head _ other_rest)
    · exact absurd (its ▸ same).symm (head _ one_rest)
    · exact ih tail one_rest other_rest

/-- A row is found by looking among the user's own alone. -/
theorem find_own (user id : Nat) {table : List (Row F)} (keyed : Keyed table) :
    find user table id = (own user table).find? (·.id == id) := by
  induction table with
  | nil => rfl
  | cons row rest ih =>
    obtain ⟨head, tail⟩ := List.pairwise_cons.mp keyed
    have ih := ih tail
    by_cases same : row.id = id
    · by_cases may : row.owner = user
      · simp [find, own, access, same, may]
      · have none_else : (own user rest).find? (·.id == id) = none := by
          rw [List.find?_eq_none]
          intro other among
          have := head other (List.mem_filter.mp among).1
          simp [← same]; exact fun h => this h.symm
        have : find user (row :: rest) id = none := by simp [find, access, same, may]
        rw [this, ← none_else]; simp [own, access, may]
    · have skip : find user (row :: rest) id = find user rest id := by
        simp [find, same]
      rw [skip, ih]
      by_cases may : row.owner = user <;> simp [own, access, may, same]

/-- **No request changes another's row.** -/
theorem no_request_changes_a_row_of_another (user key time : Nat) (table : List (Row F))
    (request : Request F) (keyed : Keyed table) :
    others user (respond user key time table request).1 = others user table := by
  cases request with
  | list => rfl
  | «show» id => dsimp only [respond]; split <;> rfl
  | create fields => simp [respond, others, access]
  | save id read fields =>
    dsimp only [respond]
    split
    · next row here =>
      split
      · obtain ⟨among, same, mine⟩ := found here
        have kept : ∀ one ∈ table, one.id = id → one.owner = user := by
          intro one first its
          rw [keyed.one first among (its.trans same.symm)]; exact mine
        clear here among keyed
        induction table with
        | nil => rfl
        | cons one rest ih =>
          have ih := ih fun other m => kept other (List.mem_cons_of_mem _ m)
          have head := kept one List.mem_cons_self
          simp only [others, access, beq_iff_eq] at ih ⊢
          by_cases its : one.id = id
          · simp [its, head its, ih]
          · by_cases may : one.owner = user <;> simp [its, may, ih]
      · rfl
    · rfl
  | delete id =>
    dsimp only [respond]
    split
    · next row here =>
      obtain ⟨among, same, mine⟩ := found here
      simp only [others, List.filter_filter]
      apply List.filter_congr
      intro one first
      by_cases its : one.id = id
      · rw [keyed.one first among (its.trans same.symm)]; simp [access, mine]
      · simp [its]
    · rfl

/-- **No answer tells of another's row.** Two tables with the same rows of the
user's own give the same answer, whatever else is in them. -/
theorem no_answer_tells_of_a_row_of_another (user key time : Nat) (one other : List (Row F))
    (request : Request F) (keyed : Keyed one) (keyed' : Keyed other)
    (same : own user one = own user other) :
    (respond user key time one request).2 = (respond user key time other request).2 := by
  have find_same : ∀ id, find user one id = find user other id := by
    intro id; rw [find_own user id keyed, find_own user id keyed', same]
  cases request with
  | list => simp [respond, same]
  | create fields => rfl
  | «show» id => simp only [respond, find_same]; split <;> rfl
  | save id read fields =>
    simp only [respond, find_same]
    split
    · split <;> rfl
    · rfl
  | delete id => simp only [respond, find_same]; split <;> rfl

/-- **A table stays keyed**, when the database gives a new row a new id. So
what holds of one request holds of any that follow. -/
theorem a_table_stays_keyed (user key time : Nat) (table : List (Row F))
    (request : Request F) (keyed : Keyed table) (new : ∀ row ∈ table, row.id ≠ key) :
    Keyed (respond user key time table request).1 := by
  cases request with
  | list => exact keyed
  | «show» id => dsimp only [respond]; split <;> exact keyed
  | create fields =>
    exact List.pairwise_append.mpr ⟨keyed, List.pairwise_singleton _ _, by
      intro one among other last
      rw [List.mem_singleton.mp last]; exact new one among⟩
  | save id read fields =>
    dsimp only [respond]
    split
    · split
      · refine List.pairwise_map.mpr (keyed.imp ?_)
        intro one other apart
        by_cases its : one.id = id <;> by_cases same : other.id = id <;>
          simp_all
      · exact keyed
    · exact keyed
  | delete id =>
    dsimp only [respond]
    split
    · exact keyed.filter _
    · exact keyed

/-- A row is found again under its id after the edit that wrote it. -/
theorem find_saved {user id time : Nat} {table : List (Row F)} {row : Row F} {fields : F}
    (here : find user table id = some row) :
    find user (table.map fun one =>
      if one.id == id then { one with version := time, fields } else one) id
      = some { row with version := time, fields } := by
  induction table with
  | nil => simp [find] at here
  | cons one rest ih =>
    by_cases its : one.id = id
    · simp [find, its] at here ⊢
      obtain ⟨may, rfl⟩ := here
      simp [may, its]
    · have skip : find user rest id = some row := by simpa [find, its] using here
      have := ih skip
      simpa [find, its] using this

/-- **Of two edits that read the same version, one is written.** The second is
told so, and changes nothing. -/
theorem of_two_edits_one_is_written (user key key' time time' id read : Nat)
    (table : List (Row F)) (first second : F) (later : time ≠ read)
    (written : (respond user key time table (.save id (some read) first)).2 = .done) :
    let next := (respond user key time table (.save id (some read) first)).1
    respond user key' time' next (.save id (some read) second) = (next, .stale) := by
  dsimp only [respond] at written ⊢
  split at written
  · next row here =>
    split at written
    · next is =>
      simp only [is, ite_true, find_saved here]
      have : fresh time (some read) = false := by
        simp [fresh]; exact fun h => later h.symm
      simp [this]
    · cases written
  · cases written

end Laws
