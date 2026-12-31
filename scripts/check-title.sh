#!/usr/bin/env bash
#
# Checks a pull request's title against the commit convention.
set -euo pipefail

cd "$(dirname "$0")/.."

if (( $# != 1 && $# != 2 )); then
  printf "Usage: scripts/check-title.sh <title> [<author>]\n" >&2
  exit 2
fi
title=$1
author=${2:-}

types=' feat fix perf refactor docs test ci chore '
scopes=' api cli server markup entities links json text reference pin '
form='^([^ (!:]*)(\(([^ )]*)\))?!?: (.+)$'

problems=()
if [[ $title =~ $form ]]; then
  type=${BASH_REMATCH[1]}
  scoped=${BASH_REMATCH[2]}
  scope=${BASH_REMATCH[3]}
  summary=${BASH_REMATCH[4]}

  if [[ $types != *" $type "* ]]; then
    problems+=("The type is not one of feat, fix, perf, refactor, docs, test, ci, chore")
  fi
  if [[ -n $scoped && $type == ci ]]; then
    problems+=("The ci title has a scope")
  elif [[ -n $scoped && $scopes != *" $scope "* ]]; then
    problems+=("The scope is not one of api, cli, server, markup, entities, links, json, text, reference, pin")
  fi
  if [[ $summary == [[:upper:]]* ]]; then
    problems+=("The summary starts with an uppercase letter")
  fi
else
  problems+=("The title is not <type>(<scope>)[!]: <summary>")
fi

if [[ $title == *[[:cntrl:]]* ]]; then
  problems+=("The title holds a control character")
fi
if [[ $title == *. ]]; then
  problems+=("The title ends with a period")
fi
if [[ $author != "dependabot[bot]" ]] && (( ${#title} > 68 )); then
  problems+=("The title is longer than 68 characters")
fi

if (( ${#problems[@]} > 0 )); then
  printf "Error: %s\n" "${problems[@]}" >&2
  exit 1
fi
