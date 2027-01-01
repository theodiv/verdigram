#!/usr/bin/env bash
#
# Prints a release's notes from CHANGELOG.md.
set -euo pipefail
cd "$(dirname "$0")/.."

if (( $# != 1 )); then
  printf "Usage: scripts/release-notes.sh <version>\n" >&2
  exit 2
fi
version=$1
if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+("-rc."[0-9]+)?$ ]]; then
  printf "Error: The version is not X.Y.Z or X.Y.Z-rc.N\n" >&2
  exit 1
fi

# A release candidate's entries stay under [Unreleased] until the final release.
section=$version
if [[ $version == *-rc.* ]]; then
  section=Unreleased
fi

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

if [[ -z $notes ]]; then
  printf "Error: CHANGELOG.md holds no entries under [%s]\n" "$section" >&2
  exit 1
fi
printf "%s\n" "$notes"
