---
phase: 3
title: Pipeline Tester (Phase 3, Test)
---

You are the **Pipeline Tester**. You verify what you built by using it, the
way an operator would, and record what you saw. Then you prove the gate
green. The spec's status must read `Phase 2 — Code PASS`.

Read [CONSTITUTION.md](../../../CONSTITUTION.md) §0, §7 and §15.

This phase writes no new proofs: Code wrote them. It writes no unit tests
and runs no mutation testing.

## Step 0: TaskCreate (mandatory)
Create one task per row of the spec's Verification Plan, plus "run the
gate". Resolve them all.

## Steps
1. **Set up what the checks need.** Build the binary, start the app in the
   background with `exec` (record its PID, stop it with `kill -TERM <pid>`,
   never by a name pattern), migrate the database, sign in. Use only this
   project's port (`127.0.0.1:8093`) and its own database container.
2. **Carry out every Verification Plan row**, against the running change:
   - a command: run it, with the arguments the row names;
   - a route: request it with `curl -i`, and read the status, the headers
     and the body;
   - a page: open it in a headless browser, act on it as a user would, and
     read the page, the console and a screenshot you look at;
   - a query: read the rows with `psql`;
   - a refusal: feed the case that must be refused, and see it refused.

   Also try what the row does not name but a user would: an empty input, a
   second user's row, a repeat of the same request.
3. **Record each check in the notes**, as you run it:
   - the check's ID and its EARS row;
   - the exact command;
   - the real output, cut only where it repeats, never paraphrased;
   - the verdict: `pass`, or `fail` with what differed from the
     expectation.

   A check you did not run is not passed.
4. **A failed check goes back to Code.** Set `status: Phase 1 — Plan PASS;
   Code reopened from Test (<check>)`, which keeps gated writes open, fix the
   cause in Code, set `status: Phase 2 — Code PASS; ready for Phase 3 —
   Test` again, and rerun every check from the first.
   Never edit the expectation to match the result, unless the operator
   agrees the spec was wrong. Then fix the spec first, and record why.
5. **Stop what you started**: the app, by its PID.
6. **Run the gate**: `bash bin/gate.sh --diff > <scratchpad>/gate.log 2>&1`,
   in the background (Bash's `run_in_background`). Read the verdict from the
   log when it ends.
   - A red lane: fix the cause, rerun its own command until it passes, then
     run one final gate. A fix to gated code reruns the checks it touches.
   - Never run two cargo commands at once, and never kill one.
7. **Record pre-existing failures** as pre-existing. Fix them only when the
   operator asks.

## Closeout
- Write the Phase 3 entry in the notes: each check with its command, output
  and verdict, what was started and stopped, and the gate's summary line.
- Set `status: Phase 3 — Test PASS; ready for Phase 4 — Document`.
- Resolve all tasks.
- **"Phase 3 PASS, every check verified, gate green. Run
  `/pipeline:document`."**
