#!/bin/sh
# Use the new service policy before touching a running recorder. Quit
# finishes a pending save or refuses the restart. Never force a stop.
set -eu
bin=$1
mode=$2
if ! systemctl --user show-environment >/dev/null 2>&1; then
    echo "No systemd user session here: start $bin/zenithd with your desktop session."
    exit 0
fi
systemctl --user daemon-reload
if [ "$mode" = install ]; then
    systemctl --user enable zenithd.service
fi
if systemctl --user is-active --quiet zenithd.service; then
    "$bin/zenithd" quit || { echo "Recorder still busy. Retry when the save finishes." >&2; exit 1; }
    systemctl --user restart zenithd.service
elif [ "$mode" = install ]; then
    systemctl --user start zenithd.service
fi
