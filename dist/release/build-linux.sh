#!/bin/sh
# Build the Linux release file for the version in Cargo.toml:
#   out/zenith-<version>-linux-x86_64.tar.gz
# holding one folder: the two programs (bin/), the Qt the app was built
# against (lib/zenith/<version>/, see bundle-qt.sh), the launcher entry,
# the icon, the service, and install.sh, which puts them all in place for
# a first install. An installed copy takes its updates from the same file.
set -eu
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# ZENITH_OWN_QT: the app looks for Qt in the folder it comes with (app/build.rs).
ZENITH_OWN_QT=1 cargo build --release --locked -p zenith-daemon -p zenith
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
name="zenith-$version-linux-x86_64"
to="$stage/$name"
bin="${CARGO_TARGET_DIR:-target}/release"
install -Dm755 "$bin/zenith-clips" "$bin/zenithd" -t "$to/bin"
install -m755 dist/release/install.sh "$to/"
install -m644 dist/release/restart-service.sh dist/release/legacy-zenithd.service "$to/"
install -m644 dist/zenith-clips.desktop dist/zenithd.service dist/icons/zenith-clips.svg "$to/"
./dist/release/bundle-qt.sh "$to/bin/zenith-clips" "$to/lib/zenith/$version"
./dist/release/notices.sh "$to/lib/zenith/$version"
out=${ZENITH_RELEASE_OUT:-out}
mkdir -p "$out"
tar -czf "$out/$name.tar.gz" --owner=0 --group=0 -C "$stage" "$name"
echo "$out/$name.tar.gz"
