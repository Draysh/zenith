#!/bin/sh
set -eu
export RELEASES=test/example
stub=$(mktemp -d)
trap 'rm -rf "$stub"' EXIT
cat > "$stub/gh" <<'STUB'
#!/bin/sh
if [ "$1" = release ]; then
    test "$*" = "release edit v0 --repo test/example --notes-file notes.md --draft=false --latest" || exit 98
    cp "$7" draft-body
    exit $?
fi
test "$1" = api || exit 99
printf 'v1\tfalse\n'
if [ -n "$ANSWER" ]; then printf 'v0\t%s\n' "$ANSWER"; fi
exit "$CODE"
STUB
chmod +x "$stub/gh"
export PATH="$stub:$PATH" CODE=0
for result in true false ""; do
    test "$(ANSWER="$result" dist/release/state.sh v0)" = "${result:-missing}"
done
if CODE=1 ANSWER=true dist/release/state.sh v0; then exit 1; fi
if ANSWER=unknown dist/release/state.sh v0 2>/dev/null; then exit 1; fi
# Refuse ambiguous tags and malformed or partial results.
if ANSWER="$(printf 'true\nv0\tfalse')" dist/release/state.sh v0 2>/dev/null; then exit 1; fi
if CODE=4 ANSWER=false dist/release/state.sh v0; then exit 1; fi
grep -q 'group: zenith-release' .github/workflows/release.yml
reject_deletion() {
    if grep -Fq 'gh release delete' "$1"; then return 1; else test "$?" -eq 1; fi
}
printf '%s\n' 'gh release delete fixture' > "$stub/unsafe.yml"
if reject_deletion "$stub/unsafe.yml"; then echo "Deletion guard failed" >&2; exit 1; fi
reject_deletion .github/workflows/release.yml
# A draft may have been created with earlier notes. Publication must
# refresh the body from the same file the release manifest used.
grep -Fq 'zenith-sign manifest "${TAG#v}" notes.md out' .github/workflows/release.yml
grep -Fq 'sh dist/release/publish.sh' .github/workflows/release.yml
publish=$PWD/dist/release/publish.sh
(
    cd "$stub"
    export TAG=v0
    printf "Original notes\n" > draft-body
    printf "Edited notes\nSecond line\n" > notes.md
    if ANSWER=false sh "$publish"; then exit 1; fi
    if ANSWER="" sh "$publish"; then exit 1; fi
    test "$(cat draft-body)" = "Original notes"
    ANSWER=true sh "$publish"
    cmp notes.md draft-body
)
