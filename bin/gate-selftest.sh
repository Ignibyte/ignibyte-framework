#!/bin/bash
# =============================================================================
# bin/gate-selftest.sh — the gate's contract pin (CONSTITUTION §0, §7).
# =============================================================================
# Runs the real bin/gate.sh and bin/delivery.py in scratch repositories whose
# programs only answer: cargo, npm and the others are one script that says
# what it was asked, and fails where a case has planted a failure. It shows
# what a run's receipt follows from, and nothing about any lane's own work.
# The gate's `guard` lane runs it. Each case has a repository of its own, so
# some run at once. Written for /bin/bash 3.2.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
scratch=$(mktemp -d "${TMPDIR:-/tmp}/ignibyte-gate-pin.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
AT_ONCE=6

first="shell guard secrets typos fmt clippy doc pins deny proofs drift detectors surface trace tsc lint likeness"

# --- The repository each case has a copy of -------------------------------------------------------
base="$scratch/base"
mkdir -p "$base/bin" "$base/.claude/hooks" "$base/docs/planning/parity" "$base/src" "$base/trial/entities" "$base/trial/src/page" \
    "$base/trial/tests/product/do-thing" "$base/tests/browser/functional" "$base/tests/browser/visual"
cp "$here/bin/gate.sh" "$here/bin/delivery.py" "$here/bin/fingerprint.sh" "$here/bin/tools.sh" "$base/bin/"
cp "$here/.claude/hooks/guard.py" "$base/.claude/hooks/"
printf '/docs/planning/\n__pycache__/\n' > "$base/.gitignore"
for file in Cargo.toml src/lib.rs trial/package.json trial/src/page/draw.rs tests/browser/package.json \
    tests/browser/functional/one.spec.ts tests/browser/visual/pages.spec.ts trial/tests/product/do-thing/well.spec.ts; do
    printf 'as it was\n' > "$base/$file"
done
cat > "$base/bin/env.sh" <<'EOF'
export FIXTURE="$PWD"
export PATH="$PWD/.git/stub:/usr/local/bin:/usr/bin:/bin"
EOF
for name in guard-selftest gate-selftest proofs new-app renderer trial; do
    cat > "$base/bin/$name.sh" <<'EOF'
#!/bin/bash
exec "$FIXTURE/.git/stub/answer" "$(basename "$0")" "$@"
EOF
done
git -C "$base" init -q -b main
pinned() {
    folder=$1
    shift
    git -C "$folder" -c user.name=pin -c user.email=pin@example.invalid "$@"
}
mkdir "$base/.git/stub"
cat > "$base/.git/stub/answer" <<'EOF'
#!/bin/bash
# Says what it was asked. Fails when that matches the line of `red`, says that nothing
# ran when it matches `empty`, and does what `during` says as the docs are built.
asked="$(basename "$0") $*"
asked=${asked#answer }
echo "$asked" >> "$FIXTURE/.git/calls"
matches() { [ -f "$FIXTURE/.git/$1" ] && printf '%s\n' "$asked" | grep -qE -f "$FIXTURE/.git/$1"; }
case "$asked" in "cargo doc"*) [ ! -f "$FIXTURE/.git/during" ] || (cd "$FIXTURE" && . .git/during) ;; esac
# As Playwright does: after a space, that option takes every word that follows.
case "$asked" in *"playwright test --project "*) echo "planted: Project(s) not found"; exit 1 ;; esac
if matches red; then echo "planted: $asked"; exit 1; fi
if matches empty; then echo "  0 passed (1ms)"; exit 0; fi
echo "  1 passed (1ms)"
EOF
chmod +x "$base/.git/stub/answer"
for name in cargo shellcheck gitleaks typos npm npx node docker rustup elan; do ln -s answer "$base/.git/stub/$name"; done
cat > "$base/docs/planning/parity/check.py" <<'EOF'
import pathlib, sys
said = pathlib.Path(__file__).with_name("said.json")
if sys.argv[1:] != ["--authority"] or not said.is_file():
    raise SystemExit("Check failed — a planted fault")
