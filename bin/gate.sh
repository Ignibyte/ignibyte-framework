#!/bin/bash
# =============================================================================
# bin/gate.sh --fast | --feature | --diff | --affected [<case>]… — the gate (CONSTITUTION §0).
# =============================================================================
# Every lane runs, in order; a red lane does not stop the run. Each prints
# `=== <lane> ===` and `gate-result: <lane> passed|failed|skipped <why>`, and
# the run ends with `gate-summary:`. `--diff`, the full gate, and `--feature`
# write the receipt, .git/ignibyte-gate-receipt, only when every lane of
# theirs passed: the guard holds a commit and a push to it.
#
# - `--diff` runs every lane. Its receipt is enough for any delivery. The
#   delivery that ends a section of the roadmap needs it, and a release does.
# - `--feature` runs the first seventeen, then `affected`: the cases that the
#   plan names, on the final content. It asks the planning records first, and
#   refuses before it takes anything away when they need the full gate.
# - `--fast` and `--affected` are for a look, and write nothing. `--affected`
#   runs the cases it is given, or the plan's.
#
# What a receipt holds, which lanes each needs and what a case may be are
# bin/delivery.py's, which the guard judges with too.
#
# The safeguards, from rustal-nextgen's gate:
# - one gate at a time per checkout: a second refuses before any lane and
#   names the first, so two gates never run cargo at once;
# - `--diff` revokes the old receipt before any lane, so a red run leaves no
#   earlier authority behind;
# - the receipt seals the fingerprint the run started on, and only when the
#   tree still has it at the end: an edit during the run gets no receipt.
#
# A lane whose input does not exist (no Cargo.toml, no trial app) is `skipped`
# and names why. A run that skipped a lane its receipt needs is red: a lane
# that did not run is no pass. Written for /bin/bash 3.2.
set -u

mode=${1:-}
case "$mode" in
    --fast | --feature | --diff)
        [ "$#" -eq 1 ] || { echo "gate: $mode takes nothing after it" >&2; exit 2; }
        ;;
    --affected) shift ;;
    *) echo "usage: bin/gate.sh --fast | --feature | --diff | --affected [<case>]…" >&2; exit 2 ;;
esac

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root" || exit 2
# shellcheck source=bin/env.sh
. bin/env.sh

git_dir=$(git rev-parse --absolute-git-dir) || { echo "gate: no git directory" >&2; exit 2; }
receipt="$git_dir/ignibyte-gate-receipt"

# One gate at a time. The lock file is opened for append, so a refused open
# does not erase the holder's line; the holder rewrites it once it holds the
# lock. flock releases the lock when this process ends, however it ends.
lock="$git_dir/ignibyte-gate.lock"
command -v flock >/dev/null 2>&1 || {
    echo "gate: flock is required (util-linux; on the Mac, brew install flock)" >&2
    exit 2
}
exec 9>>"$lock" || { echo "gate: cannot open $lock" >&2; exit 2; }
if ! flock -n 9; then
    echo "gate: another gate is running in this checkout ($(cat "$lock")); wait for it" >&2
    exit 2
fi
echo "pid $$ $mode started $(date -u +%Y-%m-%dT%H:%M:%SZ)" > "$lock"

delivery() { /usr/bin/python3 -IB bin/delivery.py "$@"; }

# Taken before anything is judged, so that what the plan is held to, what the
# lanes read and what the receipt seals are one tree.
start=$(/bin/bash bin/fingerprint.sh) || { echo "gate: bin/fingerprint.sh failed" >&2; exit 2; }
was=$(git rev-parse --verify -q HEAD || echo none)

# What the plan said as the run began; `none` where nobody asked it.
state=none
cases=""
case "$mode" in
    --feature)
        state=$(mktemp "$git_dir/ignibyte-gate-plan.XXXXXX") || exit 2
        trap 'rm -f -- "$state"' EXIT
        delivery begin "$state" "$start" "$was" || { echo "gate: refused, and the old receipt is as it was" >&2; exit 2; }
        cases=$(/usr/bin/python3 -IBc 'import json, sys; print("\n".join(json.load(open(sys.argv[1]))["cases"]))' "$state") || exit 2
        ;;
    --affected)
        if [ "$#" -eq 0 ]; then
            said=$(/usr/bin/python3 -IB docs/planning/parity/check.py --authority) || { echo "gate: name a case: the plan names none that can be read" >&2; exit 2; }
            cases=$(printf '%s' "$said" | /usr/bin/python3 -IBc 'import json, sys; print("\n".join(json.load(sys.stdin)["cases"]))') || exit 2
            while IFS= read -r one; do [ -z "$one" ] || set -- "$@" "$one"; done <<EOF
