#!/bin/sh
set -eu
export TAG=v1.2.3
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
linux="$dir/zenith-1.2.3-linux-x86_64.tar.gz"
windows="$dir/Zenith-1.2.3-windows-x86_64-setup.exe"
digest() { sha256sum "$1" | cut -d' ' -f1; }
verify() { sh dist/release/verify-draft.sh "$dir"; }
reject() { if verify 2>/dev/null; then echo "Accepted $1" >&2; exit 1; fi; }
printf linux > "$linux"
printf windows > "$windows"
LINUX_SHA256=$(digest "$linux")
WINDOWS_SHA256=$(digest "$windows")
src="$dir/zenith-1.2.3-source.tar.gz"
SOURCE_SHA256=$(printf source | sha256sum | cut -d' ' -f1)
export LINUX_SHA256 WINDOWS_SHA256 SOURCE_SHA256
reject missing-source
printf wrong > "$src"
reject altered-source
printf source > "$src"
verify
touch "$src.minisig"
touch "$linux.minisig" "$windows.minisig" "$dir/latest.json" "$dir/latest.json.minisig"
verify
touch "$dir/old-setup.exe"
reject extra
unlink "$dir/old-setup.exe"
touch "$dir/.unexpected"
reject hidden
unlink "$dir/.unexpected"
mv "$windows" "$dir/Zenith-1.2.2-windows-x86_64-setup.exe"
reject stale
unlink "$dir/Zenith-1.2.2-windows-x86_64-setup.exe"
reject missing
printf wrong > "$windows"
reject changed
printf windows > "$windows"
verify
printf other > "$linux"
reject altered
