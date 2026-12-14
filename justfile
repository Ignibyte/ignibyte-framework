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

# Rewrite the recipes' goldens from what the recipes write now. Review the diff.
goldens:
    . bin/env.sh && IGNIBYTE_GOLDEN=write cargo test -p ignibyte-recipes --test pins golden
