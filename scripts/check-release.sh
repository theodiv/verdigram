#!/usr/bin/env bash
#
# Checks a release before its build, writing the version, and whether it is a
# release candidate, to $GITHUB_OUTPUT.
#
# shellcheck disable=SC1091
set -euo pipefail

source "$(dirname "$0")/helpers/report.sh"
source "$(dirname "$0")/helpers/version.sh"

version=$(read_version)

# On the runner, the event and its ref say what the run is; anywhere else, the
# script checks the commit as the tag push of its version would.
if [[ ${GITHUB_ACTIONS:-} == true ]]; then
  event=${GITHUB_EVENT_NAME:-}
  ref=${GITHUB_REF:-}
else
  event=push
  ref=refs/tags/v$version
fi

problems=()
case $event in
  push)
    if [[ $ref != "refs/tags/v$version" ]]; then
      problems+=("The tag does not match the version; the tag must be v$version")
    fi
    # A release candidate's entries stay under [Unreleased] until the
    # final release.
    if [[ $version != *-rc.* ]] && ! grep -qF "## [$version] - " CHANGELOG.md; then
      problems+=("CHANGELOG.md holds no section for $version")
    fi
    ;;
  workflow_dispatch)
    if [[ $ref != refs/heads/main ]]; then
      problems+=("A manual run starts from main")
    fi
    ;;
  *)
    problems+=("The run is neither a tag push nor a manual run")
    ;;
esac

if ! git merge-base --is-ancestor HEAD origin/main; then
  problems+=("Commit $(git rev-parse --short HEAD) is not on main")
fi

(( ${#problems[@]} == 0 )) || fail "${problems[@]}"

[[ $version == *-rc.* ]] && prerelease=true || prerelease=false
{
  printf 'version=%s\n' "$version"
  printf 'prerelease=%s\n' "$prerelease"
} >> "${GITHUB_OUTPUT:-/dev/stdout}"
