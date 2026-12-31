#!/bin/bash
# =============================================================================
# bin/guard-selftest.sh — the guard's contract pin (CONSTITUTION §7).
# =============================================================================
# Plants each case in a scratch repository and holds the guard's answer: 0
# allows, 2 refuses. The gate's `guard` lane runs it. Written for /bin/bash
# 3.2, the shell Claude Code runs hooks under.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
scratch=$(mktemp -d "${TMPDIR:-/tmp}/ignibyte-guard.XXXXXX")
trap 'rm -rf "$scratch"' EXIT

mkdir -p "$scratch/bin" "$scratch/.claude/hooks" "$scratch/docs/planning/pipeline/active" "$scratch/src"
cp "$here/bin/fingerprint.sh" "$scratch/bin/"
cp "$here/.claude/hooks/guard.py" "$scratch/.claude/hooks/"
printf '/docs/planning/\n' > "$scratch/.gitignore"
printf 'fn main() {}\n' > "$scratch/src/main.rs"
git -C "$scratch" init -q -b main
git -C "$scratch" -c user.name=pin -c user.email=pin@example.invalid add -A
git -C "$scratch" -c user.name=pin -c user.email=pin@example.invalid commit -q -m base

failures=0
run=0

# expect <code> <hook> <json> <what>
expect() {
    run=$((run + 1))
    set +e
    printf '%s' "$3" | CLAUDE_PROJECT_DIR=$scratch /usr/bin/python3 "$scratch/.claude/hooks/guard.py" "$2" >/dev/null 2>"$scratch/.git/guard-stderr"
    code=$?
    set -e
    if [ "$code" -ne "$1" ]; then
        failures=$((failures + 1))
        printf 'FAIL %s: expected %s, got %s: %s\n' "$4" "$1" "$code" "$(cat "$scratch/.git/guard-stderr")"
    fi
}

write() { printf '{"tool_input":{"file_path":"%s"}}' "$1"; }
# bash_in <folder> <command>: the command, begun in the folder.
bash_in() { /usr/bin/python3 -c 'import json,sys; print(json.dumps({"cwd":sys.argv[1],"tool_input":{"command":sys.argv[2]}}))' "$1" "$2"; }
bash_cmd() { /usr/bin/python3 -c 'import json,sys; print(json.dumps({"tool_input":{"command":sys.argv[1]}}))' "$1"; }

spec="$scratch/docs/planning/pipeline/active/T.spec.md"
recipes='## Recipes

| Capability | Goal | Recipe | This ticket |
|---|---|---|---|'

# The phase gate (§3, §20).
expect 2 pre-write "$(write "$scratch/src/main.rs")" "gated write with no active spec"
expect 0 pre-write "$(write "$scratch/docs/planning/notes.md")" "planning write"
expect 0 pre-write "$(write "$scratch/README.md")" "README write"
expect 0 pre-write "$(write "/elsewhere/file.rs")" "write outside the repository"
printf -- '---\nstatus: Phase 1 — Plan: in progress\n---\n%s\n| x | build | ignibyte make:x | follows |\n' "$recipes" > "$spec"
expect 2 pre-write "$(write "$scratch/src/main.rs")" "gated write before Plan PASS"
printf -- '---\nstatus: Phase 1 — Plan PASS; ready for Phase 2 — Code\n---\n%s\n| <capability> | | | |\n' "$recipes" > "$spec"
expect 2 pre-write "$(write "$scratch/src/main.rs")" "gated write with a placeholder Recipes row"
printf -- '---\nstatus: Phase 1 — Plan PASS; ready for Phase 2 — Code\n---\n%s\n| none | — | — | no app-facing capability |\n' "$recipes" > "$spec"
expect 0 pre-write "$(write "$scratch/src/main.rs")" "gated write after Plan PASS"
expect 0 pre-write "$(write "src/main.rs")" "relative gated write after Plan PASS"
cp "$spec" "$scratch/docs/planning/pipeline/active/U.spec.md"
expect 2 pre-write "$(write "$scratch/src/main.rs")" "gated write with two active specs"
rm "$scratch/docs/planning/pipeline/active/U.spec.md"

