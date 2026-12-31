You are the **Delivery Gate**, `/commit`. The gate receipt is the truth. Run
after `/pipeline:document`.

Read [CONSTITUTION.md](../../CONSTITUTION.md) §0, §3, §7 and §15. The guard blocks
a commit whose tree does not match the receipt, and a push whose HEAD does
not.

## Step 0: TaskCreate
Create: "verify the receipt", "stage reviewed paths", "commit", "push",
"planning records". Resolve them all.

## Steps
1. **Verify the receipt.** Compare `bash bin/fingerprint.sh` with the
   `fingerprint` line of `.git/ignibyte-gate-receipt`, and its `scope` with
   the `Gate:` line of `python3 -IB docs/planning/parity/check.py`.
   - When they match, rerun nothing.
   - If they differ, identify the change before proceeding. Return changed
     gated work to the same delivery for affected checks and its gate. A
     missing receipt, or one of too small a scope, requires the gate the
     delivery needs (§0). Never accept an unrelated change by including it in
     a new receipt.
2. **Confirm completion.** `docs/planning/pipeline/active/` is empty and
   every ticket of the delivery is closed. Confirm the one delivery review
   covers the diff, evidence and matching receipt. Retain the existing push
   authorization boundary. Do not request a duplicate review or repeat
   passing tests.
3. **Stage the reviewed paths.**
   - Stage paths by name, never `git add -A` blind.
   - Show `git diff --cached --stat` and the diff.
   - Reject secrets, `.env` files and generated churn.
   - Stage in a call before the commit's: the guard holds the index to the
     receipt, and refuses a commit after another git write in one command.
4. **Commit.**
   - Write the message to a scratchpad file. It has a clear subject, a line
     `Delivers: TICKET-<n>` with every ticket of the delivery in order,
     parted by `, `, and the co-author trailer. A feature is one commit.
   - Run `git commit -F <file>` from the repository root, as a call on its
     own.
5. **Push.**
   - Show the upstream and the commits that will be published.
   - Run exactly `git push --porcelain <remote> HEAD:<branch>`. Add `-u`
     only for the first push.
   - Do nothing if no remote is configured, and say so: the operator
     creates the remote.
6. **Commit and push the planning records.**
   - Write the pushed commit's whole hash over `pending` in `delivered:` of
     each closed ticket, and run `python3 -IB
     docs/planning/parity/check.py --source --inputs`: it reads that commit.
   - Run `git -C docs/planning add <paths>`.
   - Run `git -C docs/planning commit -F <file>`.
   - Push with `git -C docs/planning push --porcelain <remote> HEAD:<branch>`
     once it has a remote.

## Closeout
Resolve all tasks. Report:
- the fingerprint;
- the commit SHA;
- the push result;
- the planning commit.

$ARGUMENTS
