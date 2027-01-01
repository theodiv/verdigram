#!/usr/bin/env bash
#
# Checks the API against the last release's tag, failing a change that breaks it
# in a release whose version allows no break.
set -euo pipefail
cd "$(dirname "$0")/.."

# The suffix sorts a release candidate before its final release.
last=$(git -c versionsort.suffix=- for-each-ref --count=1 \
  --sort=-version:refname --format='%(refname:short)' 'refs/tags/v*')
if [[ -z $last ]]; then
  printf "No release yet, so nothing to compare\n"
  exit 0
fi

metadata=$(cargo metadata --no-deps --format-version 1 --locked)
version=$(jq -r '.packages[] | select(.name == "verdigram") | .version' <<< "$metadata")
if [[ -z $version ]]; then
  printf "Error: The workspace holds no package named verdigram\n" >&2
  exit 1
fi

if [[ v$version == "$last" ]]; then
  printf "Version %s is still the last release, so nothing to compare\n" "$version"
  exit 0
fi

published=$(jq -r '.packages[] | select(.publish != []) | [.name, .manifest_path] | @tsv' <<< "$metadata")
if [[ -z $published ]]; then
  printf "Error: The workspace holds no package that publishes\n" >&2
  exit 1
fi

# Each package that publishes and whose manifest the last release holds, since
# one the last release lacks has no API to compare with.
root=$(jq -r '.workspace_root' <<< "$metadata")

packages=()
while IFS=$'\t' read -r name manifest; do
  if git cat-file -e "$last:${manifest#"$root"/}" 2> /dev/null; then
    packages+=(--package "$name")
  fi
done <<< "$published"

cargo semver-checks --baseline-rev "$last" "${packages[@]}"
