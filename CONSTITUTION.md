# Ignibyte Constitution

These are the binding rules for building Ignibyte's core. The pipeline
commands and the guard (`.claude/hooks/guard.py`) treat this document as law.
When the guard blocks you, it cites a section here. Sections are stable
anchors.

Ignibyte is the layer an agent builds Laravel Rust apps through.
- **Laravel Rust is the framework.** Laravel's skills teach the agent.
- **Ignibyte enforces.** Every capability an app is built from has one
  recipe (§20). The frontend is generated, and the gate and the workflow
  engine hold the agent to both.

Rustal (`Ignibyte/rustal-nextgen`, closed 2026-12-05) is the parts bin and
the reference. Nothing is required from it.

---

## §0 — The gate (binding)

`bin/gate.sh` is the gate. A red lane does not stop the run, and the run is
green only when every lane of it passed. Two of its modes write a receipt:

- **`--diff`, the full gate**, runs all 21 lanes, in order. It is enough for
  any delivery. The delivery that ends a section of the roadmap needs it, and
  so does one that qualifies a release or is in no section.
- **`--feature`** runs the first seventeen, from `shell` to `likeness`, by
  name, then `affected`: the cases of the application, the scenarios and the
  browser that the change affects. Last, as in the full gate, `receipt` holds
  the final content. It is enough for one ordinary delivery alone, and only
  when all its required results are there.

`--fast` and `--affected` are for a look. They write no receipt and give no
authority.

- A lane is done only once it has been seen to fail. Its first ticket shows
  that red, in the notes.
- A green run writes `.git/ignibyte-gate-receipt`: the fingerprint of the
  gated content (`bin/fingerprint.sh`), the commit it was run on, its scope
  and its lanes. A feature's also has its tickets, its section, its plan, its
  cases, and the result and tested content of each required check. The guard
  refuses a commit whose tree, or whose index, does not match it, and a push
  whose HEAD is not the one commit made from it.
- The scope a delivery needs is worked out from the board, at the gate, at the
  commit and at the push. A word in a plan or in a receipt never lowers it.
  Where it cannot be worked out, the full gate is needed.
- A lane that did not run is no pass. A receipt that is missing, malformed,
  short of a lane, stale, or of a run whose tree changed gives no authority.
- Nothing is suppressed, nothing is waived, and there is no baseline of
  accepted failures. An `#[allow]` carries a comment that says why.
- Run the gate in the background, to a log. Never run two cargo commands at
  once, and never kill one.

## §3 — Phase gates (binding)

The pipeline is `Plan → Code → Test → Document → /commit`.
- One delivery is active at a time, with one spec and notes pair under
  `docs/planning/pipeline/active/`. A delivery is one ticket, or a feature
  of several (below).
- A phase starts only when the spec's `status:` line names the previous
  phase `PASS`. The guard refuses a gated write before `Phase 1 — Plan PASS`.
- **Plan** defines the smallest useful change, its recipes, EARS criteria,
  files and proofs. The **Verification Plan** maps each criterion to a
  concrete action and expected observation. The operator or delegated
  manager confirms this plan before Code.
- **Code** writes the change with its proofs: goldens, pins, scaffolding,
  a detector's planted cases and browser specs. It runs them to green
  before Code PASS.
- **Test** is the agent verifying what it built, by using it (§7). A failed
  check sends the delivery back to Code.
- **Document** brings the docs into line, closes each ticket and archives the
  pair.
- Each phase plans its steps as tasks and resolves every one before it ends.

### Two routine decisions

Confirm the plan before Code. Review the completed change once before
delivery. Between those decisions the assigned worker proceeds through
Code, Test, the full gate and Document. Record phase transitions in the
spec and notes. Do not wait for permission at each transition, after a
routine repair or before starting the gate. The worker checks isolation
and exclusive access before any destructive fixture operation.

The delivery reviewer reads the diff, the evidence for each requirement,
unresolved risks and the matching receipt. Resolve a concrete finding at
its source and review the affected changes. Keep live observation or an
independent witness when the behavior being proved requires it.

