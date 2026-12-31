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
   **Say what each check ran on**, in the notes' `## Tested content`: the
   check, `bash bin/fingerprint.sh` as it ran, and why it still holds when the
   content changed afterwards. A check whose inputs changed runs again.
6. **Give each member its results** (§3).
   Add a row to `## Results` for each requirement and check, with the run it
   rests on, who did it and its verdict. A valid observation from Code is
   linked once and not made again. Never change or remove a row: a repair
   adds one. An open comparison gets its row too, `not-run` or `blocked`,
   with its owner.
   Members that cannot finish are split off, from the end. Move them from
   `tickets:` to `split:`, give each of their checks a row, say why in the
   notes, link the notes from their tickets, and leave those open. When
   gated work leaves with them, reopen Code: keep it as a patch in the run
   folder, take it out of the tree, add a `stale` row to each result it
   touches and run those checks again.
7. **Run the gate the plan names once**, for the whole delivery, after the
   rows pass and a fresh check of dedicated targets, exclusive access, cleanup
   and available resources. A check that the plan says is seen in this very
   gate gets its row from it, afterwards. No other required row waits. Proceed
   without a separate release when safe. If ownership is unclear, stop. Run
   `bash bin/gate.sh --diff > <scratchpad>/gate.log 2>&1` for `gate: full`, and
   `--feature` for `gate: feature`, in the background (Bash's
   `run_in_background`). Read the verdict from the log when it ends, and keep
   the log in the run folder: the archive names it.
   - `--feature` refuses, before it takes the old receipt away, when the board
     asks for the full gate or a required result is owed. `--affected` runs the
     affected cases alone for a look. Neither it nor `--fast` stands in for
     the gate.
   - For a red lane, reopen Code. Fix the cause, rerun the affected
     checks and verify the repaired lane. Run the whole gate again.
   - Confirm the green result and a receipt matching `bash bin/fingerprint.sh`.
     Do not repeat a green gate on unchanged content for review.
   - Never run two cargo commands at once, and never kill one.
   - Run `python3 -IB docs/planning/parity/check.py --tested`
     once the last rows are in, before the status says Test PASS. It names a
     required check that is missing or is no pass.
8. **Record pre-existing failures** as pre-existing. Fix them only when the
   operator asks.

## Closeout
- Write the Phase 3 entry in the notes: each check with its command, output
  and verdict, what was started and stopped, and the gate's summary line.
- Set `status: Phase 3 — Test PASS; ready for Phase 4 — Document`, only when
  every required check of every member is a pass and the gate is green.
- Resolve all tasks.
- Continue to `/pipeline:document` without an intermediate approval.
