#!/bin/bash
# =============================================================================
# bin/proofs.sh — the laws, proved (CONSTITUTION §7).
# =============================================================================
# 1. Kani proves each `#[kani::proof]` of a crate below, on the crate's own
#    source.
# 2. Each proof has a planted break, `<crate>/planted/<proof>.patch`. It is
#    applied to a copy, and the proof it is named for must then fail. A proof
#    with no break, a break with no proof, and a break that no longer applies
#    are each red: a proof that cannot fail proves nothing.
#
# Every fault is named before the run ends. Kani brings a toolchain of its
# own, and builds in target/kani and target/kani-planted.
set -u

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root" || exit 2
# shellcheck source=bin/env.sh
. bin/env.sh

kani=0.68.0
crates="crates/workflow crates/proofs"

found=$(cargo kani --version 2>/dev/null | head -n 1)
case "$found" in
    *" $kani "*) ;;
    *)
        echo "proofs: Kani $kani is needed, and this machine has ${found:-none}:"
        echo "proofs:   cargo install --locked kani-verifier --version $kani && cargo kani setup"
        exit 1
        ;;
esac

status=0
fault() {
    echo "proofs: $1"
    status=1
}

# The name of each proof under the folder $1: the function after each mark.
proofs_of() {
    find "$1/src" -name '*.rs' -exec awk '
        /^[ \t]*#\[kani::proof\]/ { marked = 1; next }
        marked && /^[ \t]*(pub )?fn / {
            sub(/^[ \t]*(pub )?fn /, ""); sub(/[^a-z0-9_].*/, ""); print; marked = 0
        }' {} + | sort
}

# The server runs other stacks: a proof that asks for more than 32 GB fails,
# and does not take the machine with it.
ulimit -v 33554432 || { echo "proofs: no limit on memory"; exit 2; }

copy=$(mktemp -d "${TMPDIR:-/tmp}/ignibyte-proofs.XXXXXX") || exit 2
trap 'rm -rf "$copy"' EXIT
git ls-files -z --cached --others --exclude-standard -- Cargo.toml Cargo.lock crates \
    | tar --null --files-from - --create --file - \
    | tar --extract --file - --directory "$copy" || { echo "proofs: no copy"; exit 2; }
log="$copy/log"

for crate in $crates; do
    name=$(sed -n 's/^name = "\(.*\)"/\1/p' "$crate/Cargo.toml" | head -n 1)
    proofs=$(proofs_of "$crate")
    [ -n "$proofs" ] || { fault "$crate has no proof"; continue; }

    if ! cargo kani --package "$name" --output-format terse > "$log" 2>&1; then
        tail -n 60 "$log"
        fault "$crate: a law does not hold"
    fi
    for proof in $proofs; do
        if grep -A 8 -E "^Checking harness (.*::)?$proof\.\.\.$" "$log" \
            | grep -q -m 1 '^VERIFICATION:- SUCCESSFUL'; then
            echo "proved   $crate $proof"
        else
            fault "$crate: $proof is not proved"
        fi
    done

    for patch in "$crate"/planted/*.patch; do
        planted=$(basename "$patch" .patch)
        echo "$proofs" | grep -q -x -F "$planted" || fault "$patch is named for no proof"
    done
    for proof in $proofs; do
        patch="$root/$crate/planted/$proof.patch"
        [ -f "$patch" ] || { fault "$crate: $proof has no planted break, planted/$proof.patch"; continue; }
        if ! (cd "$copy" && git apply --check "$patch" && git apply "$patch"); then
            fault "$patch no longer applies: plant the break again"
            continue
        fi
        (cd "$copy" && cargo kani --package "$name" --harness "$proof" --output-format terse \
            --target-dir "$root/target/kani-planted") > "$log" 2>&1
        # Red by its own claim: a copy that does not build fails no proof.
        if grep -q '^VERIFICATION:- FAILED' "$log" && grep -q '^Failed Checks: ' "$log"; then
            echo "refused  $crate $proof: $(sed -n 's/^Failed Checks: //p' "$log" | head -n 1)"
        else
            tail -n 20 "$log"
            fault "$crate: $proof does not see its planted break"
        fi
        (cd "$copy" && git apply --reverse "$patch") || { fault "$patch does not come out"; break; }
    done
done
exit "$status"