print(said.read_text())
EOF
cat > "$base/.git/says.py" <<'EOF'
import json, sys
said = {"tickets": ["TICKET-901", "TICKET-902"], "state": "active", "status": "Phase 2 — Code PASS; ready for Phase 3 — Test",
        "section": "PAR-90", "requires": "feature", "gate": "feature", "why": "TICKET-903 is open", "plan": "a" * 64,
        "cases": ["browser functional/one.spec.ts", "scenarios do-thing/well"], "told": "", "owed": [],
        "required": [["901/REQ-001", "901/V-1"], ["902/REQ-001", "902/V-1"]],
        "passed": [["901/REQ-001", "901/V-1", "b" * 64], ["902/REQ-001", "902/V-1", "b" * 64]],
        "ran": {one: ["c" * 64, "only words changed since"] for one in ("901/V-1", "902/V-1")}}
for change in sys.argv[2:]:
    exec(change)
with open(sys.argv[1], "w") as file:
    json.dump(said, file)
EOF
pinned "$base" add -A
pinned "$base" commit -q -m base
/usr/bin/python3 -IB "$base/.git/says.py" "$base/docs/planning/parity/said.json"
# The delivery's change, and an older receipt that a refused run must leave.
printf 'changed\n' > "$base/src/lib.rs"
printf 'an older receipt\n' > "$base/.git/ignibyte-gate-receipt"

# --- What a case may say --------------------------------------------------------------------------
# Each case runs in its own copy, `$here_now`, and puts what is wrong on stdout.
wrong() { echo "$*"; }
# gate <exit> <argument>…: runs the gate, and keeps its log.
gate() {
    wanted=$1
    shift
    code=0
    /bin/bash "$here_now/bin/gate.sh" "$@" > "$here_now/.git/log" 2>&1 || code=$?
    [ "$code" -eq "$wanted" ] || wrong "exit $code, not $wanted: $(tail -n 3 "$here_now/.git/log" | tr '\n' ' ')"
}
said() { grep -qF -- "$1" "$here_now/.git/log" || wrong "did not say \`$1\`: $(tail -n 3 "$here_now/.git/log" | tr '\n' ' ')"; }
asked() { grep -qF -- "$1" "$here_now/.git/calls" || wrong "did not ask \`$1\`"; }
never() { if grep -qE -- "$1" "$here_now/.git/calls" 2>/dev/null; then wrong "asked \`$1\`"; fi; }
sealed="ignibyte-gate-receipt"
none() { [ ! -e "$here_now/.git/$sealed" ] || wrong "there is a receipt"; }
kept() { grep -qx 'an older receipt' "$here_now/.git/$sealed" 2>/dev/null || wrong "the older receipt is gone"; }
has() { grep -qxF -- "$1" "$here_now/.git/$sealed" 2>/dev/null || wrong "the receipt has no \`$1\`"; }
says() { /usr/bin/python3 -IB "$here_now/.git/says.py" "$here_now/docs/planning/parity/said.json" "$@"; }
red() { printf '%s\n' "$1" > "$here_now/.git/red"; }
judged() {
    code=0
    (cd "$here_now" && /usr/bin/python3 -IB bin/delivery.py "$@") > "$here_now/.git/log" 2>&1 || code=$?
}