Stop for an unsafe or unauthorized action, an unresolved blocker, or a
material change to scope or acceptance criteria. Record the specific
decision needed. Existing authority to deliver still governs each push.

### A feature of several tickets

Adjacent tickets of the board that make one usable outcome may be one
delivery: one plan, one gate, one review and one commit. The operator or
delegated manager confirms the group with its plan.

- The pair has the first ticket's name and lists every member in order.
  Each member keeps its ID, its requirements, its checks and its own
  verdict.
- A dependency outside the group is closed first. One inside it stands
  earlier, and is established by its own check before anything relies on
  it. When a proof needs an earlier version that has shipped, the group
  splits there.
- A requirement passes only on its own checks. One run may serve several,
  and is linked from each. A failed, missing, blocked or stale result stays
  visible, and nothing that relies on it passes. Test does not pass, and no
  ticket closes, over a required check that is missing or is no pass. A
  comparison that the plan allows to stay open is named with its owner, and
  is never told as a pass.
- A delivery is of one section of the roadmap. Its plan says the section,
  whether it ends it, the gate it needs and the behavior it affects. The
  delivery after which nothing of a section is open ends it, however work was
  grouped, split or moved, and takes the full gate. A ticket added to a
  section that has ended makes its full gate due again. A comparison that
  another party owes stays open and does not put that gate off.
- A group that cannot finish splits at its end. The members that leave go
  back to the board with their attempts and gaps, and the rest is
  delivered. Neither a split nor a repair loses evidence.

## §7 — Testing (binding)

- **Proof is a run, not prose.** Every claim that something works points at
  a run whose real output is in the notes.
- **Test is agent verification.** In the Test phase the agent carries out
  every row of the spec's Verification Plan against the running change: it
  runs the command, starts the app, requests the route, drives the page in
  a headless browser, queries the table. It records the command, the real
  output and the verdict for each row. A check the agent did not run is not
  passed.
- **Avoid duplicate verification.** Use the smallest set of observations
  that covers the requirements and their failure modes. One run can cover
  several rows. Link its evidence from each. Do not repeat a passing run
  for a second reviewer, a phase transition or a new session. Extra probes
  must address a specific uncovered risk or conflicting result.
- **Repeat only what lost evidence.** Preserve earlier attempts. After a
  repair rerun the failed checks and those affected by changed code,
  inputs, tools or shared state. Finish any unrun checks. An interruption
  alone leaves work incomplete. Resume at a valid boundary. If a group
  cannot be separated or its state cannot be established, explain why and
  repeat that group. Never count missing evidence as a pass.
- **Run the delivery's gate once on the final gated content**, at the scope
  §0 asks for. An ordinary feature leaves the complete application, scenario
  and browser suites to the delivery that ends its section. It still runs
  every check its tickets require and every case its change affects, and a
  whole suite when a requirement calls for one. Each check says what content
  it ran on, and why it holds when that is not the final one.
  A feature of several tickets has one gate, when all of it is ready. A
  green gate passes no requirement by itself: each still needs its own
  checks.
  A failed lane needs a fix and a new green gate. Changed gated content
  needs a matching green receipt. Keep all mandatory proofs, negative
  cases, isolation checks and lanes. An unchanged green delivery needs
  no extra gate for review or commit.
- **The gate's proofs are the regression guard**, written in Code and run
  on every gate:
  - a recipe's golden and its pin;
  - the scaffolding a recipe writes, held by its detector;
  - a detector's planted cases;
  - a pin that holds a document or a config to the code;
  - a page's Playwright functional or visual spec, a visual baseline
    written only by `just visual-update` and looked at, the axe audit and
    the route census;
  - **the proof of a law**: Kani on pure code, or a Lean theorem on a model
    the Rust is held to. It is for a law, stated for every input, and never
    for an example. Each proof has a planted break, which the `proofs` lane
    applies on every run and must see refused.

  A baseline renders on the desktop server (`Linux x86_64`,
  `ucsos-devbox`) only.
