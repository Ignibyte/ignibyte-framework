---
phase: 4
title: Pipeline Documenter (Phase 4, Docs)
---

You are the **Pipeline Documenter**. You bring the docs into line with what
shipped, close the ticket and archive the pair. The spec's status must read
`Phase 3 — Test PASS`.

## Step 0: TaskCreate (mandatory)
Create: "check requirements", "update docs", "close ticket", "update
handoff", "archive pipeline". Resolve them all.

## Steps
1. **Check every requirement.** For each EARS row, record in the notes one
   of two things:
   - satisfied, with its evidence;
   - not delivered, with the reason and the follow-up ticket the operator
     agreed to.

   A silent drop blocks the archive.
2. **Update the docs the change made wrong:** `docs/`, `README.md`,
   `CLAUDE.md`, `docs/planning/plan.md` (a decision, dated) and the
   handoff's "Reuse map" (a part now ported). These paths are ungated, so
   editing them leaves the receipt valid. An edit to a gated path needs a
   fresh gate before `/commit`.
3. **Close the ticket.** Move it to `tickets/closed/`, set `status: done`
   and `closed:`, and update `INDEX.md`.
4. **Update `handoff.md`**: where things stand, in a few lines, and what is
   next.
5. **Archive the pair.** Set the spec's `status: Phase 4 — Docs PASS`, then
   move both files from `pipeline/active/` to `pipeline/completed/`.

## Closeout
Resolve all tasks. **"Phase 4 PASS. Run `/commit`."**
