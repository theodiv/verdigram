# shellcheck shell=bash

# GitHub decodes the escapes, so a message shows whole and starts no command.
error() {
  if [[ ${GITHUB_ACTIONS:-} == true ]]; then
    local messages=("${@//'%'/%25}")
    messages=("${messages[@]//$'\r'/%0D}")
    messages=("${messages[@]//$'\n'/%0A}")
    printf '::error::%s\n' "${messages[@]}" >&2
  else
    printf 'Error: %s\n' "$@" >&2
  fi
}

# For a problem that ends the script, where error alone lets it continue.
fail() {
  error "$@"
  exit 1
}

# Takes the synopsis of the script's arguments, as "<title> [<author>]".
usage() {
  printf 'Usage: scripts/%s %s\n' "${0##*/}" "$1" >&2
  exit 2
}
