#!/bin/sh
# Someone new starts on the recording format that is best for their graphics
# card. Someone with settings already keeps theirs. The recorder is a
# stand-in that only answers what the card can do.
set -eu
binary=$(realpath "${1:?pass the zenith-clips executable}")
shift
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export QT_QPA_PLATFORM=offscreen
mkdir -p "$scratch/bin"
cat >"$scratch/bin/gpu-screen-recorder" <<'R'
#!/bin/sh
case "$1" in
    --info) printf 'section=video_codecs\n%bsection=image_formats\n' "$CARD" ;;
    --list-capture-options) echo 'DP-1|2560x1440' ;;
    --list-audio-devices) echo 'default_output|Default output' ;;
esac
R
chmod +x "$scratch/bin/gpu-screen-recorder"

# welcome <name> <codecs of the card> [settings already there]
welcome() {
    at="$scratch/$1"
    mkdir -p -m 700 "$at/config/zenith-clips" "$at/home"
    [ -z "${3:-}" ] || printf '%b' "$3" >"$at/config/zenith-clips/config.toml"
    HOME="$at/home" XDG_CONFIG_HOME="$at/config" XDG_DATA_HOME="$at/data" XDG_CACHE_HOME="$at/cache" \
        ZENITH_SOCKET="$at/none.sock" ZENITH_UPDATE_URL=http://127.0.0.1:9 ZENITH_DISPLAYS="$at/none" CARD="$2" PATH="$scratch/bin:$PATH" \
        timeout 60s "$binary" --moonrise --welcome --size 1000x700 --shot "$at/shot.png" --shot-after 2500 >"$at/out" 2>&1 || { cat "$at/out"; exit 1; }
    if grep -Ei 'binding loop|TypeError|ReferenceError|Cannot assign|Unable to assign' "$at/out"; then exit 1; fi
    grep -s '^codec' "$at/config/zenith-clips/config.toml" || echo unset
}
is() { [ "$2" = "$3" ] || { echo "first-format: $1: expected '$3', got '$2'"; exit 1; }; echo "first-format: $1: ok"; }

is "a card with AV1" "$(welcome av1 'h264\nhevc\nav1\n')" 'codec = "av1"'
is "a card without AV1" "$(welcome old 'h264\nhevc\n')" unset
is "no recorder to ask" "$(welcome none '')" unset
is "settings already there" "$(welcome kept 'h264\nhevc\nav1\n' '[capture]\ncodec = "h264"\n')" 'codec = "h264"'
