#!/usr/bin/env bash
# Says whether the Laravel Rust pin is behind upstream's newest release tag.
#
# Usage: bin/upstream.sh [pin]
#   pin                    the tag to compare (default: PIN below)
#   IGNIBYTE_UPSTREAM_URL  the remote to ask (default: laravel/rust-framework)
#
# It warns and never fails: /work runs it as pre-flight, and a network outage
# must not block a session. The pin moves only in a ticket (plan.md).
set -u

# The pin, until Cargo.toml names laravel-rust (TICKET-002), which then
# becomes the source and this line goes.
PIN=v0.3.0

pin=${1:-$PIN}
# Cargo writes a version without the tag's leading v (0.3.0); compare tags.
case $pin in v*) ;; *) pin=v$pin ;; esac
url=${IGNIBYTE_UPSTREAM_URL:-https://github.com/laravel/rust-framework}

if ! tags=$(GIT_TERMINAL_PROMPT=0 timeout 20 git ls-remote --tags --refs "$url" 2>/dev/null); then
  printf 'upstream: could not reach %s; pin %s not checked\n' "$url" "$pin"
  exit 0
fi

newest=$(printf '%s\n' "$tags" | sed -n 's|.*refs/tags/\(v[0-9][0-9.]*\)$|\1|p' | sort -V | tail -n 1)
if [ -z "$newest" ]; then
  printf 'upstream: %s lists no release tags; pin %s not checked\n' "$url" "$pin"
  exit 0
fi

if [ "$newest" = "$pin" ]; then
  printf 'upstream: laravel-rust pin %s is current (newest %s)\n' "$pin" "$newest"
elif [ "$(printf '%s\n%s\n' "$pin" "$newest" | sort -V | tail -n 1)" = "$newest" ]; then
  printf 'upstream: BEHIND: laravel-rust pin %s, newest %s; a pin-move ticket is due\n' "$pin" "$newest"
else
  printf 'upstream: pin %s is newer than upstream'"'"'s newest tag %s; check the pin\n' "$pin" "$newest"
fi
exit 0
