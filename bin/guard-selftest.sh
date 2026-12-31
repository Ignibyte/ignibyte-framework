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
cp "$here/bin/delivery.py" "$scratch/bin/"
cp "$here/.claude/hooks/guard.py" "$scratch/.claude/hooks/"
own='".": {"address": "git@example.invalid:ours.git", "branch": "main"}'
printf '{%s}\n' "$own" > "$scratch/.claude/hooks/pushes.json"
printf '/docs/planning/\n' > "$scratch/.gitignore"
printf 'fn main() {}\n' > "$scratch/src/main.rs"
git -C "$scratch" init -q -b main
git -C "$scratch" -c user.name=pin -c user.email=pin@example.invalid add -A
git -C "$scratch" -c user.name=pin -c user.email=pin@example.invalid commit -q -m base
git -C "$scratch" remote add origin git@example.invalid:ours.git
sealed="$scratch/.git/ignibyte-gate-receipt"

failures=0
run=0

# expect <code> <hook> <json> <what>
expect() {
    run=$((run + 1))
    set +e
    printf '%s' "$3" | CLAUDE_PROJECT_DIR=$scratch /usr/bin/python3 "$scratch/.claude/hooks/guard.py" "$2" >/dev/null 2>"$scratch/.git/guard-stderr"
    code=$?
    set -e
    # A refusal of what could not be judged is no refusal of the planted fault.
    if [ "$code" -ne "$1" ] || grep -q 'could not be judged' "$scratch/.git/guard-stderr"; then
        failures=$((failures + 1))
        printf 'FAIL %s: expected %s, got %s: %s\n' "$4" "$1" "$code" "$(cat "$scratch/.git/guard-stderr")"
    fi
}

write() { printf '{"tool_input":{"file_path":"%s"}}' "$1"; }
# bash_in <folder> <command>: the command, begun in the folder.
bash_in() { /usr/bin/python3 -c 'import json,sys; print(json.dumps({"cwd":sys.argv[1],"tool_input":{"command":sys.argv[2]}}))' "$1" "$2"; }
bash_cmd() { /usr/bin/python3 -c 'import json,sys; print(json.dumps({"tool_input":{"command":sys.argv[1]}}))' "$1"; }