$cases
EOF
        fi
        [ "$#" -gt 0 ] || { echo "gate: the plan names no affected case, and none was given" >&2; exit 2; }
        cases=$(delivery cases "$@") || exit 2
        ;;
esac

if [ "$mode" = --diff ] || [ "$mode" = --feature ]; then
    rm -f -- "$receipt"
    [ ! -e "$receipt" ] || { echo "gate: cannot revoke $receipt" >&2; exit 2; }
    echo "gate: revoked the old receipt"
fi

# The programs this tree builds, as each lane left them (bin/tools.sh).
tools=""
if [ "$mode" = --diff ] || [ "$mode" = --feature ]; then
    tools=$(mktemp "$git_dir/ignibyte-gate-tools.XXXXXX") || exit 2
    trap 'rm -f -- "$tools"; [ "$state" = none ] || rm -f -- "$state"' EXIT
fi

failed=""
passed=0
ran=()

lane() {
    name=$1
    shift
    echo "=== $name ==="
    began=$SECONDS
    if "$@"; then
        echo "gate-time: $name $((SECONDS - began))s"
        echo "gate-result: $name passed"
        passed=$((passed + 1))
        ran+=("$name")
        [ -z "$tools" ] || /bin/bash bin/tools.sh note "$name" >> "$tools"
    else
        echo "gate-time: $name $((SECONDS - began))s"
        echo "gate-result: $name failed"
        failed="$failed $name"
    fi
}

skip() {
    echo "=== $1 ==="
    echo "gate-result: $1 skipped $2"
}

shell_files() {
    git ls-files --cached --others --exclude-standard -- '*.sh'
}

lane_shell() { shell_files | xargs shellcheck --external-sources; }
# The guard's cases, then the gate's own.
lane_guard() {
    /usr/bin/python3 -m py_compile .claude/hooks/guard.py bin/delivery.py || return 1
    /bin/bash bin/guard-selftest.sh || return 1
    /bin/bash bin/gate-selftest.sh
}
# The files git could commit (tracked, and untracked but not ignored: the
# fingerprint's set), copied as they are into a scratch folder, then every
# commit's content: a secret committed and later deleted is still in the
# history. Ignored files (node_modules, target, var/ with this machine's
# generated passwords, trial/.env) are never committed, so never judged.
# --verbose names each finding's file, line, commit and rule; --redact keeps
# the secret out of the log.
lane_secrets() {
    scan=$(mktemp -d "${TMPDIR:-/tmp}/ignibyte-secrets.XXXXXX") || return 1
    git ls-files -z --cached --others --exclude-standard \
        | tar --null --files-from - --create --file - 2>/dev/null \
        | tar --extract --file - --directory "$scan" || { rm -rf "$scan"; return 1; }
    echo "secrets: the committable tree, copied to $scan"
    gitleaks dir --no-banner --redact --verbose "$scan" || { rm -rf "$scan"; return 1; }
    rm -rf "$scan"
    gitleaks git --no-banner --redact --verbose .
}
lane_typos() { typos; }
# The workspace, and the trial, which is a package of its own.
lane_fmt() {
    cargo fmt --all -- --check || return 1
    (cd trial && cargo fmt --all -- --check)
}
# The trial's too: what the recipes write must be clean in an app's own check.
lane_clippy() {
    cargo clippy --workspace --all-targets --locked -- -D warnings || return 1
    (cd trial && cargo clippy --workspace --all-targets --locked -- -D warnings)
}
lane_doc() {
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items --locked
}

# The trial's generated files against its entity specs: a generated file
# edited by hand, deleted, or behind its spec is named, and so is a spec
# ahead of its snapshot. `ignibyte regenerate` in trial/ is the fix.
lane_drift() { cargo run --quiet --locked -p ignibyte-recipes -- regenerate --check --root trial; }