# --- The cases ------------------------------------------------------------------------------------
# A lane that is red, in either gate that writes a receipt, leaves none.
lane_red() {
    red "$2"
    gate 1 --feature
    said "gate-result: $1 failed"
    said "gate-summary: red: $1 ("
    none
}
full_lane_red() {
    red "$2"
    gate 1 --diff
    said "gate-result: $1 failed"
    none
}
seals() { said "gate-seal: $1 $(cd "$here_now" && /bin/bash bin/fingerprint.sh) $(git -C "$here_now" rev-parse HEAD) $(sha256sum "$here_now/.git/$sealed" | cut -d ' ' -f 1)"; }
full_green() {
    gate 0 --diff
    seals full
    said "gate-summary: green (21 passed)"
    has "scope full"
    has "lanes $first app scenarios browser receipt"
    has "head $(git -C "$here_now" rev-parse HEAD)"
    has "fingerprint $(cd "$here_now" && /bin/bash bin/fingerprint.sh)"
    [ "$(grep -c '^gate-time: ' "$here_now/.git/log")" -eq 21 ] || wrong "not a time for each lane"
}
full_with_no_planning() {
    rm -r "$here_now/docs/planning"
    full_green
}
# The programs of a log, by the bytes of each, and the one it cannot name by that.
tools_told() {
    mkdir -p "$here_now/target/debug"
    printf 'target/\n' >> "$here_now/.git/info/exclude"
    gate 0 --diff
    said "gate-tool: shellcheck $(sha256sum "$here_now/.git/stub/answer" | cut -d ' ' -f 1) shell 1 passed (1ms)"
    said "gate-tool: rustc unrecorded"
    said "gate-tool: postgres unrecorded"
    # A program that was there before, and that no lane of this gate built.
    said "gate-tool: ignibyte-gates unrecorded"
    said "gate-summary: green (21 passed)"
    [ "$(grep -n '^gate-tool: ' "$here_now/.git/log" | tail -n 1 | cut -d : -f 1)" -lt "$(grep -n '^gate-seal: ' "$here_now/.git/log" | cut -d : -f 1)" ] \
        || wrong "a program is told after the seal"
    [ -z "$(find "$here_now/.git" -name 'ignibyte-gate-tools.*')" ] || wrong "left its notes of the programs"
    # Built again between two lanes, it is no one program.
    printf 'again\n' > "$here_now/target/debug/ignibyte"
    /bin/bash "$here_now/bin/tools.sh" note drift > "$here_now/.git/notes"
    printf 'other\n' > "$here_now/target/debug/ignibyte"
    /bin/bash "$here_now/bin/tools.sh" note trace >> "$here_now/.git/notes"
    /bin/bash "$here_now/bin/tools.sh" tell "$here_now/.git/notes" drift trace > "$here_now/.git/log"
    said "gate-tool: ignibyte unrecorded"
    sed -i.bak '1d' "$here_now/.git/notes"
    /bin/bash "$here_now/bin/tools.sh" tell "$here_now/.git/notes" drift trace > "$here_now/.git/log"
    said "gate-tool: ignibyte $(printf 'other\n' | sha256sum | cut -d ' ' -f 1) trace built from this tree"
    # And of no lane that is not among those that passed.
    /bin/bash "$here_now/bin/tools.sh" tell "$here_now/.git/notes" shell > "$here_now/.git/log"
    said "gate-tool: ignibyte unrecorded"
    # The browser is that of the lanes that ran: an app that an older gate left has no say.
    mkdir -p "$here_now/trial/node_modules/playwright" "$here_now/target/new-app/shop/node_modules/playwright" "$here_now/.git/browsers"
    cat > "$here_now/.git/browsers/node" <<EOF
#!/bin/bash
case "\$PWD" in */trial) echo "$here_now/.git/browsers/ours" ;; *) echo "$here_now/.git/browsers/older" ;; esac
EOF
    printf '#!/bin/bash\necho Browser 1.0\n' > "$here_now/.git/browsers/ours"
    printf '#!/bin/bash\necho Browser 0.9\n' > "$here_now/.git/browsers/older"
    chmod +x "$here_now/.git/browsers/node" "$here_now/.git/browsers/ours" "$here_now/.git/browsers/older"
    PATH="$here_now/.git/browsers:$PATH" /bin/bash "$here_now/bin/tools.sh" tell /dev/null likeness affected > "$here_now/.git/log"
    said "gate-tool: chromium-headless-shell $(sha256sum "$here_now/.git/browsers/ours" | cut -d ' ' -f 1) likeness Browser 1.0"
    PATH="$here_now/.git/browsers:$PATH" /bin/bash "$here_now/bin/tools.sh" tell /dev/null shell likeness scenarios affected > "$here_now/.git/log"
    said "gate-tool: chromium-headless-shell $(sha256sum "$here_now/.git/browsers/ours" | cut -d ' ' -f 1) likeness,scenarios Browser 1.0"
    PATH="$here_now/.git/browsers:$PATH" /bin/bash "$here_now/bin/tools.sh" tell /dev/null likeness app > "$here_now/.git/log"
    said "gate-tool: chromium-headless-shell unrecorded"
    # It judges nothing: with no such script the gate is as green, and says so.
    rm "$here_now/bin/tools.sh"
    gate 0 --diff
    said "does not say what the lanes ran with"
}
feature_green() {
    gate 0 --feature
    seals feature
    said "gate-summary: green (19 passed)"
    said "gate-result: browser skipped"
    has "scope feature"
    has "lanes $first affected receipt"
    has "tickets TICKET-901, TICKET-902"
    has "case browser functional/one.spec.ts"
    has "case scenarios do-thing/well"
    asked 'npx --no-install playwright test --project=functional /functional/one\.spec\.ts$'
    asked "trial.sh scenarios do-thing/well"
    never '^new-app|^trial.sh audit|scenarios$|playwright test$'
    [ "$(grep -c '^result ' "$here_now/.git/$sealed")" -eq 2 ] || wrong "not a result for each required check"
    [ "$(grep -c '^ran ' "$here_now/.git/$sealed")" -eq 2 ] || wrong "not a content for each required check"
    [ -z "$(find "$here_now/.git" -name 'ignibyte-gate-plan.*')" ] || wrong "left the plan it had read"
    # The same receipt, once its delivery is closed and staged.
    says 'said.update(state="pending")'
    pinned "$here_now" add -A
    printf 'One\n\nDelivers: TICKET-901, TICKET-902\n' > "$here_now/.git/message"
    judged commit "$here_now/.git/message"
    [ "$code" -eq 0 ] || wrong "its commit is refused: $(cat "$here_now/.git/log")"
}
# Refused before anything is taken away or run.
refused() {
    says "$1"
    gate 2 --feature
    said "$2"
    kept
    never '^cargo'
}
planning_gone() {
    rm "$here_now/docs/planning/parity/check.py"
    gate 2 --feature
    said "run \`bin/gate.sh --diff\`"
    kept
}
# <what the run meets as the docs are built> <what it says>
during() {
    printf '%s\n' "$1" > "$here_now/.git/during"
    gate 1 --feature
    said "$2"
    none
}
full_during() {
    printf '%s\n' "$1" > "$here_now/.git/during"
    gate 1 --diff
    said "$2"
    none
}
evidence_beside() {
    printf '%s\n' "$drift 'said[\"passed\"].append([\"902/REQ-001\", \"902/V-1\", \"d\" * 64])'" > "$here_now/.git/during"
    gate 0 --feature
    has "result 902/REQ-001 902/V-1 $(printf 'b%.0s' $(seq 64))"
}
missing() {
    rm -r "${here_now:?}/$1"
    pinned "$here_now" add -A
    pinned "$here_now" commit -q -m without
    gate 1 --diff
    said "$2"
    none
}
floor() {
    mkdir -p "$(dirname "$here_now/$1")"
    printf 'changed\n' > "$here_now/$1"
    gate 2 --feature
    said "$2"
    kept
}
floor_covered() {
    printf 'changed\n' > "$here_now/trial/src/page/draw.rs"
    printf 'new\n' > "$here_now/tests/browser/functional/two.spec.ts"
    says 'said.update(cases=["browser functional", "browser visual"])'
    gate 0 --feature
    asked 'npx --no-install playwright test --project=functional'
}
gone() {
    git -C "$here_now" mv tests/browser/functional/one.spec.ts tests/browser/functional/three.spec.ts
    says 'said.update(cases=["browser functional/three.spec.ts"])'
    gate 2 --feature
    said "\`tests/browser/functional/one.spec.ts\` is gone"
    kept
    says 'said.update(cases=["browser functional/three.spec.ts"], told="tests/browser/functional/one.spec.ts is three.spec.ts now")'
    gate 0 --feature
}
nothing_ran() {
    printf 'playwright\n' > "$here_now/.git/empty"
    gate 1 --feature
    said "affected: no test ran"
    said "affected: scenarios do-thing/well: passed"
    none
}
no_case() {
    says 'said.update(cases=[])'
    gate 0 --feature
    said "affected: none, and the plan says why"
}
affected_alone() {
    gate 0 --affected 'scenarios do-thing/well'
    said "no receipt"
    kept
    never 'playwright|^cargo test'
    gate 0 --affected
    asked 'npx --no-install playwright test --project=functional'
    kept
    for bad in 'scenarios nothing-here' 'browser functional/none.spec.ts' 'browser functional/../one.spec.ts' 'app; id' 'scenarios --repeat' ''; do
        gate 2 --affected "$bad"
    done
    red 'scenarios do-thing/well'
    gate 1 --affected 'scenarios do-thing/well'
    kept
}
fast() {
    gate 0 --fast
    said "gate-result: proofs skipped (--fast)"
    said "gate-result: receipt skipped (--fast)"
    kept
}
second_gate() {
    exec 8>> "$here_now/.git/ignibyte-gate.lock"
    flock -n 8
    gate 2 --diff
    said "another gate is running"
    kept
}
words() {
    gate 2 --diff more
    gate 2 --most
    kept
}
# What begin() was told is not the tree that is there.
window() {
    judged begin "$here_now/.git/state" "$(printf 'c%.0s' $(seq 64))" "$(git -C "$here_now" rev-parse HEAD)"
    [ "$code" -eq 2 ] || wrong "a plan was read for another tree"
    said "the tree changed as the gate began"
    [ ! -e "$here_now/.git/state" ] || wrong "it wrote what it had read"
}

