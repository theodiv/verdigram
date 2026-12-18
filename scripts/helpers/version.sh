# shellcheck shell=bash disable=SC1091

source "$(dirname "${BASH_SOURCE[0]}")/report.sh"

# Cargo holds the version to SemVer, so a message may name it.
read_version() {
  local version
  version=$(cargo metadata --no-deps --format-version 1 --locked |
    jq -r '.packages[] | select(.name == "verdigram") | .version') || return
  if [[ -z $version ]]; then
    error "No package of the workspace is named verdigram"
    return 1
  fi
  printf '%s\n' "$version"
}
