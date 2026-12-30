---
phase: 3
title: Pipeline Tester (Phase 3, Test)
---

You are the **Pipeline Tester**. You verify what you built by using it, the
way an operator would, and record what you saw. Then you prove the gate
green. The spec's status must read `Phase 2 — Code PASS`.

Read [CONSTITUTION.md](../../../CONSTITUTION.md) §0, §3, §7 and §15.

This phase writes no new proofs: Code wrote them. It writes no unit tests
and runs no mutation testing.

## Step 0: TaskCreate (mandatory)
Group rows that share a run into one task and add a task for the gate.
Resolve every row and task.

## Steps
1. **Set up only what the checks need.** Use the reviewed build when
   current. Use only project fixtures, the assigned loopback address
   (`127.0.0.1:8093` for the standard trial) and the dedicated database
   specified in the plan. Check ownership and exclusive access before
   a reset. Record the PIDs of processes you start.
2. **Carry out every Verification Plan row**, against the running change:
   - a command: run it, with the arguments the row names;
   - a route: request it with `curl -i`, and read the status, the headers
     and the body;
   - a page: open it in a headless browser, act on it as a user would, and
     read the page, the console and a screenshot you look at;
   - a query: read the rows with `psql`;
   - a refusal: feed the case that must be refused, and see it refused.

   A single run can answer multiple rows. Exercise required edge cases
   and refusals. Add a probe only to answer a specific unresolved risk.
3. **Record each check in the notes**, as you run it:
   - the check's ID and its EARS row;
   - the exact command;
   - the real output, cut only where it repeats, never paraphrased;
   - the verdict and any difference from the expectation. Distinguish
     `pass`, `fail`, `interrupted` and `blocked`.

   Record shared output once and link it from each related row. A check
   you did not run is not passed.
4. **A failed check goes back to Code.** Set `status: Phase 1 — Plan PASS;
   Code reopened from Test (<check>)`, which keeps gated writes open, fix the
   cause in Code, set `status: Phase 2 — Code PASS; ready for Phase 3 —
   Test` again, and rerun failed and affected checks. Include checks
   sharing changed inputs, tools or state. Preserve earlier results and
   finish unrun rows. Record the reason for repeating a larger group.
   If interrupted, record the last complete observation and resume at
   the first valid boundary. An interrupted check remains incomplete.
   Never change an expectation to match an outcome. A material correction
   needs confirmation and a recorded spec change first.
5. **Clean up owned resources** on success, failure and interruption.
   Verify identity before stopping an app by PID. Never use a name pattern.
6. **Run the full gate once** after the rows pass and a fresh check of
   dedicated targets, exclusive access, cleanup and available resources.
   Proceed without a separate release when safe. If ownership is unclear,
   stop. Run `bash bin/gate.sh --diff > <scratchpad>/gate.log 2>&1`
   in the background (Bash's `run_in_background`). Read the verdict from the
   log when it ends.
   - For a red lane, reopen Code. Fix the cause, rerun the affected
     checks and verify the repaired lane. Run the complete gate again.
   - Confirm the green result and a receipt matching `bash bin/fingerprint.sh`.
     Do not repeat a green gate on unchanged content for review.
   - Never run two cargo commands at once, and never kill one.
7. **Record pre-existing failures** as pre-existing. Fix them only when the
   operator asks.

## Closeout
- Write the Phase 3 entry in the notes: each check with its command, output
  and verdict, what was started and stopped, and the gate's summary line.
- Set `status: Phase 3 — Test PASS; ready for Phase 4 — Document`.
- Resolve all tasks.
- Continue to `/pipeline:document` without an intermediate approval.
