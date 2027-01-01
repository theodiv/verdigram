#!/usr/bin/env bash
#
# Writes the cache key of the reference's build to $GITHUB_OUTPUT, or fails
# where a build restored under its exact key compiled again.
set -euo pipefail
cd "$(dirname "$0")/.."

hash_tools=(c++ cc ld cmake gperf)
hash_inputs=(src/pins.rs tests/support/pins.rs tests/support/reference.cmake tests/support/reference.rs)
hash_driver=tests/support/reference.cpp

# Prints the first 16 digits of the hash of standard input.
digest() {
  sha256sum | cut -c 1-16
}

case ${1:-}:$# in
  hash:1)
    platform=$(uname -sm | tr ' ' '-')
    tools=$(for tool in "${hash_tools[@]}"; do "$tool" --version || exit; done | digest)
    inputs=$(sha256sum "${hash_inputs[@]}" | digest)
    packages=$(dpkg-query --show --showformat '${binary:Package}=${Version}\n' | sort | digest)
    driver=$(digest < "$hash_driver")

    prefix=reference-$platform-$tools-$inputs
    {
      printf "prefix=%s\n" "$prefix"
      printf "key=%s\n" "$prefix-$packages-$driver"
    } >> "${GITHUB_OUTPUT:-/dev/stdout}"
    ;;
  check:2)
    mark=$2
    if [[ $mark == *[![:print:]]* ]]; then
      printf "Error: The mark's path holds a character that is not printable\n" >&2
      exit 1
    fi
    if [[ ! -f $mark ]]; then
      printf "Error: The mark %s is missing\n" "$mark" >&2
      exit 1
    fi

    count=$(find target/tmp/reference -name '*.o' -newer "$mark" | wc -l)
    if (( count > 0 )); then
      printf "Error: The build recompiled %s objects on an exact cache hit\n" "$count" >&2
      exit 1
    fi
    ;;
  *)
    printf "Usage: scripts/reference-key.sh hash | check <mark>\n" >&2
    exit 2
    ;;
esac