# The detectors over the trial: markup outside the app's views, a file
# no recipe wrote in a folder only recipes write, a capability (a model, a
# handler, a middleware) in a file no recipe wrote for it, a table
# reached from outside the module that owns it, and a template that does not
# compile or reads what nothing gives it. All run, so one red does not hide another.
lane_detectors() {
    status=0
    cargo run --quiet --locked -p ignibyte-gates -- markup trial || status=1
    cargo run --quiet --locked -p ignibyte-gates -- scaffold trial || status=1
    cargo run --quiet --locked -p ignibyte-gates -- handbuilt trial || status=1
    cargo run --quiet --locked -p ignibyte-gates -- data trial || status=1
    cargo run --quiet --locked -p ignibyte-gates -- views trial || status=1
    return "$status"
}

# The trial's surface: `trial/surface.jsonl` against what the trial's own
# binary says of its routes and commands, and the pages on disk. A route,
# a command or a page added without `ignibyte surface` is named. The
# binary is built first; it needs no database to list its routes.
lane_surface() {
    bash bin/trial.sh build || return 1
    cargo run --quiet --locked -p ignibyte-recipes -- surface --check --root trial
}

# The trial's product model (`trial/product/`) against that surface, both
# ways: a page, a route, an entity, a job or a command no capability uses is
# named, and so is what the model tells and the trial does not have.
lane_trace() { cargo run --quiet --locked -p ignibyte-recipes -- trace --root trial; }

# An app made by `ignibyte new`, grown by recipes alone and held by its own
# `ignibyte check`, then a hand-written model refused (bin/new-app.sh).
lane_app() { bash bin/new-app.sh; }

# The trial's scenarios, one browser spec each (`trial/tests/product/`), on
# ignibyte_trial_gate: what the product model promises, run.
lane_scenarios() {
    cargo build --quiet --locked -p ignibyte-recipes || return 1
    bash bin/trial.sh scenarios && bash bin/trial.sh audit
}

# The types of the trial's scenarios and its own `vp check` (oxlint, the
# formatter, type-aware), then the browser suite's types.
lane_tsc() {
    (cd trial && npm run --silent types:check) || return 1
    [ -f tests/browser/package.json ] || return 0
    (cd tests/browser && npx --no-install tsc --noEmit -p .)
}
# The trial's page made from a draft, drawn beside the draft and held to it,
# then the types of the programs that drew them.
lane_likeness() {
    bash bin/trial.sh build && bash bin/trial.sh likeness || return 1
    (cd trial && npx --no-install tsc --noEmit -p target/likeness)
}
lane_lint() { (cd trial && npm run --silent check); }
# The browser suite against the trial, built here (the suite's web server
# never runs cargo), on ignibyte_trial_gate emptied and migrated first.
# The suite's visual specs compare against baselines one machine drew, so
# the lane refuses any other before it builds.
lane_browser() {
    bash bin/renderer.sh || return 1
    bash bin/trial.sh build || return 1
    bash bin/trial.sh gate-db || return 1
    (cd tests/browser && npx --no-install playwright test)
}

# The laws, proved by Kani on the code that runs, and each proof's planted
# break refused (bin/proofs.sh).
lane_proofs() { bash bin/proofs.sh; }

# Runs what it is given, and is red too when no test of it passed: a suite
# that found nothing to run may end well.
tested() {
    log=$(mktemp "${TMPDIR:-/tmp}/ignibyte-affected.XXXXXX") || return 1
    "$@" 2>&1 | tee "$log"
    code=${PIPESTATUS[0]}
    if [ "$code" -eq 0 ] && ! grep -qE '^ *[1-9][0-9]* passed' "$log"; then
        echo "affected: no test ran"
        code=1
    fi
    rm -f -- "$log"
    return "$code"
}

