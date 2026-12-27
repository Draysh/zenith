#!/bin/sh
# Build Zenith and install it for this user: the recorder and the
# app in ~/.local/bin, the recorder started with the desktop session, the
# app in the launcher.
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked -p zenith-daemon -p zenith
# Share trial reconciliation, service migration and restart behavior
# with the archive installer.
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
ln -s "$(realpath "${CARGO_TARGET_DIR:-target}/release")" "$stage/bin"
cp dist/release/install.sh dist/release/restart-service.sh dist/release/legacy-zenithd.service \
   dist/zenith-clips.desktop dist/icons/zenith-clips.svg dist/zenithd.service "$stage/"
sh "$stage/install.sh"
echo "Installed. Bind a key to:  $HOME/.local/bin/zenithd save"
