# Recipes for this repository. Source bin/env.sh first.

default:
    @just --list

# The full gate, which writes the receipt when green (run it in the background).
gate:
    bash bin/gate.sh --diff

# The gate of an ordinary feature: the first seventeen lanes and its affected
# cases. It asks the planning records whether that is enough.
gate-feature:
    bash bin/gate.sh --feature

# The affected cases of the plan alone; writes no receipt. For others, name each
# in quotes after `bin/gate.sh --affected`.
gate-affected:
    bash bin/gate.sh --affected

# The gate without its slow lanes; writes no receipt.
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

# Rewrite the recipes' goldens from what the recipes write now, the
# shell's, the roles' and the row pages' first, which others are made from.
# Review the diff.
goldens:
    . bin/env.sh && IGNIBYTE_GOLDEN=write cargo test -q -p ignibyte-recipes --test pins shell_recipe_matches_its_golden
    . bin/env.sh && IGNIBYTE_GOLDEN=write cargo test -q -p ignibyte-recipes --test pins role_recipe_matches_its_golden
    . bin/env.sh && IGNIBYTE_GOLDEN=write cargo test -q -p ignibyte-recipes --test pins a_page_about_a_row_matches_its_golden
    . bin/env.sh && IGNIBYTE_GOLDEN=write cargo test -p ignibyte-recipes --test pins golden -- --test-threads=1

# Rewrite the trial's surface and its wiki from what its binary says. Review
# the diff.
surface:
    . bin/env.sh && bash bin/trial.sh build && cargo run --quiet --locked -p ignibyte-recipes -- surface --root trial

# Run the screenshot tests against their baselines.
visual: _renderer
    . bin/env.sh && bash bin/trial.sh build && bash bin/trial.sh gate-db && cd tests/browser && npx --no-install playwright test --project visual

# Rewrite the screenshot baselines that changed; the only writer of one. Look at each.
visual-update: _renderer
    . bin/env.sh && bash bin/trial.sh build && bash bin/trial.sh gate-db && cd tests/browser && npx --no-install playwright test --project visual --update-snapshots=changed

# Rewrite the icons from `lucide-static` at the version given. Review the diff.
icons version:
    . bin/env.sh && folder=$(mktemp -d) && npm pack --silent --pack-destination "$folder" "lucide-static@{{ version }}" && tar -xzf "$folder"/*.tgz -C "$folder" && python3 -I bin/icons.py "$folder/package" crates/views/src/icons.txt

# Refuse unless this machine draws the baselines (CONSTITUTION §7).
_renderer:
    @bash bin/renderer.sh