# --- The run --------------------------------------------------------------------------------------
count=0
going=0
# run <what> <case> <argument>…
run() {
    count=$((count + 1))
    n=$count
    what=$1
    shift
    (
        here_now="$scratch/$n"
        cp -R "$base" "$here_now"
        "$@" > "$scratch/$n.out" 2>&1 || echo "the case itself failed" >> "$scratch/$n.out"
        rm -rf "$here_now"
        echo "$what" > "$scratch/$n.done"
    ) &
    going=$((going + 1))
    if [ "$going" -ge "$AT_ONCE" ]; then
        wait
        going=0
    fi
}

run "a full gate" full_green
run "a full gate with no planning there" full_with_no_planning
run "a feature's gate" feature_green
run "the programs of a gate" tools_told
while IFS='|' read -r name pattern; do
    run "a feature with $name red" lane_red "$name" "$pattern"
done <<'EOF'
shell|^shellcheck
guard|^gate-selftest.sh
secrets|^gitleaks git
typos|^typos
fmt|^cargo fmt
clippy|^cargo clippy
doc|^cargo doc
pins|^cargo test
deny|^cargo deny
proofs|^proofs.sh
drift|regenerate --check
detectors| markup trial
surface| surface --check
trace| trace --root
tsc|types:check
lint|^npm run --silent check
likeness|^trial.sh likeness
affected|playwright
EOF
run "a full gate with app red" full_lane_red app '^new-app.sh'
run "a full gate with scenarios red" full_lane_red scenarios '^trial.sh audit'
run "a full gate with browser red" full_lane_red browser 'playwright test$'
run "a full gate with likeness red" full_lane_red likeness '^trial.sh likeness'
run "a full gate with no trial" missing trial "gate-result: app skipped"
run "a full gate with no workspace" missing Cargo.toml "lanes that did not run: fmt clippy doc pins deny proofs drift detectors surface trace"
run "a full gate with no browser suite" missing tests/browser/package.json "lanes that did not run: browser"

