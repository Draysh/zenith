#!/bin/sh
# Assemble from the tracked release tree only. Never copy a checkout's
# credentials, local profiles, ignored files or build caches.
set -eu
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
test "${TAG:?}" = "v$version"
out=${1:?output directory}
runtime=${2:?Linux runtime source archive}
test -s "$runtime"
name="zenith-$version-source"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
repo() { git -c safe.directory="$PWD" "$@"; }
test "$(repo rev-parse HEAD)" = "${GITHUB_SHA:?}"
repo archive --format=tar HEAD > "$scratch/checkout.tar"
tree="$scratch/$name"
mkdir -p "$tree" "$out"
tar -xf "$scratch/checkout.tar" -C "$tree"
cp "$runtime" "$tree/linux-runtime-sources.tar.gz"
# Also include Windows media sources and the recipes used to build
# their dependencies. Do not execute code from the downloaded archives.
mkdir "$tree/windows-sources"
while read -r hash url; do
    project=$(printf '%s' "$url" | cut -d/ -f5)
    revision=${url##*/}
    case "$project$revision" in ''|*[!A-Za-z0-9._-]*) exit 1 ;; esac
    archive="$tree/windows-sources/$project-$revision.tar.gz"
    curl -fsSL --proto '=https' --proto-redir '=https' --retry 3 --max-time 180 "$url" -o "$archive"
    printf '%s  %s\n' "$hash" "$archive" | sha256sum -c -
done < "$tree/dist/windows/runtime-sources.sha256"
printf '%s\n' "$GITHUB_SHA" > "$tree/REVISION"
(
    cd "$tree"
    mkdir .cargo
    cargo vendor --locked --versioned-dirs rust-dependencies > .cargo/config.toml
    # Require the release tree to resolve on its own for both platforms.
    for platform in x86_64-unknown-linux-gnu x86_64-pc-windows-msvc; do
        CARGO_HOME="$scratch/empty" cargo metadata --format-version 1 --frozen --filter-platform "$platform" >/dev/null
    done
)
tar --owner=0 --group=0 -cf - -C "$scratch" "$name" > "$scratch/tree.tar"
gzip -1c "$scratch/tree.tar" > "$out/$name.tar.gz"
