#!/usr/bin/env bash
#
# Collects the license texts of a binary's archive for a target into the folder
# the arguments name.
#
# shellcheck disable=SC1091
set -euo pipefail

source "$(dirname "$0")/helpers/report.sh"

(( $# == 2 )) || usage '<target> <folder>'
target=$1
folder=$2

mkdir -p "$folder"
cp LICENSE* "$folder/"

# Windows jq ends each line with a carriage return, unless -b is given.
manifest=$(cargo metadata --no-deps --format-version 1 --locked | jq -b -r '.packages[] | select(.name == "verdigram") | .manifest_path')
cargo about generate --format json --locked --fail --target "$target" --manifest-path "$manifest" |
  jq -b -r '.licenses[] | .used_by |= map(select(.crate.source != null)) | select(.used_by != []) | "\(.name), used by \([.used_by[].crate | "\(.name) \(.version)"] | join(", ")):\n\n\(.text)\n"' \
  > "$folder/THIRD-PARTY-LICENSES.txt"
