#!/bin/sh
# A retried draft still contains the original body. Publish the exact
# notes used to produce this build's manifest in the same edit.
set -eu
: "${TAG:?}" "${RELEASES:?}"
test -s notes.md
test "$(sh "$(dirname "$0")/state.sh" "$TAG")" = true
gh release edit "$TAG" --repo "$RELEASES" --notes-file notes.md --draft=false --latest
