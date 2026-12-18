#!/usr/bin/env bash
#
# Runs every gate, or the gates its arguments name, past any failure.
#
# shellcheck disable=SC1091
set -euo pipefail

source "$(dirname "$0")/helpers/report.sh"
source "$(dirname "$0")/helpers/lists.sh"

# Ctrl-C ends the run, even where a gate's tool catches it and exits.
trap 'exit 130' INT

cd "$(dirname "$0")/.."

gates=(format lint docs tests coverage differential dependencies workflows scripts msrv package semver)

# Tracing starts inside each arm, so it prints the gate's command alone.
run() {
  case $1 in
    format) set -x && cargo fmt --all --check ;;
    lint) set -x && cargo clippy --workspace --all-targets --all-features --locked -- -D warnings ;;
    docs) set -x && RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps --locked ;;
    tests) set -x && cargo test --workspace --all-features --locked ;;
    coverage) set -x && cargo llvm-cov --workspace --all-features --locked --fail-under-lines 90 ;;
    differential) set -x && cargo test --workspace --all-features --locked --test differential -- --ignored ;;
    dependencies) set -x && cargo deny --workspace --locked check ;;
    workflows) set -x && zizmor --offline .github/ ;;
    scripts) set -x && shellcheck scripts/*.sh scripts/helpers/*.sh ;;
    msrv) set -x && cargo hack check --rust-version --workspace --all-targets --locked ;;
    package) set -x && cargo package --locked --allow-dirty ;;
    semver) set -x && scripts/check-semver.sh ;;
  esac
}

if (( $# == 0 )); then
  set -- "${gates[@]}"
fi
for (( n = 1; n <= $#; n++ )); do
  if ! is_one_of "${!n}" "${gates[@]}"; then
    error "Argument $n names no gate; the gates are $(join_list "${gates[@]}")"
    usage '[<gate>...]'
  fi
done

failed=()
for name in "$@"; do
  printf '\n==> %s\n' "$name"
  # The subshell ends the gate's tracing with the gate.
  (run "$name") || failed+=("$name")
done

if (( ${#failed[@]} > 0 )); then
  printf '\n' >&2
  fail "Failed: $(join_list "${failed[@]}")"
fi
printf '\nPassed: %s\n' "$(join_list "$@")"
