#!/usr/bin/env bash
#
# Collects the license texts of a binary's archive for a target into the folder
# the arguments name.
set -euo pipefail
cd "$(dirname "$0")/.."

if (( $# != 2 )) || [[ -z $1 || -z $2 || $1 == -* ]]; then
  printf "Usage: scripts/collect-licenses.sh <target> <folder>\n" >&2
  exit 2
fi
target=$1
folder=$2

write_third_party() {
  local target=$1 manifest=$2 file=$3 targets

  targets=$(rustc --print target-list)
  if ! grep -qxF -- "$target" <<< "$targets"; then
    printf "Error: Rust has no target by that name\n" >&2
    exit 1
  fi

  cargo about generate --format json --locked --fail --target "$target" --manifest-path "$manifest" |
    jq -r '.licenses[] | [.used_by[].crate | select(.source != null)
      | "\(.name) \(.version)"] as $crates | select($crates != [])
      | "\(.name), used by \($crates | join(", ")):\n\n\(.text)\n"' \
      > "$scratch/licenses.txt"
  mkdir -p "$(dirname "$file")"
  cp "$scratch/licenses.txt" "$file"
}

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

metadata=$(cargo metadata --no-deps --format-version 1 --locked)
manifest=$(jq -r '.packages[] | select(.name == "verdigram") | .manifest_path' <<< "$metadata")
if [[ -z $manifest ]]; then
  printf "Error: The workspace holds no package named verdigram\n" >&2
  exit 1
fi

write_third_party "$target" "$manifest" "$folder/LICENSE-THIRD-PARTY"

licenses=(LICENSE LICENSE-BOOST)
for license in "${licenses[@]}"; do
  mkdir -p "$(dirname "$folder/$license")"
  cp "$license" "$folder/$license"
done