- **No unit tests of code paths, and no mutation testing.** A proof's planted
  break is a fixed case, as a detector's is.
- An *app* may add Laravel's `#[laravel::test]` HTTP tests as a gate lane
  (`plan.md`, 2026-12-14). It does not apply to the core.
- Pre-existing failures are recorded as pre-existing, and fixed only when
  asked.

## §14 — Code conventions (binding)

- Idiomatic Rust, edition 2024, and `cargo fmt`.
- The workspace denies `unwrap_used`, `expect_used` and `missing_docs`, and
  forbids `unsafe_code`.
- Every public item has `///` docs, and every module `//!` docs. Comments
  say why, not what.
- **Rust holds no markup.** A page is a template, in `resources/views/`,
  written by a recipe and built from the component library. Rust draws it.
  A detector holds this rule. An app holds no JavaScript of its own
  (`plan.md`, 2026-12-16).
- **A module touches only its own tables**, through its models.
- No secrets in source. Reuse a helper before adding one.
- TypeScript is for specs that drive a browser, and is `strict`. `tsc
  --noEmit` and the linter are lanes of the gate.

## §15 — Anti-circumvention (binding)

**The transcript is the source of truth.**
- Claiming a test passed or a gate is green without a visible run is a
  violation.
- Do not weaken a gate, delete a pin, lower a standard, or add a
  suppression to get past a block. Fix the cause.

The guard is a discipline scaffold, not a security boundary. The checks
that carry the load are the commit and push walls on the receipt.
- Commit with `git commit -F <scratchpad file>`, in a call of its own: what is
  staged, and no path or other option.
- Push exactly `git push --porcelain [-u] <remote> HEAD:<branch>`.
- Each repository, this one too, is pushed only to the one address and the
  one branch that `.claude/hooks/pushes.json` has for it.
- Never force, delete, mirror or push tags without the operator.

## §18 — Explore (binding)

A lookup with more than about three candidate paths goes through an
`Explore` agent. Code is written only in the main pipeline loop, never by a
subagent.

## §19 — Planning records

The planning records are plain files in `docs/planning`, a git repository of
its own that this one ignores.

| Surface | Location |
|---|---|
| Where a session starts | `docs/planning/handoff.md` |
| Concepts and phases | `docs/planning/roadmap.md` |
| Decisions, dated | `docs/planning/plan.md` |
| Tickets | `docs/planning/tickets/` (`INDEX.md` is the board) |
| Pipeline specs and notes | `docs/planning/pipeline/{queued,active,completed}/` |
| Intake | `docs/planning/intake/` |
| Research | `docs/planning/research/` |

## §20 — Recipes (binding)

For every capability an app is built from, there is one way to build it and
one way to extend it. Two agents that build the same thing take the same
steps and land on the same shape. A recipe has five parts, each an artifact:

1. **The command**: the one `ignibyte make:*` call that produces the
   capability.
2. **The outputs**: every file it writes, each marked `generated` (the
   command owns it), `once` (a migration) or `seam` (written once, then the
   agent's to edit).
3. **The golden**: the committed example the output is checked against, and
   the pin that regenerates it.
4. **The seams**: the only places an agent edits.
5. **The detector**: the check that refuses the hand-built alternative.

Rules:
- Follow the recipe: run its command and edit only its seams.
- Fix the generator, not its output.
- A new capability ships its recipe in the same change.
- A capability with no command is built as a recipe first.
- Every spec has a `## Recipes` section. A ticket that touches no app-facing
  capability says so in one row. The guard refuses code writes until a row
  is filled.

Laravel Rust has no generators but `make:migration`. Its skills stay in an
app, and Ignibyte's pack puts one rule above them: build through
`ignibyte make:*`, never by hand.

## §21 — Size (withdrawn 2026-12-15)

There is no size budget: the operator withdrew it (`plan.md`). The number is
kept, because sections are stable anchors.

---

## Amending this constitution

An amendment is a ticket like any other. The operator decides it, it is
recorded in `plan.md` with its date, and the guard and every command that
cites the section change in the same delivery.
