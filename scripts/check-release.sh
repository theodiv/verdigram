#!/usr/bin/env bash
#
# Checks a release before its build, writing the version, and whether it is a
# release candidate, to $GITHUB_OUTPUT.
set -euo pipefail
cd "$(dirname "$0")/.."

metadata=$(cargo metadata --no-deps --format-version 1 --locked)
version=$(jq -r '.packages[] | select(.name == "verdigram") | .version' <<< "$metadata")
if [[ -z $version ]]; then
  printf "Error: The workspace holds no package named verdigram\n" >&2
  exit 1
fi

prerelease=false
if [[ $version == *-rc.* ]]; then
  prerelease=true
fi

# On the runner, the event and its ref say what the run is; anywhere else, the
# script checks the commit as the tag push of its version would.
if [[ ${GITHUB_ACTIONS:-} == true ]]; then
  event=${GITHUB_EVENT_NAME:-}
  ref=${GITHUB_REF:-}
else
  event=push
  ref=refs/tags/v$version
fi

case $event in
  push)
    if [[ $ref != "refs/tags/v$version" ]]; then
      printf "Error: The tag is not v%s\n" "$version" >&2
      exit 1
    fi
    # A release candidate's entries stay under [Unreleased] until the
    # final release.
    if [[ $prerelease == false ]] && ! grep -qF "## [$version] - " CHANGELOG.md; then
      printf "Error: CHANGELOG.md holds no section for %s\n" "$version" >&2
      exit 1
    fi
    ;;
  workflow_dispatch)
    if [[ $ref != refs/heads/main ]]; then
      printf "Error: The branch is not main\n" >&2
      exit 1
    fi
    ;;
  *)
    printf "Error: The run is neither a tag push nor a manual run\n" >&2
    exit 1
    ;;
esac

if ! git merge-base --is-ancestor HEAD origin/main; then
  printf "Error: Commit %s is not on main\n" "$(git rev-parse --short HEAD)" >&2
  exit 1
fi

{
  printf "version=%s\n" "$version"
  printf "prerelease=%s\n" "$prerelease"
} >> "${GITHUB_OUTPUT:-/dev/stdout}"
