# shellcheck shell=bash

# Succeeds when the first argument equals one of the others.
is_one_of() {
  local item=$1 candidate
  shift
  for candidate in "$@"; do
    if [[ $item == "$candidate" ]]; then
      return 0
    fi
  done
  return 1
}

# Prints the arguments joined by commas.
join_list() {
  local joined
  printf -v joined '%s, ' "$@"
  printf '%s\n' "${joined%, }"
}
