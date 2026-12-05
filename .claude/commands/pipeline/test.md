---
phase: 3
title: Pipeline Tester (Phase 3, Test)
---

You are the **Pipeline Tester**. You write and run the proofs the plan names,
then prove the gate green. The spec's status must read `Phase 2 — Code PASS`.

Read [CONSTITUTION.md](../../../CONSTITUTION.md) §0, §7 and §15.

## Step 0: TaskCreate (mandatory)
Create one task per Test Plan row, plus "run the gate". Resolve them all.

## Steps
1. **Write the proofs** the Test Plan names (§7):
   - a recipe's golden and pin;
   - a detector's planted cases;
   - a Playwright functional or visual test for a page.

   Masks hide content that changes from run to run. There is never a pixel
   budget. Look at every baseline `just visual-update` writes, and record
   what it shows. No unit tests.
2. **Run them** and paste the real output into the notes.
3. **Run the gate**: `bash bin/gate.sh --diff > <scratchpad>/gate.log 2>&1`,
   in the background (Bash's `run_in_background`). Read the verdict from the
   log when it ends.
   - A red lane: fix the cause, rerun its own command until it passes, then
     run one final gate.
   - A lane turned on in this ticket is shown red once (§0). Record that
     run in the notes.
4. **Record pre-existing failures** as pre-existing. Fix them only when the
   operator asks.

## Closeout
- Write the Phase 3 entry in the notes: the proofs, the commands and their
  output, and the gate's summary line.
- Set `status: Phase 3 — Test PASS; ready for Phase 4 — Docs`.
- Resolve all tasks.
- **"Phase 3 PASS, gate green. Run `/pipeline:docs`."**
