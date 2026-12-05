#!/usr/bin/env bash
set +e

out_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
log_dir="$out_dir/logs"
mkdir -p "$log_dir"
summary="$out_dir/summary.tsv"
failures=0

printf 'ordinal\tname\texit\tseconds\tlog\n' > "$summary"

run_one() {
  local ordinal="$1"
  local name="$2"
  shift 2
  local safe_name
  safe_name="$(printf '%s' "$name" | tr ' /:' '___' | tr -cd 'A-Za-z0-9_.-')"
  local log="$log_dir/$(printf '%02d' "$ordinal")-$safe_name.log"
  local started ended elapsed rc
  started=$(date +%s)
  {
    printf '$'
    printf ' %q' "$@"
    printf '\n\n'
  } > "$log"
  "$@" >> "$log" 2>&1
  rc=$?
  ended=$(date +%s)
  elapsed=$((ended-started))
  printf '%s\t%s\t%s\t%s\t%s\n' "$ordinal" "$name" "$rc" "$elapsed" "$(basename "$log")" >> "$summary"
  printf '[%02d/29] %s exit=%s seconds=%s\n' "$ordinal" "$name" "$rc" "$elapsed"
  if [ "$rc" -ne 0 ]; then
    failures=$((failures+1))
  fi
}

{
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "pwd=$(pwd)"
  echo "uname=$(uname -a)"
  echo "git_head=$(git rev-parse HEAD)"
  echo "git_branch=$(git branch --show-current)"
  echo "rustc=$(rustc --version 2>&1)"
  echo "cargo=$(cargo --version 2>&1)"
  echo "mise=$(mise --version 2>&1)"
  echo "node=$(node --version 2>&1)"
  echo "npm=$(npm --version 2>&1)"
  echo "prek=$(prek --version 2>&1)"
} > "$out_dir/environment.txt"

run_one 1 'verify-toolchain' mise run verify-toolchain
run_one 2 'sync-ui-deps' mise run sync-ui-deps
run_one 3 'cargo-fetch-locked' mise exec -- cargo fetch --locked
run_one 4 'check-ruviform-lock' mise run check-ruviform-lock
run_one 5 'check-ruviform-rev' mise run check-ruviform-rev
run_one 6 'check-ruviform-rev-require-vendor' mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
run_one 7 'fmt' mise run fmt
run_one 8 'check-al-media' mise run check al-media
run_one 9 'test-al-media' mise run test al-media
run_one 10 'check-al-analysis' mise run check al-analysis
run_one 11 'test-al-analysis' mise run test al-analysis
run_one 12 'check-al-service' mise run check al-service
run_one 13 'test-al-service' mise run test al-service
run_one 14 'check-al-cli' mise run check al-cli
run_one 15 'test-al-cli' mise run test al-cli
run_one 16 'test-al-cli-obs-noninterference' mise run test al-cli --test obs_noninterference
run_one 17 'check-cli-headless' mise run check-cli-headless
run_one 18 'check-al-gui' mise run check al-gui
run_one 19 'lint-al-gui' mise run lint al-gui
run_one 20 'test-al-gui' mise run test al-gui
run_one 21 'check-ui' mise run check-ui
run_one 22 'test-ui' mise run test-ui
run_one 23 'check-ui-gpui' mise run check-ui-gpui
run_one 24 'lint-ui-gpui' mise run lint-ui-gpui
run_one 25 'test-ui-gpui' mise run test-ui-gpui
run_one 26 'build-ui-gpui' mise run build-ui-gpui
run_one 27 'test-ui-gpui-real-headless' mise run test-ui-gpui-real-headless
run_one 28 'test-formal' mise run test-formal
run_one 29 'prek-run-all-files' mise exec -- prek run --all-files

if [ "$failures" -eq 0 ]; then
  echo 'canonical_lane_result=all-exit-0' >> "$summary"
  exit 0
fi

echo "canonical_lane_result=failures-$failures" >> "$summary"
exit 1
