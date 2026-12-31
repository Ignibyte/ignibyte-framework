#!/bin/bash
# =============================================================================
# bin/trial.sh setup | serve | build | gate-db | scenarios [<name>]… | audit | likeness — the trial app (trial/).
# =============================================================================
# - setup: the role ignibyte_trial and its two databases in this project's
#   container (bin/db.sh), each with PUBLIC's CONNECT revoked; trial/.env
#   from .env.example with the database URL, 127.0.0.1:8093 and a fresh
#   app key; the npm packages from the lock; the build; the migrations.
#   Run it again at any time: it changes nothing that is already right.
# - build: the stylesheet (npm run build) and the binary (cargo build --locked).
# - serve: both built, then the app in the foreground on 127.0.0.1:8093, with
#   exec, so the caller's PID is the server's: stop it with kill -TERM.
# - gate-db: ignibyte_trial_gate dropped to empty and migrated, for the
#   browser lane.
# - scenarios: the product's scenarios (`ignibyte scenarios`, which must be
#   built) on ignibyte_trial_gate, which it empties; those named, or all.
# - audit: each page of the trial audited (`ignibyte audit`), on the same.
# - likeness: the trial's page made from a draft held to it (`ignibyte vibe
#   likeness`), on the same.
# - url <database>: the URL of one of this project's databases, made when it
#   is missing; bin/new-app.sh's app has its own.
#
# The role's password is generated into var/db/ignibyte_trial.password
# (mode 600, ignored by git); trial/.env is ignored too.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=bin/env.sh
. "$root/bin/env.sh"
trial="$root/trial"
binary="$trial/target/debug/ignibyte-trial"
password_file="$root/var/db/ignibyte_trial.password"
role=ignibyte_trial
port=5493

password() {
    if [ ! -f "$password_file" ]; then
        mkdir -p "$root/var/db"
        (umask 077 && openssl rand -hex 24 > "$password_file")
    fi
    cat "$password_file"
}

# The URL of `database` for the trial's role.
url() {
    echo "postgres://$role:$(password)@127.0.0.1:$port/$1"
}

databases() {
    bash "$root/bin/db.sh" psql -q <<SQL
SELECT 'CREATE ROLE $role LOGIN' WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = '$role')\gexec
ALTER ROLE $role LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS PASSWORD '$(password)';
SELECT 'CREATE DATABASE ignibyte_trial OWNER $role' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = 'ignibyte_trial')\gexec
SELECT 'CREATE DATABASE ignibyte_trial_gate OWNER $role' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = 'ignibyte_trial_gate')\gexec
REVOKE CONNECT, TEMPORARY ON DATABASE ignibyte_trial FROM PUBLIC;
REVOKE CONNECT, TEMPORARY ON DATABASE ignibyte_trial_gate FROM PUBLIC;
SQL
}

# Sets `key` to `value` in trial/.env, adding the line when it is missing.
set_env() {
    if grep -q "^$1=" "$trial/.env"; then
        sed -i.bak "s|^$1=.*|$1=$2|" "$trial/.env" && rm -f "$trial/.env.bak"
    else
        echo "$1=$2" >> "$trial/.env"
    fi
}

environment() {
    if [ ! -f "$trial/.env" ]; then
        (umask 077 && cp "$trial/.env.example" "$trial/.env")
    fi
    set_env APP_NAME '"Ignibyte Trial"'
    set_env APP_URL http://127.0.0.1:8093
    set_env SERVER_HOST 127.0.0.1
    set_env SERVER_PORT 8093
    set_env DATABASE_URL "$(url ignibyte_trial)"
}

build() {
    (cd "$trial" && npm run --silent build && cargo build --locked)
}

case "${1:-}" in
    setup)
        bash "$root/bin/db.sh" up
        databases
        environment
        (cd "$trial" && npm ci --no-audit --no-fund)
        build
        # key:generate refuses a key that is already set, which keeps it.
        if ! grep -q '^APP_KEY=.' "$trial/.env"; then
            (cd "$trial" && "$binary" key:generate)
        fi
        (cd "$trial" && "$binary" migrate --force)
        echo "trial: ready; \`just trial-serve\` serves it on http://127.0.0.1:8093"
        ;;
    build)
        build
        ;;
    serve)
        build
        cd "$trial"
        exec "$binary"
        ;;
    gate-db)
        databases
        (cd "$trial" && DATABASE_URL=$(url ignibyte_trial_gate) "$binary" migrate:fresh --force)
        # The files of the rows just emptied go with them: the suite stores
        # its files on the scenarios' disk, never on the trial's own.
        rm -rf -- "$trial/storage/app/scenarios"
        ;;
    audit)
        databases
        cd "$trial"
        SCENARIO_DATABASE_URL=$(url ignibyte_trial_gate) exec "$root/target/debug/ignibyte" audit
        ;;
    likeness)
        databases
        cd "$trial"
        SCENARIO_DATABASE_URL=$(url ignibyte_trial_gate) exec "$root/target/debug/ignibyte" vibe likeness
        ;;
    scenarios)
        databases
        cd "$trial"
        SCENARIO_DATABASE_URL=$(url ignibyte_trial_gate) exec "$root/target/debug/ignibyte" scenarios "${@:2}"
        ;;
    url)
        case "${2:-}" in
            ignibyte_[a-z_]*) ;;
            *) echo "trial: a database's name starts with ignibyte_" >&2; exit 2 ;;
        esac
        bash "$root/bin/db.sh" psql -q >/dev/null <<SQL
SELECT 'CREATE DATABASE $2 OWNER $role' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = '$2')\gexec
REVOKE CONNECT, TEMPORARY ON DATABASE $2 FROM PUBLIC;
SQL
        url "$2"
        ;;
    *)
        echo "usage: bin/trial.sh setup | build | serve | gate-db | scenarios [<name>]… | audit | likeness | url <database>" >&2
        exit 2
        ;;
esac
