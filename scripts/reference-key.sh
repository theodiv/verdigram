#!/usr/bin/env bash
#
# Writes the cache key of the reference's build to $GITHUB_OUTPUT, or fails
# where a build restored under its exact key compiled again.
#
# shellcheck disable=SC1091
set -euo pipefail

source "$(dirname "$0")/helpers/report.sh"

root=$(dirname "$0")/..

case ${1:-} in
  hash)
    (( $# == 1 )) || usage 'hash | check <mark>'
    platform=$(uname -sm | tr ' ' '-')
    tools=$({ c++ --version && cc --version && ld --version && cmake --version && gperf --version; } | sha256sum | cut -c 1-16)
    inputs=$(cd "$root" && sha256sum src/pins.rs tests/support/pins.rs tests/support/reference.cmake tests/support/reference.rs | sha256sum | cut -c 1-16)
    packages=$(dpkg-query --show --showformat '${binary:Package}=${Version}\n' | sort | sha256sum | cut -c 1-16)
    driver=$(sha256sum < "$root/tests/support/reference.cpp" | cut -c 1-16)
    prefix=reference-$platform-$tools-$inputs-
    printf 'prefix=%s\nkey=%s%s-%s\n' "$prefix" "$prefix" "$packages" "$driver" >> "${GITHUB_OUTPUT:-/dev/stdout}"
    ;;
  check)
    (( $# == 2 )) || usage 'hash | check <mark>'
    [[ -f $2 ]] || fail "The mark of the restore is missing"
    count=$(find "$root/target/tmp/reference" -name '*.o' -newer "$2" | wc -l)
    (( count == 0 )) || fail "The reference build recompiled $count of its objects after an exact cache hit"
    ;;
  *)
    usage 'hash | check <mark>'
    ;;
esac
