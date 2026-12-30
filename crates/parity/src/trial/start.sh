#!/bin/bash
# Starts the PostgreSQL of one copy of the trial, in a container with no network and a
# read-only root. $1 is the copy's database, which is also its role. Its data is on a
# tmpfs, and it ends by itself after four hours. When `initdb` fails, the exit code says
# why, since its log goes with the container and is never told.
set -eu
umask 077
name=$1
data=/var/lib/postgresql/data
log=/tmp/initdb.log

if ! initdb --pgdata="$data" --username=postgres --auth-local=peer --auth-host=reject \
    --encoding=UTF8 --locale=en_US.utf8 --no-sync >"$log" 2>&1; then
    says() { grep -qi "$1" "$log"; }
    if says 'invalid locale\|locale name\|locale .* not'; then exit 71; fi
    if says 'authentication method'; then exit 72; fi
    if says 'permission denied\|not permitted\|read-only file system'; then exit 73; fi
    if says 'no space left'; then exit 74; fi
    if says 'could not look up\|cannot be run as root\|user does not exist'; then exit 75; fi
    if says 'cannot allocate\|could not .*shared memory'; then exit 76; fi
    exit 70
fi
printf 'local all postgres peer\nlocal %s %s scram-sha-256\n' "$name" "$name" >"$data/pg_hba.conf" || exit 78

exec timeout --kill-after=10s 4h postgres -D "$data" \
    -c listen_addresses='' -c unix_socket_directories=/sock -c unix_socket_permissions=0700 \
    -c timezone=UTC -c log_timezone=UTC -c max_connections=30 -c shared_buffers=32MB \
    -c min_wal_size=32MB -c max_wal_size=64MB -c password_encryption=scram-sha-256 \
    -c log_statement=none -c log_min_error_statement=panic -c log_min_duration_statement=-1 \
    -c log_line_prefix='%e '
