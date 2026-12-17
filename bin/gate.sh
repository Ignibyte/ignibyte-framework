#!/bin/bash
# =============================================================================
# bin/gate.sh --fast | --diff — the gate (CONSTITUTION §0).
# =============================================================================
# Every lane runs, in order; a red lane does not stop the run. Each prints
# `=== <lane> ===` and `gate-result: <lane> passed|failed|skipped <why>`, and
# the run ends with `gate-summary:`. `--diff` writes the receipt,
# .git/ignibyte-gate-receipt, only when every lane passed: the guard holds a
# commit and a push to it.
#
# The safeguards, from rustal-nextgen's gate:
# - one gate at a time per checkout: a second refuses before any lane and
#   names the first, so two gates never run cargo at once;
# - `--diff` revokes the old receipt before any lane, so a red run leaves no
#   earlier authority behind;
# - the receipt seals the fingerprint the run started on, and only when the
#   tree still has it at the end: an edit during the run gets no receipt.
#
# A lane whose input does not exist yet (no Cargo.toml, no trial app) is
# `skipped` and names why; the ticket that brings the input turns the lane on
# and shows it red once. Written for /bin/bash 3.2.
set -u

mode=${1:-}
case "$mode" in
    --fast | --diff) ;;
    *) echo "usage: bin/gate.sh --fast | --diff" >&2; exit 2 ;;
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

if [ "$mode" = --diff ]; then
    rm -f -- "$receipt"
    [ ! -e "$receipt" ] || { echo "gate: cannot revoke $receipt" >&2; exit 2; }
    echo "gate: revoked the old receipt"
fi

start=$(/bin/bash bin/fingerprint.sh) || { echo "gate: bin/fingerprint.sh failed" >&2; exit 2; }

failed=""
passed=0

lane() {
    name=$1
    shift
    echo "=== $name ==="
    if "$@"; then
        echo "gate-result: $name passed"
        passed=$((passed + 1))
    else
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
lane_guard() { /usr/bin/python3 -m py_compile .claude/hooks/guard.py && /bin/bash bin/guard-selftest.sh; }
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
    bash bin/trial.sh binary || return 1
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
    bash bin/trial.sh scenarios || return 1
    # The audit opens the surface's pages; with none there is none to open.
    if grep -q '"kind":"page"' trial/surface.jsonl; then
        bash bin/trial.sh audit
    else
        echo "scenarios: no page to audit; the trial's come back in TICKET-065"
    fi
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
    cargo run --quiet --locked -p ignibyte-recipes -- vibe likeness --root trial || return 1
    (cd trial && npx --no-install tsc --noEmit -p target/likeness)
}
lane_lint() { (cd trial && npm run --silent check); }
# The browser suite against the trial, built here (the suite's web server
# never runs cargo), on ignibyte_trial_gate emptied and migrated first.
# The suite's visual specs compare against baselines one machine drew, so
# the lane refuses any other before it builds.
lane_browser() {
    bash bin/renderer.sh || return 1
    bash bin/trial.sh binary || return 1
    bash bin/trial.sh gate-db || return 1
    (cd tests/browser && npx --no-install playwright test)
}

# The laws, proved by Kani on the code that runs, and each proof's planted
# break refused (bin/proofs.sh).
lane_proofs() { bash bin/proofs.sh; }

# The receipt seals the fingerprint the run started on, so the tree must
# still have it.
lane_receipt() {
    now=$(/bin/bash bin/fingerprint.sh) || { echo "bin/fingerprint.sh failed"; return 1; }
    if [ "$now" != "$start" ]; then
        echo "the gated tree changed during the run: it started at $start and ends at $now; run the gate again"
        return 1
    fi
}

lane shell lane_shell
lane guard lane_guard
lane secrets lane_secrets
lane typos lane_typos

if [ -f Cargo.toml ]; then
    lane fmt lane_fmt
    lane clippy cargo clippy --workspace --all-targets --locked -- -D warnings
    lane doc lane_doc
    lane pins cargo test --workspace --locked
    lane deny cargo deny check
    if [ "$mode" = --diff ]; then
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
    if [ "$mode" = --diff ]; then
        if [ -d trial/vibe ]; then
            lane likeness lane_likeness
        else
            skip likeness "(the trial has no draft; TICKET-069 brings it back)"
        fi
        if [ -f bin/new-app.sh ]; then
            lane app lane_app
        else
            skip app "(no \`ignibyte new\`; TICKET-068 brings it back)"
        fi
        lane scenarios lane_scenarios
        if [ -f tests/browser/package.json ]; then
            lane browser lane_browser
        else
            skip browser "(no browser suite; TICKET-063 brings it back)"
        fi
    else
        skip likeness "(--fast)"
        skip app "(--fast)"
        skip scenarios "(--fast)"
        skip browser "(--fast)"
    fi
else
    for name in tsc lint likeness app scenarios browser; do skip "$name" "(no trial app yet)"; done
fi

if [ "$mode" = --fast ]; then
    skip receipt "(--fast)"
elif [ -n "$failed" ]; then
    skip receipt "(a lane is red)"
else
    lane receipt lane_receipt
fi

if [ -n "$failed" ]; then
    echo "gate-summary: red:$failed ($passed passed)"
    exit 1
fi

if [ "$mode" = --diff ]; then
    written=$(mktemp "$git_dir/.ignibyte-gate-receipt.XXXXXX") || exit 1
    if {
        echo "fingerprint $start"
        echo "head $(git rev-parse --verify -q HEAD || echo none)"
        echo "written $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    } > "$written" && mv -f -- "$written" "$receipt"; then
        echo "receipt: $receipt"
    else
        rm -f -- "$written"
        echo "gate-summary: red: the receipt could not be written ($passed passed)"
        exit 1
    fi
fi
echo "gate-summary: green ($passed passed)"
