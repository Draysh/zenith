#!/bin/sh
# Install the Zenith in this folder for this user: the recorder and the app
# in ~/.local/bin, the Qt the app comes with in ~/.local/lib/zenith, the
# recorder started with the desktop session, the app in the launcher.
# Run it again to install over what is there.
set -eu
cd "$(dirname "$0")"
bin=$HOME/.local/bin
root=$HOME/.local/lib/zenith
mkdir -p "$bin" "$root"
# Use the updater's directory lock. A manual install supersedes a
# pending trial only after both programs have been put in place.
exec 9< "$bin"
flock -x 9
stage=$(mktemp -d "$bin/.zenith-install.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
install -m755 bin/zenithd bin/zenith-clips -t "$stage"
for libs in lib/zenith/*/; do
    [ -d "$libs" ] || continue # source builds use system Qt
    version=$(basename "$libs")
    fresh=$(mktemp -d "$root/.install.XXXXXXXX")
    cp -R "$libs" "$fresh/runtime" || { rm -rf "$fresh"; exit 1; }
    if [ -e "$root/$version" ]; then mv -T "$root/$version" "$fresh/old"; fi
    if ! mv -T "$fresh/runtime" "$root/$version"; then
        if [ -d "$fresh/old" ]; then mv -T "$fresh/old" "$root/$version"; fi
        exit 1
    fi
    rm -rf "$fresh"
done
mv -fT "$stage/zenith-clips" "$bin/zenith-clips"
mv -fT "$stage/zenithd" "$bin/zenithd"
rm -f "$bin/.zenith-update.json" "$bin/.zenith-rolled-back" \
      "$bin/.zenith-clips.old" "$bin/.zenithd.old" "$bin/.zenith-clips.new" "$bin/.zenithd.new"
unit=$HOME/.config/systemd/user/zenithd.service
if [ ! -L "$unit" ] && { [ ! -e "$unit" ] || cmp -s legacy-zenithd.service "$unit"; }; then
    install -Dm644 zenithd.service "$unit"
fi
flock -u 9
exec 9<&-
# The launcher's PATH often lacks ~/.local/bin, so point Exec at the file.
mkdir -p "$HOME/.local/share/applications"
sed "s|^Exec=zenith-clips\$|Exec=$HOME/.local/bin/zenith-clips|" zenith-clips.desktop \
    > "$HOME/.local/share/applications/zenith-clips.desktop"
install -Dm644 zenith-clips.svg "$HOME/.local/share/icons/hicolor/scalable/apps/zenith-clips.svg"
sh ./restart-service.sh "$bin" install
echo "Installed. Open Zenith from the launcher; \`$HOME/.local/bin/zenithd doctor\` says whether everything is in place."
