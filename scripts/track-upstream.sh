#!/usr/bin/env bash
#
# Raises an issue once telegram-bot-api's default branch moves past the pins,
# or, off GitHub's runner, reports the move.
#
# shellcheck disable=SC1091
set -euo pipefail

source "$(dirname "$0")/helpers/report.sh"

cd "$(dirname "$0")/.."

submodule=tests/data/telegram_bot_api
url=$(git config --file .gitmodules "submodule.$submodule.url")
pinned=$(git rev-parse "HEAD:$submodule")
newest=$(git ls-remote "$url" HEAD | cut -f 1) || fail "The repository of telegram-bot-api did not respond"
[[ $newest =~ ^[0-9a-f]{40}$ ]] || fail "The default branch of telegram-bot-api names no commit"

if [[ $newest == "$pinned" ]]; then
  printf 'The pins hold the newest commit of telegram-bot-api\n'
  exit 0
fi

newest=${newest:0:12}
compare=${url%.git}/compare/${pinned:0:12}...$newest
if [[ ${GITHUB_ACTIONS:-} != true ]]; then
  printf '%s\n' "$compare"
  fail "The default branch of telegram-bot-api is past the pins"
fi

repo=(--repo "$GITHUB_REPOSITORY")
moved="The default branch of telegram-bot-api is past the pins: $compare"
issue=$(gh issue list "${repo[@]}" --app github-actions --label 'scope: pin' --json number --jq '.[0].number // empty')
[[ $issue =~ ^[0-9]*$ ]] || fail "The list of open issues named no issue number"
if [[ -z $issue ]]; then
  gh issue create "${repo[@]}" --title "feat: move the pins to telegram-bot-api's newest commit" \
    --label feat --label 'scope: pin' --body "$moved"
  exit 0
fi
body=$(gh issue view "$issue" "${repo[@]}" --json body --jq .body)
if [[ $body == *"$compare"* ]]; then
  printf 'The open issue links the pins to the newest commit already\n'
else
  gh issue edit "$issue" "${repo[@]}" --body "$moved"
fi
