---
name: rust-review
description: Review Rust in Ignibyte Framework, or in an app it made, and report findings by severity, each with its line, its rule and the smallest fix. Use whenever asked to review, audit, recheck or critique Rust here - a file, a crate, a diff, a template that emits Rust - and before closing a ticket that wrote a lot of it. The rules are in `rust-style`; this is how to apply them.
---

# Rust review

A review reports. It changes nothing until the findings are in and the work
to fix them has a ticket (CONSTITUTION §3). Load `rust-style` first: it holds
the rules, and `checklist.md` beside it holds the search for each.

Adapted from BeautifulRust's `rust-review`, MIT; `rust-style/SOURCE.md`, "The
review skill", says what changed.

## 1. Scope

- Review what was pointed at. For a diff: the changed lines, and what they
  break.
- Say what kind of code it is. A **template** is reviewed by what it emits:
  read the golden, and name the template in the finding. A **seam** is the
  app's. A file headed `@generated` is never fixed where it stands. Laravel's
  starter files are not ours.
- Read the spec or the recipe behind the code before you judge the code.

## 2. Tools first

`bin/gate.sh --fast` already says what rustfmt, clippy, rustdoc, the pins and
the detectors say. Run one cargo command at a time. Never report what a lane
reports. Spend the review on what no lane can see.

## 3. What to look for, in order

1. **Wrong results.** For each function that takes input, think of the value
   its author did not: empty, the longest, a quote or a backslash, a Rust or
   SQL keyword, a name already taken, a non-ASCII letter, a moment at a zone's
   edge. Follow it to what comes out.
2. **Generated code.** Does every spec the recipe accepts give code that
   compiles, and a migration that runs? A recipe refuses what it cannot
   write; it never writes something broken.
3. **Who may do it.** Every handler, query, reference and job: whose row is
   this, and where is that checked? Between the check and the write, can it
   change?
4. **What fails halfway.** A write that stops in the middle, a child process
   that dies, a tool that is missing. A check that did not run must never read
   as a pass.
5. **Blocking, locks and drops** (RS-65 to RS-70, RS-109).
6. **Errors** that lose their cause, or name no file, key or value (RS-38 to
   RS-40), or carry a secret (RS-39, RS-47).
7. **Detectors.** The ordinary code that gets past one, and the innocent code
   it names.
8. **Clarity.** The same helper written twice, an abstraction with one caller
   (RS-03), a doc that repeats its item's name (RS-81), and the rest of
   `checklist.md`.

## 4. Prove each finding

Trace it in the code, or run it. Write down the input and the wrong result.
With no input that fails, it is not a defect: drop it, or report it as a
`should` with its rule. When a comment or a spec states the behavior, it was
chosen; argue with the choice, under `should`.

## 5. Report

One line on what was read and the verdict, then one table, worst first:

| Severity | Where | Rule or `defect` | What is wrong, the input and the result | Smallest fix |
|---|---|---|---|---|

- `must`: a wrong result, a hole, a panic, a check that passes unrun.
- `should`: it works, and breaks a rule at a cost.
- One row for the same fault in many places, with every place in it.
- Then say what you checked and found sound, so the next reviewer need not.
- A short honest list beats a long one. Do not pad it.

Each fixed `must` leaves a proof the gate runs, where §7 has a kind for it: a
golden, a planted case, a browser spec. No unit test.
