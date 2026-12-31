#!/usr/bin/env bash
#
# Writes the cache key of the reference's build to $GITHUB_OUTPUT, or fails
# where a build restored under its exact key compiled again.
set -euo pipefail

cd "$(dirname "$0")/.."

case ${1:-}:$# in
  hash:1)
    platform=$(uname -sm | tr ' ' '-')
    tools=$({ c++ --version && cc --version && ld --version && cmake --version && gperf --version; } | sha256sum | cut -c 1-16)
    inputs=$(sha256sum src/pins.rs tests/support/pins.rs tests/support/reference.cmake tests/support/reference.rs | sha256sum | cut -c 1-16)
    packages=$(dpkg-query --show --showformat '${binary:Package}=${Version}\n' | sort | sha256sum | cut -c 1-16)
    driver=$(sha256sum < tests/support/reference.cpp | cut -c 1-16)
    prefix=reference-$platform-$tools-$inputs-
    printf "prefix=%s\nkey=%s%s-%s\n" "$prefix" "$prefix" "$packages" "$driver" >> "${GITHUB_OUTPUT:-/dev/stdout}"
    ;;
  check:2)
    if [[ ! -f $2 ]]; then
      printf "Error: The mark of the restore is missing\n" >&2
      exit 1
    fi

    count=$(find target/tmp/reference -name '*.o' -newer "$2" | wc -l)
    if (( count > 0 )); then
      printf "Error: The reference build recompiled %s of its objects after an exact cache hit\n" "$count" >&2
      exit 1
    fi
    ;;
  *)
    printf "Usage: scripts/reference-key.sh hash | check <mark>\n" >&2
    exit 2
    ;;
esac
