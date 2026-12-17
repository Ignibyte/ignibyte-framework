#!/bin/sh
# Stands in for an app's binary in the surface pin: answers `route:list
# --json` and `list` as Laravel Rust 0.4.0 prints them, cut down.
set -eu

case "${1:-}" in
    route:list)
        cat <<'JSON'
[{"methods":["GET","HEAD"],"uri":"/","domain":null,"handler":"app::http::handlers::welcome::show","middleware":["laravel::session::middleware::StartSession"]},{"methods":["GET","HEAD"],"uri":"/open-tasks","domain":null,"handler":"app::http::handlers::open_tasks::show","middleware":["laravel::session::middleware::StartSession","laravel::auth::middleware::Authenticate"]},{"methods":["POST"],"uri":"/sign-in","domain":null,"handler":"app::http::handlers::auth::store","middleware":[]},{"methods":["PUT"],"uri":"/notes/{id}/edit","domain":null,"handler":"app::http::handlers::notes::update","middleware":[]},{"methods":["DELETE"],"uri":"/notes/{id}","domain":null,"handler":"app::http::handlers::notes::destroy","middleware":[]},{"methods":["GET","HEAD"],"uri":"/inline","domain":null,"handler":"app::http::handlers::open_tasks::inner::show","middleware":[]},{"methods":["GET","HEAD"],"uri":"/{fallback}","domain":null,"handler":"Closure","middleware":[]}]
JSON
        ;;
    list)
        cat <<'TEXT'
Laravel for Rust 0.4.0

Usage: app [OPTIONS] <COMMAND>

Options:
  -q, --quiet           Show errors only

Commands:
  serve                 Serve the application
  list                  List the available commands

 user
  user:create           Create a user

 notes
  notes:prune           Prunes

 route
TEXT
        # clap wraps to the width it is told, under the names.
        if [ "${COLUMNS:-100}" -lt 200 ]; then
            printf '  route:list            List registered\n  routes of the app\n'
        else
            printf '  route:list            List registered routes of the app\n'
        fi
        ;;
    *)
        echo "app.sh: no such command: ${1:-}" >&2
        exit 1
        ;;
esac
