#!/bin/bash
# =============================================================================
# bin/fingerprint.sh [<commit>] — the sha256 of the gated content.
# =============================================================================
# With no argument it fingerprints the working tree: every file git would
# track (ignored files aside). With a commit it fingerprints that commit's
# tree. Both print the same hash for the same content, so the guard can hold a
# commit to the gate's receipt and a push's HEAD to it (CONSTITUTION §0).
#
# Ungated: docs/ (the planning repository is under it and ignored anyway),
# README.md and CLAUDE.md. The guard reads the same list (guard.py, UNGATED).
#
# Written for /bin/bash 3.2: Claude Code runs hooks under it.
#
# `pipefail`: a git that failed gives no hash, never the hash of nothing.
set -euo pipefail

# The repository is the one this script lives in, never the caller's
# directory: run from elsewhere, `git rev-parse` would fingerprint that tree.
cd "$(dirname "$0")/.."

ungated() {
    awk -F '\t' '$2 !~ /^docs\// && $2 != "README.md" && $2 != "CLAUDE.md"'
}

if [ "$#" -eq 0 ]; then
    index=$(mktemp "${TMPDIR:-/tmp}/ignibyte-fingerprint.XXXXXX")
    rm -f "$index"
    trap 'rm -f "$index"' EXIT
    GIT_INDEX_FILE=$index git add -A .
    # "mode sha stage<TAB>path" -> "mode sha<TAB>path"
    GIT_INDEX_FILE=$index git ls-files -s | sed -E 's/^([0-7]+) ([0-9a-f]+) [0-3]	/\1 \2	/' | ungated | shasum -a 256 | cut -d ' ' -f 1
else
    # "mode type sha<TAB>path" -> "mode sha<TAB>path"
    git ls-tree -r "$1" | sed -E 's/^([0-7]+) [a-z]+ ([0-9a-f]+)	/\1 \2	/' | ungated | shasum -a 256 | cut -d ' ' -f 1
fi