run "a milestone" refused 'said.update(requires="full", why="it ends PAR-90")' "this delivery needs the full gate, \`bin/gate.sh --diff\`: it ends PAR-90"
run "a plan that asks for more" refused 'said.update(gate="full")' "the plan asks for the full gate"
run "a feature in Code" refused 'said.update(status="Phase 1 — Plan PASS; ready for Phase 2 — Code")' "the feature gate stands in Test"
run "a feature that is closed" refused 'said.update(state="pending")' "the feature gate stands in Test"
run "a result that is owed" refused 'said.update(owed=["902/REQ-001 902/V-1 is stale"])' "no pass yet: 902/REQ-001 902/V-1 is stale"
run "a required check with no result" refused 'said["passed"].pop()' "no pass: 902/REQ-001 902/V-1"
run "no required check at all" refused 'said.update(required=[], passed=[])' "the plan has no required check"
run "a check with no content" refused 'said["ran"].pop("902/V-1")' "nothing says what content was tested by 902/V-1"
run "a check on other content with no reason" refused 'said["ran"]["902/V-1"][1] = "—"' "nothing says why it holds"
run "a case that is a command" refused 'said.update(cases=["app && id"])' "\`app && id\` is no case"
run "a case with no target" refused 'said.update(cases=["scenarios do-thing/badly"])' "names no scenario that is there"
run "no planning for a feature" planning_gone
run "another tree as the gate begins" window

