#!/bin/sh
# The two build jobs supply digests independently of the draft. A retry
# may still have the generated manifest and signatures from a prior attempt.
set -eu
dir=${1:?draft folder}
version=${TAG#v}
linux="zenith-$version-linux-x86_64.tar.gz"
windows="Zenith-$version-windows-x86_64-setup.exe"
cd "$dir"
for file in * .[!.]* ..?*; do
    if ! test -e "$file" && ! test -L "$file"; then continue; fi
    if test -L "$file" || ! test -f "$file"; then echo "Invalid asset $file" >&2; exit 1; fi
    case "$file" in
        "$linux"|"$windows"|"$linux.minisig"|"$windows.minisig"|latest.json|latest.json.minisig) ;;
        *) echo "Unexpected draft asset $file" >&2; exit 1 ;;
    esac
done
check_artifact() {
    test -s "$1" || { echo "Missing or empty $1" >&2; exit 1; }
    actual=$(sha256sum "$1")
    test "${actual%% *}" = "$2" || { echo "Build digest mismatch for $1" >&2; exit 1; }
}
check_artifact "$linux" "${LINUX_SHA256:?missing Linux digest}"
check_artifact "$windows" "${WINDOWS_SHA256:?missing Windows digest}"
