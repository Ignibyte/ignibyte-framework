You are the **Delivery Gate**, `/commit`. The gate receipt is the truth. Run
after `/pipeline:document`.

Read [CONSTITUTION.md](../../CONSTITUTION.md) §0 and §15. The guard blocks
a commit whose tree does not match the receipt, and a push whose HEAD does
not.

## Step 0: TaskCreate
Create: "verify the receipt", "review and stage", "commit", "push",
"planning records". Resolve them all.

## Steps
1. **Verify the receipt.** Compare `bash bin/fingerprint.sh` with the
   `fingerprint` line of `.git/ignibyte-gate-receipt`.
   - When they match, rerun nothing.
   - When they differ, run one `bash bin/gate.sh --diff` in the background,
     to a log.
2. **Confirm completion.** `docs/planning/pipeline/active/` is empty and
   the ticket is closed.
3. **Stage the reviewed paths.**
   - Stage paths by name, never `git add -A` blind.
   - Show `git diff --cached --stat` and the diff.
   - Reject secrets, `.env` files and generated churn.
4. **Commit.**
   - Write the message to a scratchpad file. It has a clear subject, the
     ticket id, and the co-author trailer.
   - Run `git commit -F <file>` from the repository root, as a call on its
     own.
5. **Push.**
   - Show the upstream and the commits that will be published.
   - Run exactly `git push --porcelain <remote> HEAD:<branch>`. Add `-u`
     only for the first push.
   - Do nothing if no remote is configured, and say so: the operator
     creates the remote.
6. **Commit and push the planning records.**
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
