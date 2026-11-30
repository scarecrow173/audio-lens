#!/usr/bin/env bash
set -uo pipefail

OUT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/lane-output"
mkdir -p "$OUT_DIR"

run_lane() {
  local name="$1"
  shift
  local log="$OUT_DIR/$name.log.txt"
  local meta="$OUT_DIR/$name.meta"
  local start end wall rc
  start=$(date +%s%3N)
  "$@" >"$log" 2>&1
  rc=$?
  end=$(date +%s%3N)
  wall=$((end - start))
  {
    printf 'name=%s\n' "$name"
    printf 'command='
    printf '%q ' "$@"
    printf '\n'
    printf 'exit_code=%s\n' "$rc"
    printf 'wall_ms=%s\n' "$wall"
    printf 'captured_at_utc=%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    printf 'head=%s\n' "$(git rev-parse HEAD 2>/dev/null || echo unknown)"
    printf 'branch=%s\n' "$(git branch --show-current 2>/dev/null || echo unknown)"
  } >"$meta"
  printf '%s exit=%s wall_ms=%s\n' "$name" "$rc" "$wall"
  return "$rc"
}

overall=0
run_lane check-ruviform-lock mise run check-ruviform-lock || overall=1
run_lane check-ruviform-rev mise run check-ruviform-rev || overall=1
run_lane test-al-cli-observability mise run test al-cli --test observability || overall=1
run_lane test-al-cli-obs-noninterference mise run test al-cli --test obs_noninterference || overall=1
run_lane prek-run-all-files mise exec -- prek run --all-files || overall=1
exit "$overall"
