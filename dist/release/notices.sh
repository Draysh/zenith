#!/bin/sh
set -eu
dest="${1:?supply the staged version directory}/notices"
mkdir -p "$dest"
install -m644 LICENSE dist/NOTICES.md app/fonts/OFL-*.txt "$dest/"
install -m644 vendor/forma-engine/LICENSE "$dest/Forma-MIT.txt"
install -m644 vendor/forma-engine/THIRD_PARTY.txt "$dest/Forma-third-party.txt"
install -m644 vendor/forma-engine/assets/Outfit-LICENSE "$dest/OFL-Outfit.txt"
install -m644 vendor/forma-engine/assets/OFL-spacegrotesk.txt "$dest/OFL-SpaceGrotesk.txt"
# The Arch release builder copies Qt and its runtime dependencies from
# /usr/lib. Only attribute files matching those exact installed binaries.
if command -v pacman >/dev/null 2>&1; then
    owners=$(mktemp)
    trap 'rm -f "$owners"' EXIT
    for lib in "$1"/lib/*.so.*; do
        test -f "$lib" || continue
        original="/usr/lib/${lib##*/}"
        cmp "$lib" "$original"
        pacman -Qqo "$original" >> "$owners"
    done
    LC_ALL=C sort -u "$owners" -o "$owners"
    : > "$dest/runtime-packages.txt"
    while read -r owner; do
        pacman -Q "$owner" >> "$dest/runtime-packages.txt"
        from="/usr/share/licenses/$owner"
        to="$dest/runtime/$owner"
        case "$owner" in
            qt6-*)
                install -Dm644 -t "$to" "$from/GPL-3.0-only.txt" "$from/LGPL-3.0-only.txt" ;;
            *)
                for notice in "$from"/*; do
                    test -f "$notice" || continue
                    install -Dm644 -t "$to" "$notice"
                done ;;
        esac
    done < "$owners"
fi
cargo tree --locked --prefix none --edges normal --format '{p} {l}' -p zenith -p zenith-daemon > "$dest/rust-dependencies.txt"
sed -i -E 's/ \(\*\)$//; s@ \(/[^)]*\)@@g; /^$/d' "$dest/rust-dependencies.txt"
LC_ALL=C sort -u -o "$dest/rust-dependencies.txt" "$dest/rust-dependencies.txt"
python3 dist/release/rust-notices.py "$dest"
(cd "$1" && find . -type f | LC_ALL=C sort > notices/files.txt)
for name in LICENSE NOTICES.md OFL-Anton.txt OFL-IBMPlexMono.txt OFL-Inter.txt Forma-MIT.txt Forma-third-party.txt OFL-Outfit.txt OFL-SpaceGrotesk.txt rust-dependencies.txt rust-notices.txt files.txt; do
    test -s "$dest/$name"
done
