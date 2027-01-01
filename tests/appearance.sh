#!/bin/sh
# Real starts with a single persistent test profile. --selftest would
# deliberately reset it between launches and hide migration mistakes.
set -eu
binary=$(realpath "${1:?pass the zenith-clips executable}")
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cd "$scratch"
export HOME="$scratch/home" XDG_RUNTIME_DIR="$scratch/runtime" QT_QPA_PLATFORM=offscreen
export QT_QUICK_BACKEND=software ZENITH_SOCKET="$scratch/no-recorder.sock"
export XDG_CONFIG_HOME="$scratch/config" XDG_CACHE_HOME="$scratch/cache" XDG_DATA_HOME="$scratch/data"
export XDG_STATE_HOME="$scratch/state" QT_SCALE_FACTOR=1
mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$scratch/clips"
mkdir config/zenith-clips data/zenith-clips
touch data/zenith-clips/welcomed
cfg=config/zenith-clips/config.toml
cat > "$cfg" <<CONFIG
[library]
dir = "$scratch/clips"
[updates]
check = false
[look]
accent = "#9FCEFF"
action = "#9FCEFF"
CONFIG

# Compare the rendered title and mark. Exclude live recorder status.
shot() {
    label=$1
    shift
    cp "$cfg" snapshot
    timeout 15s "$binary" --settings --size 1000x800 --shot "$scratch/$label.png" "$@"
    cmp "$cfg" snapshot
    ffmpeg -loglevel error -i "$label.png" -vf crop=220:106:0:0 -f rawvideo "$label.raw"
    test -s "$label.raw"
}
shot legacy --classic
cat >> "$cfg" <<'CONFIG'
[moonrise]
accent = "#B58CFF"
action = "#B58CFF"
[appearance]
moonrise = true
reduce_motion = true
CONFIG
shot saved
if cmp -s legacy.raw saved.raw; then echo 'The saved style did not change the header.' >&2; exit 1; fi
shot fallback --classic
cmp legacy.raw fallback.raw
shot reopened
cmp saved.raw reopened.raw
sed -i 's/moonrise = true/moonrise = false/' "$cfg"
shot trial --moonrise
cmp saved.raw trial.raw
shot restored
cmp legacy.raw restored.raw
echo 'Saved launch style, Classic migration and both one-run overrides passed.'
