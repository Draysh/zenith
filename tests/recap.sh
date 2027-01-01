#!/bin/sh
# Plays a session of three short clips through Recap, in a folder of its own.
# Video is drawn with OpenGL, so this one needs a display (a virtual one will
# do): QT_QPA_PLATFORM=offscreen cannot play anything.
set -eu
binary=$(realpath "${1:?pass the zenith-clips executable}")
shift
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export HOME="$scratch/home" ZENITH_SOCKET="$scratch/no-recorder.sock" ZENITH_TEST_DIR="$scratch/a profile"
clips="$ZENITH_TEST_DIR/Videos/Clips/Lantern"
mkdir -p -m 700 "$HOME" "$clips"
n=0
for at in 20-10-00 20-40-00 22-05-00; do
    n=$((n + 1))
    ffmpeg -v error -f lavfi -i "testsrc2=size=320x180:rate=30" -f lavfi -i "sine=$((n * 220))" -t 3.5 \
        -c:v libx264 -preset ultrafast -g 15 -c:a aac "$clips/Lantern 2026-12-30 $at.mp4"
done
timeout 60s "$binary" --forma-demo --moonrise --recaptest --size 1000x640 "$@" >"$scratch/out" 2>&1 || { cat "$scratch/out"; cat "$ZENITH_TEST_DIR"/data/zenith-clips/logs/*.log 2>/dev/null; exit 1; }
cat "$scratch/out" "$ZENITH_TEST_DIR"/data/zenith-clips/logs/*.log | grep 'recaptest' | sort -u
if cat "$scratch/out" "$ZENITH_TEST_DIR"/data/zenith-clips/logs/*.log | grep -Ei 'binding loop|TypeError|ReferenceError|Cannot assign|Unable to assign|recaptest: FAIL'; then exit 1; fi
