#!/usr/bin/env bash
#
# Collects the license texts of a binary's archive for a target into the folder
# the arguments name.
set -euo pipefail

cd "$(dirname "$0")/.."

if (( $# != 2 )); then
  printf "Usage: scripts/collect-licenses.sh <target> <folder>\n" >&2
  exit 2
fi
target=$1
folder=$2

mkdir -p "$folder"
cp LICENSE* "$folder/"

manifest=$(cargo metadata --no-deps --format-version 1 --locked | jq -r '.packages[] | select(.name == "verdigram") | .manifest_path')
cargo about generate --format json --locked --fail --target "$target" --manifest-path "$manifest" |
  jq -r '.licenses[] | .used_by |= map(select(.crate.source != null)) | select(.used_by != []) | "\(.name), used by \([.used_by[].crate | "\(.name) \(.version)"] | join(", ")):\n\n\(.text)\n"' \
  > "$folder/THIRD-PARTY-LICENSES.txt"
