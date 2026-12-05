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
# A lane whose input does not exist yet (no Cargo.toml, no package.json) is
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
lane_secrets() { gitleaks dir --no-banner --redact . ; }
lane_typos() { typos; }

lane shell lane_shell
lane guard lane_guard
lane secrets lane_secrets
lane typos lane_typos

if [ -f Cargo.toml ]; then
    lane fmt cargo fmt --all -- --check
    lane clippy cargo clippy --workspace --all-targets --locked -- -D warnings
    lane pins cargo test --workspace --locked
    lane deny cargo deny check
else
    for name in fmt clippy pins deny; do skip "$name" "(no Cargo.toml yet)"; done
fi

if [ -f package.json ]; then
    lane tsc npx --no-install tsc --noEmit
    lane eslint npx --no-install eslint .
    if [ "$mode" = --diff ]; then
        lane browser npx --no-install playwright test
    else
        skip browser "(--fast)"
    fi
else
    for name in tsc eslint browser; do skip "$name" "(no package.json yet)"; done
fi

if [ -n "$failed" ]; then
    echo "gate-summary: red:$failed ($passed passed)"
    exit 1
fi

if [ "$mode" = --diff ]; then
    git_dir=$(git rev-parse --absolute-git-dir)
    {
        echo "fingerprint $(/bin/bash bin/fingerprint.sh)"
        echo "head $(git rev-parse --verify -q HEAD || echo none)"
        echo "written $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    } > "$git_dir/ignibyte-gate-receipt"
    echo "receipt: $git_dir/ignibyte-gate-receipt"
fi
echo "gate-summary: green ($passed passed)"
