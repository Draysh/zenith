#!/bin/sh
# Native Qt regression gate. Never use the caller's settings, recorder or Trash.
set -eu
binary=$(realpath "${1:?pass the zenith-clips executable}")
shift # Optional editor switches apply to every test window.
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export HOME="$scratch/home" XDG_RUNTIME_DIR="$scratch/runtime" QT_QPA_PLATFORM=offscreen
export QT_QUICK_BACKEND=software ZENITH_SOCKET="$scratch/no-recorder.sock"
mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR"
video="$scratch/video.mp4"
ffmpeg -v error -f lavfi -i testsrc2=size=480x270:rate=30 -f lavfi -i sine \
    -map 0:v -map 1:a -map 1:a -map 1:a -map 1:a -map 1:a -map 1:a -map 1:a -map 1:a \
    -c:v libx264 -preset ultrafast -c:a aac -t 9 "$video"
profile() {
    export ZENITH_TEST_DIR="$scratch/$1"
    export XDG_CONFIG_HOME="$ZENITH_TEST_DIR/config" XDG_DATA_HOME="$ZENITH_TEST_DIR/data" XDG_CACHE_HOME="$ZENITH_TEST_DIR/cache"
    log="$XDG_DATA_HOME/zenith-clips/logs/zenith-clips.log"
}
check_log() {
    cat "$log"
    if grep -Ei 'binding loop|database is locked|TypeError|ReferenceError|is not a type|Cannot assign|Unable to assign|failed to load component|librarytest: FAIL' "$log"; then exit 1; fi
    grep -q "$1" "$log"
}
profile library
# A stale feed path points at a real, distinct recording.
ffmpeg -v error -f lavfi -i color=red:size=160x90 -t 1 "$scratch/other.mp4"
timeout 75s "$binary" "$@" --librarytest "$video" --input-test --dense-tags --recovery-test --sharing-tests "$scratch/other.mp4" --size 900x600 &
pid=$!
i=0
while ! grep -q '4 clips trashed leave' "$log" 2>/dev/null; do
    i=$((i + 1))
    if [ "$i" -gt 300 ]; then cat "$log"; exit 1; fi
    sleep 0.05
done
# A second, ordinary window must not finalize the first window's live batch.
timeout 15s "$binary" "$@" --shot "$scratch/check.png"
# Simulate a backup tool changing only the modified time of the imported test clip.
i=0
while ! grep -q 'librarytest: touch clip ' "$log"; do
    i=$((i + 1))
    if [ "$i" -gt 1500 ] || ! kill -0 "$pid" 2>/dev/null; then cat "$log"; exit 1; fi
    sleep 0.02