# A receipt as bin/gate.sh writes one, told here by hand: this pins its form.
first="shell guard secrets typos fmt clippy doc pins deny proofs drift detectors surface trace tsc lint likeness"
seal() {
    {
        printf 'fingerprint %s\n' "$(cd "$scratch" && /bin/bash bin/fingerprint.sh)"
        printf 'head %s\n' "$(git -C "$scratch" rev-parse HEAD)"
        printf 'written 2026-12-31T00:00:00Z\n'
        if [ "$1" = full ]; then
            printf 'scope full\nlanes %s app scenarios browser receipt\n' "$first"
        else
            printf 'scope feature\nlanes %s affected receipt\n' "$first"
            printf 'tickets TICKET-901, TICKET-902\nsection PAR-90\nplan %s\n' "$plan"
            printf 'case browser functional/one.spec.ts\n'
            printf 'result 901/REQ-001 901/V-1 %s\nresult 902/REQ-001 902/V-1 %s\n' "$proof" "$proof"
            printf 'ran 901/V-1 %s %s\nran 902/V-1 %s %s\n' "$proof" "$why" "$proof" "$why"
        fi
    } > "$sealed"
}
plan=$(printf 'a%.0s' $(seq 64))
proof=$(printf 'b%.0s' $(seq 64))
why=$(printf 'only words changed since' | sha256sum | cut -d ' ' -f 1)
staged_all() { git -C "$scratch" add -A; }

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
seal full
expect 0 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "commit matching the receipt"
expect 0 pre-bash "$(bash_cmd 'cd x && git commit -F msg.txt')" "chained commit matching the receipt"
# broken <what> <sed expression>…: a full receipt, spoiled, is no authority.
broken() {
    what=$1
    shift
    seal full
    sed "$@" "$sealed" > "$sealed.new"
    mv "$sealed.new" "$sealed"
    expect 2 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "a receipt $what"
}
broken "with no scope, as before 191" -e '/^scope /d' -e '/^lanes /d'
broken "with its scope twice" -e 's/^scope full$/scope full\
scope full/'
broken "of a scope nobody knows" -e 's/^scope full$/scope most/'
broken "a lane short" -e 's/ app scenarios/ scenarios/'
broken "with its lanes in another order" -e 's/shell guard/guard shell/'
broken "of the lanes of a feature that calls itself full" -e 's/app scenarios browser/affected/'
broken "with a line of its own making" -e 's/^scope full$/scope full\
waived app/'
broken "with a full one's lines and a ticket" -e 's/^scope full$/scope full\
tickets TICKET-901/'
broken "with no moment" -e '/^written /d'
broken "of a day that never was" -e 's/^written .*/written 2026-02-31T00:00:00Z/'
broken "of another change's parent" -e "s/^head .*/head $(printf 'c%.0s' $(seq 40))/"
broken "of another tree" -e "s/^fingerprint .*/fingerprint $plan/"
printf 'fingerprint' > "$sealed"
expect 2 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "a receipt cut short"
seal full
expect 2 pre-bash "$(bash_cmd 'git commit --amend -F msg.txt')" "amend"
expect 2 pre-bash "$(bash_cmd 'git commit -F msg.txt src/main.rs')" "a commit of one path"
expect 2 pre-bash "$(bash_cmd 'git commit -a -F msg.txt')" "a commit that stages"
expect 2 pre-bash "$(bash_cmd 'git commit -m said')" "a message in the command"
expect 2 pre-bash "$(bash_cmd 'git add -A && git commit -F msg.txt')" "staged and committed in one command"
expect 0 pre-bash "$(bash_cmd 'git status && git commit -F msg.txt')" "looked at and committed in one command"
# What is staged is judged apart from what lies in the tree.
printf 'staged\n' > "$scratch/src/main.rs"
staged_all
printf 'fn main() {}\n' > "$scratch/src/main.rs"
expect 2 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "another index than the tree the gate ran on"
staged_all
expect 0 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "the index put right"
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
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "push of what was there before the gate"
printf 'delivered\n' > "$scratch/src/main.rs"
seal full
staged_all
expect 0 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "the delivery's commit"
pinned() { git -C "$scratch" -c user.name=pin -c user.email=pin@example.invalid "$@"; }
base=$(git -C "$scratch" rev-parse HEAD)
pinned commit -q -m 'One

Delivers: TICKET-901, TICKET-902'
expect 2 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "a second commit on the same receipt"
expect 0 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "push of the gated HEAD"
seen() { git -C "$scratch" update-ref refs/remotes/origin/main "$1"; }
seen "$base"
expect 0 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "push of the one commit on what was published"
expect 0 pre-bash "$(bash_cmd 'git push --porcelain -u origin HEAD:main')" "first push with -u"
expect 2 pre-bash "$(bash_cmd 'git push --force --porcelain origin HEAD:main')" "forced push"
expect 2 pre-bash "$(bash_cmd 'git push origin main')" "push in another form"
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin :main')" "deleting push"
expect 0 pre-bash "$(bash_cmd 'git -C docs/planning push --porcelain origin HEAD:main')" "planning push"
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:side')" "push to another branch of ours"
expect 2 pre-bash "$(bash_cmd 'git commit -F m && git push --porcelain origin HEAD:main')" "committed and pushed in one command"
git -C "$scratch" remote set-url --push origin git@example.invalid:elsewhere.git
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "push of ours to another address"
git -C "$scratch" remote set-url --push origin git@example.invalid:ours.git
# A stale full receipt: the same content in a commit made on another.
one=$(git -C "$scratch" rev-parse HEAD)
pinned commit -q --allow-empty -m 'Two'
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "push of two commits on one receipt"
seal full
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "a full receipt made after the commit it is to publish"
git -C "$scratch" reset -q "$base"
staged_all
seal full
git -C "$scratch" reset -q --soft "$one"

