#!/bin/sh
# Install the Zenith in this folder for this user: the recorder and the app
# in ~/.local/bin, the Qt the app comes with in ~/.local/lib/zenith, the
# recorder started with the desktop session, the app in the launcher.
# Run it again to install over what is there.
set -eu
cd "$(dirname "$0")"
install -Dm755 bin/zenithd bin/zenith-clips -t "$HOME/.local/bin"
mkdir -p "$HOME/.local/lib/zenith"
for libs in lib/zenith/*/; do
    version=$(basename "$libs")
    rm -rf "$HOME/.local/lib/zenith/$version"
    cp -R "$libs" "$HOME/.local/lib/zenith/$version"
done
# The launcher's PATH often lacks ~/.local/bin, so point Exec at the file.
mkdir -p "$HOME/.local/share/applications"
sed "s|^Exec=zenith-clips\$|Exec=$HOME/.local/bin/zenith-clips|" zenith-clips.desktop \
    > "$HOME/.local/share/applications/zenith-clips.desktop"
install -Dm644 zenith-clips.svg "$HOME/.local/share/icons/hicolor/scalable/apps/zenith-clips.svg"
# Without systemd for the user, the recorder is left to be started with the
# session by whatever starts things there.
if systemctl --user show-environment >/dev/null 2>&1; then
    install -Dm644 zenithd.service "$HOME/.config/systemd/user/zenithd.service"
    systemctl --user daemon-reload
    systemctl --user enable zenithd.service
    systemctl --user restart zenithd.service
else
    echo "No systemd user session here: start $HOME/.local/bin/zenithd with your desktop session."
fi
echo "Installed. Open Zenith from the launcher; \`$HOME/.local/bin/zenithd doctor\` says whether everything is in place."
