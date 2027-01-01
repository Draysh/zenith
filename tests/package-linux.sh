#!/bin/sh
# Exercise the shipped installer without connecting to a desktop session.
set -eu
archive=$(realpath "${1:?pass the Zenith tarball}")
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export HOME="$scratch/home" XDG_RUNTIME_DIR="$scratch/runtime"
mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR" "$scratch/bin"
printf '#!/bin/sh\nexit 1\n' > "$scratch/bin/systemctl"
chmod +x "$scratch/bin/systemctl"
export PATH="$scratch/bin:$PATH"
tar xzf "$archive" -C "$scratch"
installer=$(echo "$scratch"/zenith-*/install.sh)
"$installer"
bin=$HOME/.local/bin
# The main entry follows the saved startup setting. Explicit one-shot
# appearances must launch this same install, even without ~/.local/bin on PATH.
desktop=$HOME/.local/share/applications/zenith-clips.desktop
grep -E '^(Exec=|Actions=|\[Desktop Action )' "$desktop" > "$scratch/launcher"
cmp - "$scratch/launcher" <<EOF
Exec="$bin/zenith-clips"
Actions=Moonrise;Classic;
[Desktop Action Moonrise]
Exec="$bin/zenith-clips" --moonrise
[Desktop Action Classic]
Exec="$bin/zenith-clips" --classic
EOF
unit=$HOME/.config/systemd/user/zenithd.service
cmp dist/zenithd.service "$unit"
cp dist/release/legacy-zenithd.service "$unit"
# A manual installation during a trial must wait for the in-app
# updater, and leave the installed pair free to update again.
printf '%s\n' '{"from":"0.1.0","to":"0.2.0","starts":0,"programs":["zenith-clips","zenithd"]}' > "$bin/.zenith-update.json"
for file in .zenith-rolled-back .zenith-clips.old .zenithd.old .zenith-clips.new .zenithd.new; do
    echo stale > "$bin/$file"
done
exec 8< "$bin"
flock -x 8
"$installer" 8<&- &
installing=$!
sleep 0.1
kill -0 "$installing"
test -f "$bin/.zenith-update.json"
flock -u 8
exec 8<&-
wait "$installing"
for file in .zenith-update.json .zenith-rolled-back .zenith-clips.old .zenithd.old .zenith-clips.new .zenithd.new; do
    test ! -e "$bin/$file"
done
cmp dist/zenithd.service "$unit"
echo '# My override' >> "$unit"
cp "$unit" "$scratch/custom"
"$installer"
cmp "$scratch/custom" "$unit"
for program in zenith-clips zenithd; do
    cmp "$(dirname "$installer")/bin/$program" "$bin/$program"
done

# Test the restart path in isolation. No restart is safe if a pending
# save causes the recorder to decline Quit.
helper=$(dirname "$installer")/restart-service.sh
printf '#!/bin/sh\necho "$*" >> "$HOME/service.calls"\n' > "$scratch/bin/systemctl"
printf '#!/bin/sh\necho "$*" >> "$HOME/service.calls"\nexit "${BUSY:-0}"\n' > "$scratch/bin/zenithd"
chmod +x "$scratch/bin/zenithd"
if BUSY=1 sh "$helper" "$scratch/bin" update; then exit 1; fi
if grep -q restart "$HOME/service.calls"; then exit 1; fi
: > "$HOME/service.calls"
sh "$helper" "$scratch/bin" update
printf '%s\n' '--user show-environment' '--user daemon-reload' '--user is-active --quiet zenithd.service' \
    'quit' '--user restart zenithd.service' | cmp - "$HOME/service.calls"
printf '#!/bin/sh\nexit 1\n' > "$scratch/bin/systemctl"
rm "$scratch/bin/zenithd"
echo "Verified trial cleanup, custom unit preservation and safe service restart"
runtime=$(echo "$HOME"/.local/lib/zenith/*)
for file in LICENSE dist/NOTICES.md app/fonts/OFL-*.txt; do
    cmp "$file" "$runtime/notices/${file##*/}"
done
(cd "$runtime" && find . -type f | LC_ALL=C sort) > "$scratch/actual"
cmp "$scratch/actual" "$runtime/notices/files.txt"
grep -q '^=== rusqlite ' "$runtime/notices/rust-notices.txt"
grep -q '^=== cxx-qt ' "$runtime/notices/rust-notices.txt"
grep -q 'zenith-core ' "$runtime/notices/rust-dependencies.txt"
if test -f "$runtime/notices/runtime-packages.txt"; then
    for pair in qt6-base:LGPL-3.0-only.txt icu:LICENSE libjpeg-turbo:README.ijg; do
        if grep -q "^${pair%:*} " "$runtime/notices/runtime-packages.txt"; then
            test -s "$runtime/notices/runtime/${pair%:*}/${pair#*:}"
        fi
    done
fi
grep -q 'libQt6Quick' "$scratch/actual"
echo "Verified $(wc -l < "$scratch/actual") installed runtime files"
# Both styles, in the package's own Qt. Only Qt's testing module, which
# Moonrise is exercised with and no package carries, is lent to it: a whole
# import path would hide a module the package forgot.
mkdir "$scratch/lent"
ln -s "$(qmake6 -query QT_INSTALL_QML)/QtTest" "$scratch/lent/QtTest"
sh tests/ui.sh "$HOME/.local/bin/zenith-clips" --classic
QML_IMPORT_PATH="$scratch/lent" sh tests/ui.sh "$HOME/.local/bin/zenith-clips" --moonrise
