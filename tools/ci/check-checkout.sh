#!/usr/bin/env bash
set -euo pipefail
actual=$(git rev-parse --verify HEAD)
for expected in "${CI_EVENT_SHA:-}" "${CI_EXPECTED_SHA:-}"; do
  if [[ ! $expected =~ ^[0-9a-f]{40}$ || $actual != "$expected" ]]; then
    printf 'Invalid or mismatched checkout SHA (actual: %s)\n' "$actual" >&2
    exit 1
  fi
done
printf 'Actual checkout verified: %s\n' "$actual"
