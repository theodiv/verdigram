#!/usr/bin/env bash
#
# Raises an issue once telegram-bot-api's default branch moves past the pins,
# or, off GitHub's runner, reports the move.
set -euo pipefail
cd "$(dirname "$0")/.."

submodule=tests/data/telegram_bot_api
url=$(git config --file .gitmodules "submodule.$submodule.url")
if [[ ! $url =~ ^https://github\.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]]; then
  printf "Error: The URL of telegram-bot-api is not a GitHub repository's\n" >&2
  exit 1
fi

pinned=$(git rev-parse "HEAD:$submodule")
if ! newest=$(git ls-remote "$url" HEAD | cut -f 1); then
  printf "Error: The repository of telegram-bot-api did not respond\n" >&2
  exit 1
fi
if [[ ! $newest =~ ^[0-9a-f]{40}$ ]]; then
  printf "Error: The default branch of telegram-bot-api names no commit\n" >&2
  exit 1
fi

if [[ $newest == "$pinned" ]]; then
  printf "The pins hold the newest commit of telegram-bot-api\n"
  exit 0
fi

newest=${newest:0:12}
compare=${url%.git}/compare/${pinned:0:12}...$newest
if [[ ${GITHUB_ACTIONS:-} != true ]]; then
  printf "%s\n" "$compare"
  printf "Error: The default branch of telegram-bot-api is past the pins\n" >&2
  exit 1
fi

repo=(--repo "$GITHUB_REPOSITORY")
title="feat: move the pins to telegram-bot-api's newest commit"
body="The default branch of telegram-bot-api is past the pins: $compare"
issue=$(gh issue list "${repo[@]}" --app github-actions --label 'scope: pin' --json number --jq '.[0].number // empty')
if [[ ! $issue =~ ^[0-9]*$ ]]; then
  printf "Error: The list of open issues names no issue number\n" >&2
  exit 1
fi
if [[ -z $issue ]]; then
  gh issue create "${repo[@]}" --title "$title" --label feat --label 'scope: pin' --body "$body"
  exit 0
fi

previous=$(gh issue view "$issue" "${repo[@]}" --json body --jq .body)
if [[ $previous == *"$compare"* ]]; then
  printf "The open issue links the pins to the newest commit already\n"
else
  gh issue edit "$issue" "${repo[@]}" --body "$body"
fi
