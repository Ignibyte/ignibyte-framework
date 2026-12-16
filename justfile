# Recipes for this repository. Source bin/env.sh first.

default:
    @just --list

# The full gate, which writes the receipt when green (run it in the background).
gate:
    bash bin/gate.sh --diff

# The gate without the browser lane; writes no receipt.
gate-fast:
    bash bin/gate.sh --fast

# The proofs of the laws, and their planted breaks.
proofs:
    bash bin/proofs.sh

# Rewrite the table of the Lean model, which the Rust is held to. Review the
# diff.
table:
    . bin/env.sh && cd lean && lake build && lake exe table > table.txt

# The guard's contract pin.
guard:
    bash bin/guard-selftest.sh

# Says whether the Laravel Rust pin is behind upstream's newest tag.
upstream:
    bash bin/upstream.sh

# This project's PostgreSQL 18 container on 127.0.0.1:5493.
db-up:
    bash bin/db.sh up

# Stops the container; its volume keeps the data.
db-down:
    bash bin/db.sh down

# psql as the superuser, inside the container.
db-psql *args:
    bash bin/db.sh psql {{args}}

# The trial app's databases, .env, packages, build and migrations.
trial-setup:
    bash bin/trial.sh setup

# The trial app on 127.0.0.1:8093, in the foreground.
trial-serve:
    bash bin/trial.sh serve

# Rewrite the recipes' goldens from what the recipes write now, in order: the
# app's reads the shell's, and the list's starts from the crud's. Review the
# diff.
goldens:
    . bin/env.sh && IGNIBYTE_GOLDEN=write cargo test -q -p ignibyte-vibe --test pins
    . bin/env.sh && IGNIBYTE_GOLDEN=write cargo test -q -p ignibyte-recipes --test pins shell_recipe_matches_its_golden
    . bin/env.sh && IGNIBYTE_GOLDEN=write cargo test -p ignibyte-recipes --test pins golden -- --test-threads=1

# Rewrite the trial's surface and its wiki from what its binary says. Review
# the diff.
surface:
    . bin/env.sh && bash bin/trial.sh binary && cargo run --quiet --locked -p ignibyte-recipes -- surface --root trial

# Rewrite the names of the icons from the trial's `lucide-react`. Review the diff,
# and move the version in the recipes with it.
icons:
    . bin/env.sh && python3 -I bin/icons.py trial/node_modules/lucide-react/dist/esm/lucide-react.mjs crates/vibe/src/icons.txt

# Run the screenshot tests against their baselines.
visual: _renderer
    . bin/env.sh && bash bin/trial.sh build && bash bin/trial.sh gate-db && cd tests/browser && npx --no-install playwright test --project visual

# Rewrite the screenshot baselines that changed; the only writer of one. Look at each.
visual-update: _renderer
    . bin/env.sh && bash bin/trial.sh build && bash bin/trial.sh gate-db && cd tests/browser && npx --no-install playwright test --project visual --update-snapshots=changed

# Refuse unless this machine draws the baselines (CONSTITUTION §7).
_renderer:
    @bash bin/renderer.sh