# One case, whose form bin/delivery.py has held. A browser spec is matched by
# its whole path: Playwright reads a pattern.
affected() {
    case "$1" in
        app) lane_app ;;
        audit)
            cargo build --quiet --locked -p ignibyte-recipes || return 1
            bash bin/trial.sh audit
            ;;
        scenarios*)
            cargo build --quiet --locked -p ignibyte-recipes || return 1
            if [ "$1" = scenarios ]; then set --; else set -- "${1#scenarios }"; fi
            tested bash bin/trial.sh scenarios "$@"
            ;;
        browser*)
            bash bin/renderer.sh || return 1
            bash bin/trial.sh build || return 1
            bash bin/trial.sh gate-db || return 1
            target=${1#browser}
            target=${target# }
            set --
            [ -z "$target" ] || set -- "--project=${target%%/*}" # with a space it would take the file for a project too
            case "$target" in
                */*) set -- "$@" "/${target%.spec.ts}\\.spec\\.ts\$" ;;
            esac
            (cd tests/browser && tested npx --no-install playwright test "$@")
            ;;
        *) echo "affected: no case \`$1\`"; return 1 ;;
    esac
}

# The cases the change affects, each by itself on a database emptied for it.
# All run, so one red does not hide another.
lane_affected() {
    status=0
    [ -n "$cases" ] || echo "affected: none, and the plan says why"
    while IFS= read -r one <&3; do
        [ -n "$one" ] || continue
        echo "--- affected: $one ---"
        if affected "$one" 3<&-; then
            echo "affected: $one: passed"
        else
            echo "affected: $one: failed"
            status=1
        fi
    done 3<<EOF
$cases
EOF
    return "$status"
}

# The receipt seals the fingerprint the run started on, so the tree must
# still have it, and every lane it needs must have passed.
lane_receipt() {
    delivery seal "$1" "$start" "$was" "$state" "$receipt" ${ran[@]+"${ran[@]}"}
}

if [ "$mode" = --affected ]; then
    lane affected lane_affected
    skip receipt "(--affected)"
    [ -z "$failed" ] || { echo "gate-summary: red:$failed (0 passed)"; exit 1; }
    echo "gate-summary: green (the affected cases alone; no receipt)"
    exit 0
fi

lane shell lane_shell
lane guard lane_guard
lane secrets lane_secrets
lane typos lane_typos

if [ -f Cargo.toml ]; then
    lane fmt lane_fmt
    lane clippy lane_clippy
    lane doc lane_doc
    lane pins cargo test --workspace --locked
    lane deny cargo deny check
    if [ "$mode" != --fast ]; then
        lane proofs lane_proofs
    else
        skip proofs "(--fast)"
    fi
    if [ -d trial/entities ]; then
        lane drift lane_drift
    else
        skip drift "(the trial has no entities yet)"
    fi
    if [ -d trial/src ]; then
        lane detectors lane_detectors
        lane surface lane_surface
        lane trace lane_trace
    else
        skip detectors "(no trial app yet)"
        skip surface "(no trial app yet)"
        skip trace "(no trial app yet)"
    fi
else
    for name in fmt clippy doc pins deny proofs drift detectors surface trace; do skip "$name" "(no Cargo.toml yet)"; done
fi

if [ -f trial/package.json ]; then
    lane tsc lane_tsc
    lane lint lane_lint
    if [ "$mode" = --fast ]; then
        skip likeness "(--fast)"
    else
        lane likeness lane_likeness
    fi
    if [ "$mode" = --diff ]; then
        lane app lane_app
        lane scenarios lane_scenarios
        if [ -f tests/browser/package.json ]; then
            lane browser lane_browser
        else
            skip browser "(no browser suite; TICKET-063 brings it back)"
        fi
    else
        why="($mode)"
        [ "$mode" = --fast ] || why="(--feature: the delivery that ends this section runs it whole)"
        skip app "$why"
        skip scenarios "$why"
        skip browser "$why"
    fi
else
    for name in tsc lint likeness app scenarios browser; do skip "$name" "(no trial app yet)"; done
fi

[ "$mode" != --feature ] || lane affected lane_affected

# What the lanes ran with, for whoever reads this log later. It judges nothing: a
# program it cannot find is told as that.
[ -z "$tools" ] || /bin/bash bin/tools.sh tell "$tools" ${ran[@]+"${ran[@]}"} || echo "gate: bin/tools.sh failed, so this log does not say what the lanes ran with"

if [ "$mode" = --fast ]; then
    skip receipt "(--fast)"
elif [ -n "$failed" ]; then
    skip receipt "(a lane is red)"
elif [ "$mode" = --feature ]; then
    lane receipt lane_receipt feature
else
    lane receipt lane_receipt full
fi

if [ -n "$failed" ]; then
    echo "gate-summary: red:$failed ($passed passed)"
    exit 1
fi

[ "$mode" = --fast ] || echo "receipt: $receipt"
echo "gate-summary: green ($passed passed)"
