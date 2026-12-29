#!/usr/bin/env bash
# Run on the same Arch builder as the binary package, before signing.
# Never execute downloaded packaging scripts or unpack them on the runner.
set -euo pipefail
binary=${1:?supply the Linux tarball}
output=${2:?supply the runtime source tarball path}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
root="$tmp/runtime-sources"
mkdir -p "$root/arch" "$root/upstream"
db=$(pacman-conf DBPath)
bsdtar -xOf "$binary" '*/notices/runtime-packages.txt' > "$root/packages.txt"
test -s "$root/packages.txt"
sha256sum "$binary" | awk '{ print $1 }' > "$root/linux-package.sha256"
printf 'Package\tVersion\tSource package\tArch recipe archive\n' > "$root/recipes.tsv"
printf 'Source package\tSource reference\n' > "$root/sources.tsv"

download() {
    curl --proto '=https' --proto-redir '=https' --fail --silent --show-error \
        --location --retry 3 --connect-timeout 15 --max-time 180 "$@"
}
# The upstream mirror snapshots are for source access. makepkg uses the
# original Git references and source checksums in the included recipes.
snapshot() {
    local project=$1 ref=$2 expected=$3 url dest
    url="https://codeload.github.com/$project/tar.gz/$ref"
    dest="$root/upstream/$base-$version.tar.gz"
    download "$url" -o "$dest"
    bsdtar -tf "$dest" "*/$expected" > /dev/null
    printf '%s\t%s\n' "$base" "$url" >> "$root/sources.tsv"
}

while read -r name version extra; do
    [[ $name =~ ^[a-zA-Z0-9_+.-]+$ && $version =~ ^[a-zA-Z0-9_+.:-]+$ && -z $extra ]]
    desc="$db/local/$name-$version/desc"
    base=$(awk '/^%BASE%$/ {getline; print; exit}' "$desc")
    arch=$(awk '/^%ARCH%$/ {getline; print; exit}' "$desc")
    [[ $base =~ ^[a-zA-Z0-9_+.-]+$ && $arch == x86_64 ]] || {
        echo "Expected an official Arch x86_64 build for $name $version" >&2
        exit 1
    }
    tag=${version/:/-}
    key="$base-$tag"
    url="https://gitlab.archlinux.org/archlinux/packaging/packages/$base/-/archive/$tag/$key.tar.gz"
    recipe="$root/arch/$key.tar.gz"
    meta="$root/arch/$key.SRCINFO"
    echo "Checking $name $version against $url"
    printf '%s\t%s\t%s\t%s\n' "$name" "$version" "$base" "$url" >> "$root/recipes.tsv"
    if [[ ! -f $recipe ]]; then
        download "$url" -o "$recipe"
        bsdtar -tf "$recipe" "$key/PKGBUILD" > /dev/null
        bsdtar -xOf "$recipe" "$key/.SRCINFO" > "$meta"
        grep -Fxq "pkgbase = $base" "$meta"
        actual=$(awk '$1=="epoch" {e=$3 ":"} $1=="pkgver" {v=$3} $1=="pkgrel" {r=$3}
                      END {print e v "-" r}' "$meta")
        [[ $actual == "$version" ]] || { echo "Wrong recipe version $actual for $name" >&2; exit 1; }
        awk -v b="$base" '$1 ~ /^source(_x86_64)?$/ {print b "\t" $3}' "$meta" >> "$root/sources.tsv"
        case "$base" in
            qt6-base|qt6-declarative)
                module=${base/qt6-/qt}
                ref=v${version%-*}
                grep -Fq "git+https://code.qt.io/qt/$module#tag=$ref" "$meta"
                snapshot "qt/$module" "refs/tags/$ref" CMakeLists.txt ;;
            liburing)
                ref=liburing-${version%-*}
                grep -Fq "#tag=$ref" "$meta"
                snapshot axboe/liburing "refs/tags/$ref" src/queue.c ;;
            gcc)
                commit=$(sed -nE 's#.*gcc[.]?[^ ]*\x23commit=([0-9a-f]{40})$#\1#p' "$meta")
                [[ $commit =~ ^[0-9a-f]{40}$ ]]
                url="https://codeload.github.com/gcc-mirror/gcc/tar.gz/$commit"
                download --head "$url" -o /dev/null
                printf '%s\t%s\n' "$base" "$url" >> "$root/sources.tsv" ;;
        esac
    fi
    grep -Fxq "pkgname = $name" "$meta"
done < "$root/packages.txt"

cat > "$root/README.txt" <<'README'
Linux runtime sources for Zenith

packages.txt lists the bundled shared library packages from the build host.
linux-package.sha256 identifies the associated Zenith binary archive.
recipes.tsv maps package names and exact versions to the source packages.
Each arch/ archive contains Arch's build recipe and its local files, including
patches. The adjacent .SRCINFO records upstream revisions and input checksums.

sources.tsv lists the upstream references from these recipes. The upstream/
folder contains additional source snapshots of the Qt modules and liburing.
For libgomp, use the GCC archive linked in the gcc row or check out the
indicated GCC commit, which includes the libgomp directory. Git snapshots
and release tarballs use different archive formats and hashes.

To retrieve the original build inputs, extract the desired arch/ archive,
inspect the PKGBUILD and run makepkg --verifysource as an ordinary user in
the extracted directory on Arch Linux. Import applicable upstream signing
keys first. Use makepkg --nobuild to extract and prepare the sources.
See https://man.archlinux.org/man/makepkg.8 for full build instructions.
README
(cd "$root" && sha256sum *.tsv *.txt arch/* upstream/*.tar.gz linux-package.sha256 > SHA256SUMS)
tar -C "$tmp" -czf "$output" runtime-sources
