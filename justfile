# Recipes for this repository. Source bin/env.sh first.

default:
    @just --list

# The full gate, which writes the receipt when green (run it in the background).
gate:
    bash bin/gate.sh --diff

# The gate without the browser lane; writes no receipt.
gate-fast:
    bash bin/gate.sh --fast

# The guard's contract pin.
guard:
    bash bin/guard-selftest.sh

# Says whether the Laravel Rust pin is behind upstream's newest tag.
upstream:
    bash bin/upstream.sh
