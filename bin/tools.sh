#!/bin/bash
# =============================================================================
# bin/tools.sh note <lane> | tell <notes> <lane>… — what a gate's lanes ran with.
# =============================================================================
# `tell` prints one line for each program: `gate-tool: <name> <sha256> <lanes>
# <version>`, of the file that runs and not of the shim that finds it, with the
# lanes of this gate that passed and ran it, parted by commas. One that no lane
# of this gate ran, or that is not there, is `gate-tool: <name> unrecorded`,
# whatever file is on the disk. The gate judges the lanes; this tells what a
# reader of its log may not take for known (CONSTITUTION §0). `ignibyte-parity
# receipt` reads the lines, and names each that is unrecorded.
#
# What this tree builds is noted as each lane that built and ran it ends: `note`
# prints `<name> <lane> <sha256>`, and bin/gate.sh keeps the lines. It is told only
# when each lane ran the same bytes, and they are the ones there at the end.
# Written for /bin/bash 3.2.
set -u

cd "$(dirname "$0")/.." || exit 2

hash_of() { sha256sum "$1" | cut -d ' ' -f 1; }

# The program $1 of this tree's own.
built() {
    case "$1" in
        ignibyte | ignibyte-gates) echo "target/debug/$1" ;;
        trial) echo "trial/target/debug/$(sed -n 's/^name = "\(.*\)"/\1/p' trial/Cargo.toml 2>/dev/null | head -n 1)" ;;
    esac
}

note() {
    case "$1" in
        drift | trace) names=ignibyte ;;
        detectors) names=ignibyte-gates ;;
        surface | likeness | scenarios) names="ignibyte trial" ;;
        app) names="ignibyte ignibyte-gates" ;;
        browser) names=trial ;;
        *) names="" ;;
    esac
    for name in $names; do
        file=$(built "$name")
        [ ! -f "$file" ] || echo "$name $1 $(hash_of "$file")"
    done
}

# Those of the lanes $2 that are among the ones that passed, parted by commas.
among() {
    found=""
    for lane in $2; do
        case " $1 " in *" $lane "*) found="$found,$lane" ;; esac
    done
    echo "${found#,}"
}

# told <name> <sha256> <lanes> <version>
told() { echo "gate-tool: $1 $2 $3 ${4:-unrecorded}"; }
untold() { echo "gate-tool: $1 unrecorded"; }

# tool <name> <the lanes that run it> <file> [<word that asks for its version>]…
tool() {
    name=$1
    lanes=$(among "$passed" "$2")
    file=$3
    shift 3
    if [ -z "$lanes" ] || [ -z "$file" ] || [ ! -f "$file" ]; then
        untold "$name"
        return
    fi
    version=$("$file" "$@" 2>/dev/null | grep -m 1 '[0-9]' | tr -s '[:space:]' ' ')
    version=${version# }
    told "$name" "$(hash_of "$file")" "$lanes" "${version% }"
}
found() { command -v "$1" 2>/dev/null; }
toolchain() { rustup which "$1" 2>/dev/null; }

# The browser that the lanes start: with no channel and no window, Playwright takes its
# headless shell, and not the Chromium that `executablePath` names. It is asked of the
# `playwright-core` that the runner itself loads, for another may lie at the top of an
# app's packages. Only the packages of the lanes $1, which passed in this gate, are asked:
# what another gate left on the disk says nothing. When two lanes would start
# another there is no one answer.
browser() {
    for lane in $1; do
        case "$lane" in
            likeness | scenarios) folder=trial ;;
            app) folder=target/new-app/shop ;;
            browser) folder=tests/browser ;;
            *) continue ;;
        esac
        [ -d "$folder/node_modules/playwright" ] || { echo "none in $folder"; continue; }
        (cd "$folder" && node -p "require('module').createRequire(require.resolve('playwright/package.json'))('playwright-core/lib/coreBundle').registry.registry.findExecutable('chromium-headless-shell').executablePath()" 2>/dev/null) || echo "none in $folder"
    done | sort -u | awk '{ one = $0 } END { if (NR == 1) print one }'
}

tell() {
    notes=$1
    shift
    passed="$*"
    compiled="clippy doc pins drift detectors surface trace likeness app scenarios browser"
    tool rustc "$compiled" "$(toolchain rustc)" --version
    tool cargo "fmt $compiled" "$(toolchain cargo)" --version
    tool clippy-driver "clippy app" "$(toolchain clippy-driver)" --version
    tool rustfmt "fmt app" "$(toolchain rustfmt)" --version
    tool rustdoc doc "$(toolchain rustdoc)" --version
    tool cargo-deny deny "$(found cargo-deny)" --version
    kani=$HOME/.kani/kani-0.68.0/bin
    tool kani-driver proofs "$kani/kani-driver" --version
    tool cbmc proofs "$kani/cbmc" --version
    tool lean proofs "$(cd lean 2>/dev/null && elan which lean 2>/dev/null)" --version
    tool shellcheck shell "$(found shellcheck)" --version
    tool typos typos "$(found typos)" --version
    tool node "tsc lint likeness app scenarios browser" "$(found node)" --version
    tool git "secrets app" "$(found git)" --version
    # The guard's, by its whole path: another may be first in PATH.
    tool python3 guard /usr/bin/python3 --version
    tool gitleaks secrets "$(found gitleaks)" version
    tool chromium-headless-shell "likeness app scenarios browser" "$(browser "$passed")" --version
    # The database is a container's: its image has the hash.
    lanes=$(among "$passed" "likeness app scenarios browser")
    image=$(docker inspect --format '{{.Image}}' ignibyte_framework-db 2>/dev/null)
    case "$lanes/$image" in
        [a-z]*/sha256:*)
            told postgres "${image#sha256:}" "$lanes" "$(docker inspect --format '{{.Config.Image}}' ignibyte_framework-db 2>/dev/null)"
            ;;
        *) untold postgres ;;
    esac
    for name in ignibyte ignibyte-gates trial; do
        bytes=$(sed -n "s/^$name [a-z]* //p" "$notes" 2>/dev/null | sort -u)
        lanes=$(among "$passed" "$(sed -n "s/^$name \([a-z]*\) .*/\1/p" "$notes" 2>/dev/null | tr '\n' ' ')")
        file=$(built "$name")
        # Two builds in one gate are two lines here, and equal neither.
        if [ -n "$lanes" ] && [ -f "$file" ] && [ "$bytes" = "$(hash_of "$file")" ]; then
            told "$name" "$bytes" "$lanes" "built from this tree"
        else
            untold "$name"
        fi
    done
}

case "${1:-}" in
    note) note "${2:-}" ;;
    tell)
        shift
        tell "$@"
        ;;
    *)
        echo "usage: bin/tools.sh note <lane> | tell <notes> <lane>…" >&2
        exit 2
        ;;
esac