# A feature of several tickets (§3): the pair lists its members once and in
# order. What they are to the board is the planning checker's.
# feature <front matter> <ticket of a Members row>…: the spec, past Plan.
feature() {
    printf -- '---\nstatus: Phase 1 — Plan PASS; ready for Phase 2 — Code\n%s\n---\n%s\n| none | — | — | none |\n\n## Members\n\n| Ticket | What it adds | Stands on |\n|---|---|---|\n' "$1" "$recipes" > "$spec"
    shift
    for member in "$@"; do printf '| %s | a part | none |\n' "$member" >> "$spec"; done
}
both='ticket: TICKET-901
tickets: [TICKET-901, TICKET-902]'
feature "$both" TICKET-901 TICKET-902
expect 0 pre-write "$(write "$scratch/src/main.rs")" "gated write for a feature of two tickets"
feature "$both" TICKET-901
expect 2 pre-write "$(write "$scratch/src/main.rs")" "a feature with a member that has no row"
feature "$both" TICKET-902 TICKET-901
expect 2 pre-write "$(write "$scratch/src/main.rs")" "a feature whose rows are in another order"
feature "$both" TICKET-901 TICKET-902 TICKET-903
expect 2 pre-write "$(write "$scratch/src/main.rs")" "a feature with a row that is no member's"
feature 'ticket: TICKET-901
tickets: [TICKET-901, TICKET-901]' TICKET-901 TICKET-901
expect 2 pre-write "$(write "$scratch/src/main.rs")" "a feature with a member twice"
feature 'ticket: TICKET-902
tickets: [TICKET-901, TICKET-902]' TICKET-901 TICKET-902
expect 2 pre-write "$(write "$scratch/src/main.rs")" "a feature not begun by its own ticket"
feature 'ticket: TICKET-901
tickets: TICKET-901 and TICKET-902' TICKET-901 TICKET-902
expect 2 pre-write "$(write "$scratch/src/main.rs")" "a feature whose list cannot be read"
feature 'ticket: TICKET-901
tickets: [TICKET-901]
tickets: [TICKET-901, TICKET-902]' TICKET-901
expect 2 pre-write "$(write "$scratch/src/main.rs")" "a feature with two lists"
feature 'ticket: TICKET-901
 tickets: [TICKET-901, TICKET-902]' TICKET-901 TICKET-902
expect 2 pre-write "$(write "$scratch/src/main.rs")" "members under a list that is not in its place"
feature 'ticket: TICKET-901
split: [TICKET-902]' TICKET-901 TICKET-902
expect 2 pre-write "$(write "$scratch/src/main.rs")" "a split with no list of who is left"
feature 'ticket: TICKET-901
tickets: [TICKET-901]
split: [TICKET-901]' TICKET-901 TICKET-901
expect 2 pre-write "$(write "$scratch/src/main.rs")" "a member that is left and gone"
feature 'ticket: TICKET-901
tickets: [TICKET-901]
split: [TICKET-902]' TICKET-901
expect 2 pre-write "$(write "$scratch/src/main.rs")" "a split that drops the row of who left"
feature 'ticket: TICKET-901
tickets: [TICKET-901]
split: [TICKET-902]' TICKET-901 TICKET-902
expect 0 pre-write "$(write "$scratch/src/main.rs")" "gated write after a split that leaves one ticket"

# The commit and push walls (§0, §15).
expect 0 pre-bash "$(bash_cmd 'echo hi; ls | wc -l')" "a command that does not commit"
expect 2 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "commit with no receipt"
expect 0 pre-bash "$(bash_cmd 'git -C docs/planning commit -F msg.txt')" "planning commit"
expect 2 pre-bash "$(bash_cmd 'git -C /tmp/other commit -F msg.txt')" "commit in another repository"
printf 'fingerprint %s\n' "$(cd "$scratch" && /bin/bash bin/fingerprint.sh)" > "$scratch/.git/ignibyte-gate-receipt"
expect 0 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "commit matching the receipt"
expect 0 pre-bash "$(bash_cmd 'cd x && git commit -F msg.txt')" "chained commit matching the receipt"
expect 2 pre-bash "$(bash_cmd 'git commit --amend -F msg.txt')" "amend"
expect 2 pre-bash "$(bash_cmd 'git commit --ame -F msg.txt')" "amend by its prefix"
expect 2 pre-bash "$(bash_cmd 'git -c user.name=x commit -F msg.txt')" "commit with another option"
expect 2 pre-bash "$(bash_cmd 'GIT_DIR=/tmp/other git commit -F msg.txt')" "commit with a variable of git's"
printf 'changed\n' > "$scratch/src/new.rs"
expect 2 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "commit after a gated change"
# The same commit, each way round the first word of the first line.
continued='git \
  commit -F m'
