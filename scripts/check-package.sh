#!/usr/bin/env bash
#
# Packages each crate, failing a package that publishes without each of the
# root's license texts or with one unlike the root's.
set -euo pipefail

cd "$(dirname "$0")/.."

cargo package --workspace --locked --allow-dirty

texts=(LICENSE LICENSE-BOOST)

# Cargo unpacks each package there to build it, so the folder holds the
# package's files.
metadata=$(cargo metadata --no-deps --format-version 1 --locked)
packages=$(jq -r '.target_directory' <<< "$metadata")/package

problems=()
while IFS=$'\t' read -r name version; do
  for text in "${texts[@]}"; do
    if [[ ! -f $packages/$name-$version/$text ]]; then
      problems+=("The package $name lacks $text")
    elif ! cmp -s "$text" "$packages/$name-$version/$text"; then
      problems+=("The package $name differs from the root in $text")
    fi
  done
done < <(jq -r '.packages[] | select(.publish != []) | [.name, .version] | @tsv' <<< "$metadata")

if (( ${#problems[@]} > 0 )); then
  printf "Error: %s\n" "${problems[@]}" >&2
  exit 1
fi
