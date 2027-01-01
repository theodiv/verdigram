#!/usr/bin/env bash
#
# Packages each crate, failing a package that publishes without each of the
# root's license texts or with one unlike the root's.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo package --workspace --locked --allow-dirty

metadata=$(cargo metadata --no-deps --format-version 1 --locked)
published=$(jq -r '.packages[] | select(.publish != []) | [.name, .version] | @tsv' <<< "$metadata")
if [[ -z $published ]]; then
  printf "Error: The workspace holds no package that publishes\n" >&2
  exit 1
fi

# Cargo unpacks each package there to build it, so the folder holds the
# package's files.
packages=$(jq -r '.target_directory' <<< "$metadata")/package
licenses=(LICENSE LICENSE-BOOST)

problems=()
while IFS=$'\t' read -r name version; do
  for license in "${licenses[@]}"; do
    if [[ ! -f $packages/$name-$version/$license ]]; then
      problems+=("The package $name lacks $license")
    elif ! cmp -s "$license" "$packages/$name-$version/$license"; then
      problems+=("The package $name differs from the root in $license")
    fi
  done
done <<< "$published"

if (( ${#problems[@]} > 0 )); then
  printf "Error: %s\n" "${problems[@]}" >&2
  exit 1
fi
