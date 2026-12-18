#!/usr/bin/env bash
#
# Prints a release's notes from CHANGELOG.md.
#
# shellcheck disable=SC1091
set -euo pipefail

source "$(dirname "$0")/helpers/report.sh"

(( $# == 1 )) || usage '<version>'
version=$1

# A release candidate's entries stay under [Unreleased] until the final release.
[[ $version == *-rc.* ]] && section=Unreleased || section=$version

# A section runs to the next release heading, or to the link definitions after
# the last one. GitHub renders each newline of release notes as a line break, so
# an entry's wrapped lines are joined back into one.
notes=$(awk -v heading="## [$section]" '
  found && (/^## / || /^\[[^]]*\]: /) { exit }
  found && !started && !NF { next }
  found && NF && pending ~ /^[^#]/ && /^[ \t]/ &&
    !/^[ \t]*([-*+]|[0-9]+[.)])[ \t]/ {
    sub(/^[ \t]+/, "")
    pending = pending " " $0
    next
  }
  found { if (started) print pending; started = 1; pending = NF ? $0 : "" }
  $0 == heading || index($0, heading " ") == 1 { found = 1 }
  END { if (started) print pending }
' CHANGELOG.md)

[[ $section == Unreleased ]] && place='[Unreleased]' || place="the version's heading"
[[ -n $notes ]] || fail "CHANGELOG.md holds no entries under $place"
printf '%s\n' "$notes"
