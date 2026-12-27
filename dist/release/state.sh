#!/bin/sh
# A failed or truncated query must never be treated as an absent tag.
set -eu
: "${RELEASES:?}"
tag=${1:?}
rows=$(gh api --paginate "repos/$RELEASES/releases?per_page=100" --jq '.[] | [.tag_name,.draft] | @tsv')
state=$(printf '%s\n' "$rows" | awk -F '\t' -v tag="$tag" 'NF && (NF != 2 || $2 !~ /^(true|false)$/) {exit 1} $1==tag {print $2}')
case "$state" in
    true|false) echo "$state" ;;
    "") echo missing ;;
    *) echo "Unexpected release state" >&2; exit 1 ;;
esac