# A feature's receipt is enough for its own delivery, when planning says so again (§0, §3).
mkdir -p "$scratch/docs/planning/parity" "$scratch/tests/browser/functional"
cat > "$scratch/docs/planning/parity/check.py" <<'EOF'
import pathlib, sys
said = pathlib.Path(__file__).with_name("said.json")
if sys.argv[1:] != ["--authority"] or not said.is_file():
    raise SystemExit("Check failed — a planted fault")
print(said.read_text())
EOF
# says <python expression that changes `said`>…: what the planted planning answers.
says() {
    /usr/bin/python3 -IBc '
import json, sys
said = {"tickets": ["TICKET-901", "TICKET-902"], "state": "pending", "status": "Phase 4 — Document PASS",
        "section": "PAR-90", "requires": "feature", "gate": "feature", "why": "TICKET-903 is open", "plan": sys.argv[2],
        "cases": ["browser functional/one.spec.ts"], "told": "", "owed": [],
        "required": [["901/REQ-001", "901/V-1"], ["902/REQ-001", "902/V-1"]],
        "passed": [["901/REQ-001", "901/V-1", sys.argv[3]], ["902/REQ-001", "902/V-1", sys.argv[3]]],
        "ran": {one: [sys.argv[3], "only words changed since"] for one in ("901/V-1", "902/V-1")}}
for change in sys.argv[4:]:
    exec(change)
open(sys.argv[1], "w").write(json.dumps(said))' "$scratch/docs/planning/parity/said.json" "$plan" "$proof" "$@"
}
told="$scratch/.git/message.txt"
printf 'One\n\nDelivers: TICKET-901, TICKET-902\n' > "$told"
git -C "$scratch" reset -q --soft "$base"
short="git commit -F $told"
says
seal feature
expect 0 pre-bash "$(bash_cmd "$short")" "a feature's commit on its own receipt"
# held <why> <change of what planning says>…: the same receipt, and another delivery.
held() {
    what=$1
    shift
    says "$@"
    expect 2 pre-bash "$(bash_cmd "$short")" "a feature's receipt $what"
}
held "where the board made it a milestone since" 'said.update(requires="full", why="it ends PAR-90")'
held "where the plan asks for the full gate" 'said.update(gate="full")'
held "before the delivery is closed" 'said.update(state="active")'
held "for other tickets" 'said.update(tickets=["TICKET-901"])'
held "in another section" 'said.update(section="PAR-91")'
held "on another plan" 'said.update(plan="d" * 64)'
held "with other affected cases" 'said.update(cases=["audit"])'
held "with a result that is no pass any more" 'said.update(owed=["901/REQ-001 901/V-1 is stale"])'
held "with evidence of other bytes" 'said["passed"][0][2] = "e" * 64'
held "with a check required since" 'said["required"].append(["902/REQ-002", "902/V-2"])'
held "with a check required since, and passed" 'said["required"].append(["902/REQ-002", "902/V-1"]); said["passed"].append(["902/REQ-002", "902/V-1", "b" * 64])'
held "with a check that ran on other content" 'said["ran"]["902/V-1"][0] = "e" * 64'
held "with another reason why a check holds" 'said["ran"]["902/V-1"][1] = "it is close enough"'
held "with a check nobody says the content of" 'said["ran"].pop("902/V-1")'
held "with a key missing from what planning says" 'said.pop("plan")'
says 'said["passed"].append(["901/REQ-001", "901/V-1", "f" * 64])'
expect 0 pre-bash "$(bash_cmd "$short")" "a feature's receipt with later evidence beside its own"
printf 'not json' > "$scratch/docs/planning/parity/said.json"
expect 2 pre-bash "$(bash_cmd "$short")" "a feature's receipt with an answer that cannot be read"
rm "$scratch/docs/planning/parity/said.json"
expect 2 pre-bash "$(bash_cmd "$short")" "a feature's receipt where planning does not hold"
mv "$scratch/docs/planning/parity" "$scratch/.git/parity"
expect 2 pre-bash "$(bash_cmd "$short")" "a feature's receipt with no planning there"
seal full
expect 0 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "a full receipt with no planning there"
mv "$scratch/.git/parity" "$scratch/docs/planning/parity"
says
for spoiled in '/^result /d' '/^result 902/d' 's/^result 902.*/&\n&/' 's/^result 902/result 903/' '/^ran /d' '/^ran 902/d' \
    's/^ran 902.*/&\n&/' 's/^ran 902/ran 901/' '/^tickets /d' 's/^section .*/section none/' 's/affected receipt/receipt/' 's/^scope feature/scope full/'; do
    seal feature
    sed -e "$spoiled" "$sealed" > "$sealed.new"
    mv "$sealed.new" "$sealed"
    expect 2 pre-bash "$(bash_cmd "$short")" "a feature's receipt after $spoiled"