run "a file changed during a feature's gate" during 'printf "again\n" > src/lib.rs' "the gated tree changed during the run"
run "a file changed during a full gate" full_during 'printf "again\n" > src/lib.rs' "the gated tree changed during the run"
run "a commit during a full gate" full_during 'git -c user.name=pin -c user.email=pin@example.invalid commit -q --allow-empty -m other' "HEAD moved during the run"
drift="/usr/bin/python3 -IB .git/says.py docs/planning/parity/said.json"
run "a plan changed during the gate" during "$drift 'said.update(plan=\"d\" * 64)'" "the plan changed during the run: its plan"
run "a milestone made during the gate" during "$drift 'said.update(requires=\"full\", why=\"it ends PAR-90\")'" "this delivery needs the full gate"
run "a requirement added during the gate" during "$drift 'said[\"required\"].append([\"902/REQ-002\", \"902/V-1\"])'" "the plan changed during the run: its required"
run "evidence changed during the gate" during "$drift 'said[\"passed\"][0][2] = \"d\" * 64'" "a result, or its evidence, is not there as it was"
run "a result gone stale during the gate" during "$drift 'said.update(owed=[\"901/REQ-001 901/V-1 is stale\"])'" "no pass yet"
run "evidence added during the gate" evidence_beside

run "a changed spec in no case" floor tests/browser/visual/pages.spec.ts "\`browser visual/pages.spec.ts\` is to be among"
run "a new spec in no case" floor tests/browser/functional/two.spec.ts "\`browser functional/two.spec.ts\` is to be among"
run "a changed picture in no case" floor tests/browser/visual/__screenshots__/pages.spec.ts/one.png "\`browser visual/pages.spec.ts\` is to be among"
run "a changed helper of the suite" floor tests/browser/guard.ts "\`browser\` is to be among"
run "a new scenario in no case" floor trial/tests/product/do-thing/badly.spec.ts "\`scenarios do-thing/badly\` is to be among"
run "a changed helper of the scenarios" floor trial/tests/product/shared.ts "\`scenarios\` is to be among"
run "a changed page in no case" floor trial/src/page/draw.rs "\`browser visual\` is to be among"
run "a changed starter in no case" floor crates/recipes/recipes/app/recipe.toml "\`app\` is to be among"
run "a floor that wider cases cover" floor_covered
run "a renamed spec" gone
run "a case that ran nothing" nothing_ran
run "a plan with no case" no_case
run "the affected cases alone" affected_alone
run "the fast gate" fast
run "a second gate" second_gate
run "words the gate does not know" words
wait

failures=0
n=0
while [ "$n" -lt "$count" ]; do
    n=$((n + 1))
    if [ ! -f "$scratch/$n.done" ] || [ -s "$scratch/$n.out" ]; then
        failures=$((failures + 1))
        printf 'FAIL %s: %s\n' "$(cat "$scratch/$n.done" 2>/dev/null || echo "case $n, which did not end")" "$(cat "$scratch/$n.out")"
    fi
done
if [ "$failures" -gt 0 ]; then
    echo "gate-selftest: $failures of $count cases failed"
    exit 1
fi
echo "gate-selftest: $count cases passed"
