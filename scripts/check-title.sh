#!/usr/bin/env bash
#
# Checks a pull request's title against the commit convention.
#
# shellcheck disable=SC1091
set -euo pipefail

source "$(dirname "$0")/helpers/report.sh"
source "$(dirname "$0")/helpers/lists.sh"

(( $# == 1 || $# == 2 )) || usage '<title> [<author>]'
title=$1
author=${2:-}

types=(feat fix perf refactor docs test ci chore)
scopes=(api cli python server markup entities links json text reference pin)
limit=68
form='^([^(!:]*)(\(([^)]*)\))?!?: (.+)$'

problems=()
if [[ $title == *[[:cntrl:]]* ]]; then
  problems+=("The title holds a control character")
fi
if [[ $title =~ $form ]]; then
  type=${BASH_REMATCH[1]}
  scoped=${BASH_REMATCH[2]}
  scope=${BASH_REMATCH[3]}
  summary=${BASH_REMATCH[4]}
  if ! is_one_of "$type" "${types[@]}"; then
    problems+=("The type is not one of $(join_list "${types[@]}")")
  fi
  if [[ -n $scoped && $type == ci ]]; then
    problems+=("A ci title takes no scope")
  elif [[ -n $scoped ]] && ! is_one_of "$scope" "${scopes[@]}"; then
    problems+=("The scope is not one of $(join_list "${scopes[@]}")")
  fi
  if [[ $summary == [[:upper:]]* ]]; then
    problems+=("The summary starts with an uppercase letter")
  fi
else
  problems+=("The title is not <type>(<scope>)[!]: <summary>")
fi
if [[ $title == *. ]]; then
  problems+=("The title ends with a period")
fi
if [[ $author != "dependabot[bot]" ]] && (( ${#title} > limit )); then
  problems+=("The title holds ${#title} characters, over the limit of $limit")
fi

(( ${#problems[@]} == 0 )) || fail "${problems[@]}"