done
seal feature
expect 2 pre-bash "$(bash_cmd 'git commit -F msg.txt')" "a feature's message by half a path"
printf 'One\n\nDelivers: TICKET-901\n' > "$told"
expect 2 pre-bash "$(bash_cmd "$short")" "a feature's message that names one ticket of two"
printf 'One\n\nDelivers: TICKET-901, TICKET-902\n' > "$told"
pinned commit -q -F "$told"
expect 0 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "a feature's push"
for spoiled in '/^result 902/d' 's/^result 902.*/&\n&/' '/^ran 902/d' 's/^ran 902.*/&\n&/'; do
    cp "$sealed" "$sealed.whole"
    sed -e "$spoiled" "$sealed.whole" > "$sealed"
    expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "a feature's push after $spoiled"
    mv "$sealed.whole" "$sealed"
done
says 'said["passed"].append(["902/REQ-001", "902/V-1", "f" * 64])'
expect 0 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "a feature's push with later evidence beside its own"
says 'said["ran"]["902/V-1"][1] = "it is close enough"'
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "a feature's push with another reason why a check holds"
says 'said.update(requires="full", why="it ends PAR-90")'
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "a feature's push where the board made it a milestone since"
says
git -C "$scratch" update-ref -d refs/remotes/origin/main
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "a feature's push to where nothing was seen"
seen "$one"
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "a feature's push past another commit"
seen "$base"
mkdir -p "$(dirname "$spec")"
printf -- '---\nstatus: Phase 1\n---\n' > "$spec"
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "a feature's push with an active pipeline"
rm "$spec"
git -C "$scratch" reset -q --soft "$base"
pinned commit -q -m 'Another'
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "a feature's push with another message"

# Another repository is pushed when the list names it, and not otherwise (§15).
other=$(cd "$(mktemp -d "$scratch/.git/other.XXXXXX")" && pwd -P)
git -C "$other" init -q -b main
git -C "$other" -c user.name=pin -c user.email=pin@example.invalid commit -q --allow-empty -m base
git -C "$other" remote add origin git@example.invalid:other.git
ours="git -C $other push --porcelain origin HEAD:main"
expect 2 pre-bash "$(bash_cmd "cd $other && git push --porcelain origin HEAD:main")" "a folder changed before a push"
expect 2 pre-bash "$(bash_in "$other" 'git push --porcelain origin HEAD:main')" "push begun in another folder"
expect 2 pre-bash "$(bash_cmd "$ours")" "push of a repository no list names"
printf '{%s, "%s": {"address": "git@example.invalid:other.git", "branch": "main"}}\n' "$own" "$other" > "$scratch/.claude/hooks/pushes.json"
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
printf '{%s}\n' "$own" > "$scratch/.claude/hooks/pushes.json"

seal full
printf 'changed\n' > "$scratch/src/main.rs"
expect 2 pre-bash "$(bash_cmd 'git push --porcelain origin HEAD:main')" "push with uncommitted gated changes"
expect 2 pre-bash "$(bash_cmd 'git commit -F "unterminated')" "a commit the guard cannot read"
expect 2 pre-bash 'not json' "input that is not JSON"

if [ "$failures" -ne 0 ]; then
    printf 'guard-selftest: %s of %s cases failed\n' "$failures" "$run"
    exit 1
fi
printf 'guard-selftest: %s cases passed\n' "$run"