for hidden in "git add -A
git commit -F m" "git status # look
git commit -F m" "echo a#b; git commit -F m" "git -c user.name=x commit -F m" \
    "git --no-pager commit -F m" "git --git-dir=.git commit -F m" "git --git-dir .git commit -F m" \
    "GIT_DIR=.git git commit -F m" "git -c alias.x=commit x -F m" "bash -c 'git commit -F m'" \
    "eval 'git commit -F m'" "echo \"\$(git commit -F m)\"" "echo \`git commit -F m\`" "$continued" \
    "git -C docs/planning -C ../.. commit -F m"; do
    expect 2 pre-bash "$(bash_cmd "$hidden")" "hidden commit: $hidden"
done
expect 0 pre-bash "$(bash_cmd 'git -C docs -C planning commit -F m')" "planning commit by two folders"
expect 0 pre-bash "$(bash_cmd 'git --no-pager log -1
git -c color.ui=never status')" "reading with options"
expect 2 pre-bash '["not an object"]' "input the guard fails on"
if (cd "$scratch" && /bin/bash bin/fingerprint.sh nosuch >/dev/null 2>&1); then
    failures=$((failures + 1))
    echo "FAIL a fingerprint of a commit that does not exist"
fi
printf 'changed\n' > "$scratch/CLAUDE.md"
rm "$scratch/src/new.rs"
expect 0 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "commit after an ungated change"
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "push with an active pipeline"
rm "$spec"
expect 0 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "push of the gated HEAD"
expect 0 pre-bash "$(bash_cmd 'git push --porcelain -u origin HEAD:main')" "first push with -u"
expect 2 pre-bash "$(bash_cmd 'git push --force --porcelain origin HEAD:main')" "forced push"
expect 2 pre-bash "$(bash_cmd 'git push origin main')" "push in another form"
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin :main')" "deleting push"
expect 0 pre-bash "$(bash_cmd 'git -C docs/planning push --porcelain origin HEAD:main')" "planning push"

# Another repository is pushed when the list names it, and not otherwise (§15).
other=$(cd "$(mktemp -d "$scratch/.git/other.XXXXXX")" && pwd -P)
git -C "$other" init -q -b main
git -C "$other" -c user.name=pin -c user.email=pin@example.invalid commit -q --allow-empty -m base
git -C "$other" remote add origin git@example.invalid:other.git
ours="git -C $other push --porcelain origin HEAD:main"
expect 2 pre-bash "$(bash_cmd "cd $other && git push --porcelain origin HEAD:main")" "a folder changed before a push"
expect 2 pre-bash "$(bash_in "$other" 'git push --porcelain origin HEAD:main')" "push begun in another folder"
expect 2 pre-bash "$(bash_cmd "$ours")" "push of a repository no list names"
printf '{"%s": {"address": "git@example.invalid:other.git", "branch": "main"}}\n' "$other" > "$scratch/.claude/hooks/pushes.json"
expect 0 pre-bash "$(bash_cmd "$ours")" "push of a listed repository"
expect 0 pre-bash "$(bash_cmd "git -C $other push --porcelain -u origin HEAD:main")" "its first push"
expect 2 pre-bash "$(bash_cmd "git -C $other commit -F m")" "commit in a listed repository"
expect 2 pre-bash "$(bash_cmd "git -C $other push --force --porcelain origin HEAD:main")" "its forced push"
expect 2 pre-bash "$(bash_cmd "git -C $other push origin main")" "its push in another form"
expect 2 pre-bash "$(bash_cmd "git -C $other push --porcelain origin HEAD:side")" "its push to another branch"
expect 0 pre-bash "$(bash_in "$scratch/src" 'git -C docs/planning push --porcelain origin HEAD:main')" "planning push begun in a folder of ours"
git -C "$other" remote set-url --push origin git@example.invalid:elsewhere.git
expect 2 pre-bash "$(bash_cmd "$ours")" "its push to another address"
git -C "$other" remote set-url --push origin git@example.invalid:other.git
printf 'left\n' > "$other/left.txt"
expect 2 pre-bash "$(bash_cmd "$ours")" "its push with a change left uncommitted"
rm "$other/left.txt"
git -C "$other" checkout -q -b side
expect 2 pre-bash "$(bash_cmd "$ours")" "its push from another branch"
rm "$scratch/.claude/hooks/pushes.json"

printf 'changed\n' > "$scratch/src/main.rs"
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "push with uncommitted gated changes"
expect 2 pre-bash "$(bash_cmd 'git commit -F "unterminated')" "a commit the guard cannot read"
expect 2 pre-bash 'not json' "input that is not JSON"

if [ "$failures" -ne 0 ]; then
    printf 'guard-selftest: %s of %s cases failed\n' "$failures" "$run"
    exit 1
fi
printf 'guard-selftest: %s cases passed\n' "$run"
