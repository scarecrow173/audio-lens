#!/usr/bin/env bash
set -u
ev="evidence/al274-mp4-c1-production-connection"
mkdir -p "$ev/regressions"

run_group() {
  local group="$1" logdir="$2" out="$3"
  KANI_JOBS=1 AL_KANI_HARNESS_GROUP="$group" AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR="$logdir" \
    mise run test-formal-kani > "$out" 2>&1
  printf '%s\n' "$?" > "${out%.txt}.exitcode"
}

run_group mp4-c1-caller-adapter "$ev/kani-caller-adapter" "$ev/kani-caller-adapter-post-revert-lane.txt"
sleep 5

for group in \
  mp4-c1-arbitrary-caller \
  mp4-c1-caller-success \
  mp4-c1-caller-loop \
  mp4-c1-size-exhaustion \
  mp4-c1-chunk-loop \
  mp4-c1-production-seam \
  mp4-pcm-connection \
  mp4-table-chunk-map
 do
  out="$ev/regressions/$group-lane.txt"
  logdir="$ev/regressions/$group"
  run_group "$group" "$logdir" "$out"
  verdict="$logdir/verdict.json"
  if [ -f "$verdict" ] && grep -q '"verdict":"not_run"' "$verdict" && ! grep -q '"timedOut":true' "$verdict"; then
    sleep 10
    mv "$logdir" "$logdir.notrun-first" 2>/dev/null || true
    mv "$out" "$out.notrun-first" 2>/dev/null || true
    run_group "$group" "$logdir" "$out"
  fi
  sleep 5
done
