#!/bin/sh
set -eu
dest="${1:?supply the staged version directory}/notices"
mkdir -p "$dest"
install -m644 LICENSE dist/NOTICES.md app/fonts/OFL-*.txt "$dest/"
cargo tree --locked --prefix none --edges normal --format '{p} {l}' -p zenith -p zenith-daemon > "$dest/rust-dependencies.txt"
sed -i -E 's/ \(\*\)$//; s@ \(/[^)]*\)@@g; /^$/d' "$dest/rust-dependencies.txt"
LC_ALL=C sort -u -o "$dest/rust-dependencies.txt" "$dest/rust-dependencies.txt"
(cd "$1" && find . -type f | LC_ALL=C sort > notices/files.txt)
for name in LICENSE NOTICES.md OFL-Anton.txt OFL-IBMPlexMono.txt OFL-Inter.txt rust-dependencies.txt files.txt; do
    test -s "$dest/$name"
done
