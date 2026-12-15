#!/bin/bash
# =============================================================================
# bin/renderer.sh — refuse unless this machine draws the visual baselines.
# =============================================================================
# A baseline is compared pixel for pixel with no budget, so one machine draws
# them all: the desktop server (CONSTITUTION §7). `just visual`,
# `just visual-update` and the gate's browser lane call this before they
# build anything. Written for /bin/bash 3.2.
set -u

want_system="Linux x86_64"
want_host="ucsos-devbox"

system=$(uname -sm)
host=$(uname -n)
if [ "$system" != "$want_system" ] || [ "$host" != "$want_host" ]; then
    echo "renderer: the visual baselines render on $want_host ($want_system) only (CONSTITUTION §7); this machine is $host ($system)" >&2
    exit 1
fi