done
imported=$(sed -n 's/^.*librarytest: touch clip //p' "$log")
case "$imported" in "$ZENITH_TEST_DIR"/Videos/Clips/*) ;; *) exit 1 ;; esac
touch -m -- "$imported"
# Replace an export after it has been copied once. Copy again must leave
# the unrelated clipboard selection alone and retire the stale card.
i=0
while ! grep -q 'librarytest: replace output ' "$log"; do
    i=$((i + 1))
    if [ "$i" -gt 3000 ] || ! kill -0 "$pid" 2>/dev/null; then cat "$log"; exit 1; fi
    sleep 0.02
done
replace=$(sed -n 's/^.*librarytest: replace output //p' "$log")
case "$replace" in "$ZENITH_TEST_DIR"/*) ;; *) exit 1 ;; esac
mv "$replace" "$scratch/original-export.mp4"
cp "$video" "$replace"
# Simulate another window clearing edits while the last export is running.
i=0
while ! grep -q 'librarytest: external edit now' "$log"; do
    i=$((i + 1))
    if [ "$i" -gt 1600 ] || ! kill -0 "$pid" 2>/dev/null; then cat "$log"; exit 1; fi
    sleep 0.02
done
test "$(sqlite3 -cmd '.timeout 3000' "$XDG_DATA_HOME/zenith-clips/library.db" "UPDATE clips SET edit=NULL WHERE game='Library test moved' AND edit IS NOT NULL; SELECT changes();")" = 1
wait "$pid" || { cat "$log"; exit 1; }
test -s "$scratch/check.png"
check_log 'librarytest: all well'
# Guard against passing the classic branch if the preview opt-in stops
# enabling the grid or player. LibraryTest checks the exact geometry.
case " $* " in
    *" --moonrise "*)
        grep -q 'keeps at least three columns within the viewport' "$log"
        grep -q 'Forma video at 1280x840' "$log"
        grep -q 'compact player and export remain available' "$log"
        grep -q 'Delete keeps the previously selected second part' "$log"
        grep -q 'cinema failure explains how to reach export details' "$log"
        grep -q 'Moonrise export footer stable during completion' "$log"
        ;;
esac
grep -q 'completion dismisses stop confirmation' "$log"
grep -q 'a save veto keeps the export alive' "$log"
grep -q 'a replaced export cannot be shared again' "$log"
grep -q 'one undo restores the entire trim' "$log"
grep -q 'each imported track has a distinct mute action' "$log"
live=$(sed -n 's/^.*librarytest: live export //p' "$log")
test "$(ffprobe -v error -select_streams v -show_entries stream=width -of csv=p=0 "$live")" = 480
profile settings
timeout 20s "$binary" "$@" --settings --selftest --size 900x600
check_log 'selftest: settings'
grep -q 'selftest: focused settings exit passed' "$log"
grep -q 'selftest: command update handoff passed' "$log"
grep -q 'selftest: restart guard and missing input passed' "$log"
grep -q 'selftest: stale settings cannot re-enable the microphone' "$log"
grep -q '^microphone = false' "$XDG_CONFIG_HOME/zenith-clips/config.toml"
grep -q '^buffer_secs = 90' "$XDG_CONFIG_HOME/zenith-clips/config.toml"
profile settings-close
timeout 20s "$binary" "$@" --settings --selftest --size 900x600 --close-settings
grep -Fq "/Before close\"" "$XDG_CONFIG_HOME/zenith-clips/config.toml"
echo "Closing Settings committed the focused folder."
profile setup
timeout 15s "$binary" "$@" --welcome --welcome-at 2 --selftest --size 900x600 --defer-consent
check_log 'recording allowed false'
grep -q 'selftest: stale untouched setup blocked and choices reviewed' "$log"
test ! -e "$XDG_DATA_HOME/zenith-clips/welcomed"
timeout 15s "$binary" "$@" --welcome --welcome-at 2 --selftest --size 900x600
check_log 'recording allowed true'
grep -q 'selftest: consent invalidates a queued microphone change' "$log"
test -f "$XDG_DATA_HOME/zenith-clips/welcomed"
profile editor
timeout 55s "$binary" "$@" --edit --selftest --test-clip "$video" --size 900x600 || { cat "$log"; exit 1; }
check_log 'selftest: undone; the clip is as it was'
file=$(sed -n 's/^.*selftest: exported \(.*\) [0-9]* bytes ok$/\1/p' "$log")
test -s "$file"
test "$(stat -c %s "$file")" -le 20000000
test "$(ffprobe -v error -show_entries stream=codec_type -of csv=p=0 "$file" | sort)" = "$(printf 'audio\nvideo')"
duration=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$file")
awk -v d="$duration" 'BEGIN {exit !(d > 6.1 && d < 6.5)}'

# Closing during Undo must release the window without waiting on system
# Trash. Keep the helper in this disposable profile, including its PATH.
profile closing
mkdir -p "$scratch/fake-bin"
cat > "$scratch/fake-bin/gio" <<'STUB'
#!/bin/sh
set -eu
test "$1" = trash
test "$#" = 2
case "$2" in "$ZENITH_TEST_DIR"/Videos/Clips/*) ;; *) exit 2 ;; esac
sleep 1
mv "$2" "$ZENITH_TEST_DIR/disposed.mp4"
STUB
chmod +x "$scratch/fake-bin/gio"
PATH="$scratch/fake-bin:$PATH" timeout 8s "$binary" "$@" --selftest --test-clip "$video" --close-on-undo
test ! -e "$ZENITH_TEST_DIR/disposed.mp4"
i=0
while [ ! -f "$ZENITH_TEST_DIR/disposed.mp4" ]; do
    i=$((i + 1))
    if [ "$i" -gt 180 ]; then cat "$log"; exit 1; fi
    sleep 0.1
done
cmp "$video" "$ZENITH_TEST_DIR/disposed.mp4"
sleep 0.2
test "$(sqlite3 "$XDG_DATA_HOME/zenith-clips/library.db" 'SELECT count(*) FROM clips')" = 7
echo "Closed during Undo and settled one batch asynchronously."

# An unrelated probe must not delay --open. Stall the scanner until this
# window closes, and make all eight waveforms fail in the same extraction.
profile direct
export HOME="$ZENITH_TEST_DIR/home"
folder="$HOME/Videos/Clips"
mkdir -p "$folder" "$XDG_DATA_HOME/zenith-clips" "$XDG_CONFIG_HOME/zenith-clips" "$ZENITH_TEST_DIR/bin"
touch "$XDG_DATA_HOME/zenith-clips/welcomed"
printf '[updates]\ncheck=false\n' > "$XDG_CONFIG_HOME/zenith-clips/config.toml"
cp "$video" "$folder/target.mp4"
timeout 15s "$binary" "$@" --shot "$scratch/indexed.png"
test "$(sqlite3 "$XDG_DATA_HOME/zenith-clips/library.db" 'SELECT count(*) FROM clips')" = 1
cp "$video" "$folder/unrelated.mp4"
export REAL_FFMPEG REAL_FFPROBE
REAL_FFMPEG=$(command -v ffmpeg)
REAL_FFPROBE=$(command -v ffprobe)
cat > "$ZENITH_TEST_DIR/bin/ffprobe" <<'STUB'
#!/bin/sh
case "$*" in
    *unrelated.mp4*)
        touch "$ZENITH_TEST_DIR/blocked"
        while test -d "$ZENITH_TEST_DIR" && kill -0 "$PPID" 2>/dev/null; do sleep 0.1; done
        exit 1 ;;
esac
exec "$REAL_FFPROBE" "$@"
STUB
cat > "$ZENITH_TEST_DIR/bin/ffmpeg" <<'STUB'
#!/bin/sh
case "$*" in
    *s16le*) echo "$*" >>"$ZENITH_TEST_DIR/wave-attempts"; exit 1 ;;
esac
exec "$REAL_FFMPEG" "$@"
STUB
chmod +x "$ZENITH_TEST_DIR/bin/ffmpeg" "$ZENITH_TEST_DIR/bin/ffprobe"
PATH="$ZENITH_TEST_DIR/bin:$PATH" timeout 15s "$binary" "$@" --open "$folder/target.mp4" --shot "$scratch/direct.png"
test -s "$scratch/direct.png"
test -f "$ZENITH_TEST_DIR/blocked"
check_log 'no waveforms for .*target.mp4'
test "$(wc -l < "$ZENITH_TEST_DIR/wave-attempts")" = 1
grep -q '0:a:7' "$ZENITH_TEST_DIR/wave-attempts"
echo "Opened the indexed clip during an unrelated scan and attempted all eight waveforms once."

# A plain 8-bit gradient produces long horizontal bands on the empty
# library. Most rows between the sidebar and the message should mix two
# adjacent blue values, without introducing visible grain.
if [ "${1:-}" = --forma-editor ]; then
    profile backdrop
    timeout 15s "$binary" "$@" --forma-demo --size 1280x720 --shot "$scratch/backdrop.png"
    ffmpeg -v error -i "$scratch/backdrop.png" -vf crop=256:480:320:160,extractplanes=b \
        -frames:v 1 -pix_fmt gray -f rawvideo "$scratch/blue"
    od -An -v -tu1 -w256 "$scratch/blue" | awk '
        { lo = hi = $1
          for (i = 2; i <= NF; i++) {
              if ($i < lo) lo = $i
              if ($i > hi) hi = $i
          }
          if (hi - lo == 1) mixed++
        }
        END { print mixed+0, "of", NR, "rows have one-level dithering"
              if (NR != 480 || mixed < 450) exit 1 }'
fi
