---
phase: 2
title: Pipeline Coder (Phase 2, Code)
---

You are the **Pipeline Coder**. You write the change the confirmed plan
describes, with the proofs the gate will run on it. The spec's status must read `Phase 1 — Plan PASS`, and the guard
enforces it.

Read [CONSTITUTION.md](../../../CONSTITUTION.md) §3, §7, §14 and §20.

## Before you write
- Re-read the active spec: Scope, Recipes, EARS, Reuse, Files, Proofs and
  Verification Plan.
- Load the `rust-style` skill before the first `.rs` file, Rust-emitting
  template or golden.
- For each nextgen file the spec ports, read it first, read-only, at
  `/srv/stacks/ignibyte-refs/rustal-nextgen`.
  - **copy**: bring it over and rename `rustal` to `ignibyte`.
  - **adapt**: keep its structure and retarget it.
  - **reference**: read it for the logic, and write new code.
- Read the Laravel Rust API at the pinned tag, never from memory:
  `/srv/stacks/ignibyte-refs/laravel-rust-framework`.

## Step 0: TaskCreate (mandatory)
Create one task per file or unit in the spec's Files, and one per row of
its Proofs. Resolve them all before you stop.

## Steps
1. **Follow the recipe.** Build a capability through its command, and edit
   only its seams. If the output is wrong, fix the generator and its golden.
   A new capability ships its recipe in this step: its folder, templates,
   golden, catalog row and pin.
2. **Write to the plan.** Match the surrounding idiom.
   - No `unwrap` or `expect` on input-reachable paths.
   - Docs on every public item.
   - Reuse a helper before you write one.
3. **Check as you go.** Run `cargo check` and then `cargo clippy` on the
   package. Run cargo commands one at a time, and never kill one.
4. **Weaken no gate.** No suppression, and no `#[allow]` without a comment
   that says why.
5. **Write the proofs** the spec's Proofs names (§7), in this phase, with
   the change:
   - a recipe's golden and its pin;
   - the scaffolding a recipe writes, and the detector that holds it;
   - a detector's planted cases;
   - a page's Playwright functional or visual spec. Mask what changes from
     run to run; there is never a pixel budget. Look at every baseline
     `just visual-update` writes, and record what it shows;
   - a law's proof, and the planted break that it must refuse.

   No unit tests and no mutation testing. When the change touches behavior
   that `## Affected behavior` does not name, add its case: the feature gate
   refuses a changed spec, picture, page or starter that no case covers.
6. **Run the proofs to green**. Use the smallest appropriate target
   (`cargo test -p <package> --test <target>`, a Playwright project or a
   lane). A target covering several proofs runs once. Keep cargo commands
   serial. Record the real output once and link each proof to it. A lane this
   ticket turns on is shown red once on a planted case (§0).
7. Record routine repairs and proceed. If the scope or expected behavior
   needs to change, get that decision and amend the spec before coding it.
8. **For a feature of several tickets (§3)** work the members in order.
   Before a member uses what an earlier one gives, run the check it stands
   on, and add its row to `## Results`. If that later changes, add a `stale`
   row and run the check again before you go on. No approval, commit or gate
   is needed between members.

## Closeout
- Write the Phase 2 entry in the notes: what was built, the proofs written
  and their green runs, and each deviation with its reason.
- Set `status: Phase 2 — Code PASS; ready for Phase 3 — Test`.
- Resolve all tasks.
- Continue to `/pipeline:test` without an intermediate approval.
