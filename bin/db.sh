#!/bin/bash
# =============================================================================
# bin/db.sh up | down | psql | status — this project's PostgreSQL 18.
# =============================================================================
# One docker container, ignibyte_framework-db, bound to 127.0.0.1:5493 only,
# its data in the named volume ignibyte_framework-db-data. Other stacks on
# this server run their own databases in ddev containers: this script names
# only its own container and volume, and never stops anything else.
#
# The superuser's password is generated on first `up` into
# var/db/postgres.env (mode 600, ignored by git) and handed to docker as an
# env file. `psql` runs inside the container over its local socket, so the
# scripts never need the password.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
name=ignibyte_framework-db
volume=ignibyte_framework-db-data
image=postgres:18
port=5493
env_file="$root/var/db/postgres.env"

running() {
    [ "$(docker inspect --format '{{.State.Running}}' "$name" 2>/dev/null)" = true ]
}

ready() {
    i=0
    until docker exec "$name" pg_isready -q -U postgres -h 127.0.0.1; do
        i=$((i + 1))
        if [ "$i" -ge 60 ]; then
            echo "db: $name did not accept connections within 60 s" >&2
            return 1
        fi
        sleep 1
    done
}

case "${1:-}" in
    up)
        mkdir -p "$root/var/db"
        if [ ! -f "$env_file" ]; then
            (umask 077 && printf 'POSTGRES_PASSWORD=%s\n' "$(openssl rand -hex 24)" > "$env_file")
        fi
        if running; then
            echo "db: $name is running on 127.0.0.1:$port"
        elif docker inspect "$name" >/dev/null 2>&1; then
            docker start "$name" >/dev/null
        else
            docker run -d --name "$name" \
                --restart unless-stopped \
                -p "127.0.0.1:$port:5432" \
                -v "$volume:/var/lib/postgresql" \
                --env-file "$env_file" \
                "$image" >/dev/null
        fi
        ready
        echo "db: $name ready on 127.0.0.1:$port ($(docker exec "$name" postgres --version))"
        ;;
    down)
        # Stops the container; the volume, and so the data, stays.
        docker stop "$name" >/dev/null
        echo "db: $name stopped"
        ;;
    psql)
        shift
        running || { echo "db: $name is not running; run \`just db-up\`" >&2; exit 1; }
        if [ -t 0 ]; then
            exec docker exec -it "$name" psql -U postgres "$@"
        fi
        exec docker exec -i "$name" psql -U postgres -v ON_ERROR_STOP=1 "$@"
        ;;
    status)
        if running; then
            echo "db: $name running, $(docker port "$name" 5432)"
        else
            echo "db: $name is not running"
            exit 1
        fi
        ;;
    *)
        echo "usage: bin/db.sh up | down | psql [args] | status" >&2
        exit 2
        ;;
esac
