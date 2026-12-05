#!/usr/bin/env bash
set +e
cd "$(git rev-parse --show-toplevel)" || exit 97
root="evidence/al274-mp4-c1-symbolic-index/regressions"
mkdir -p "$root"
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
  mkdir -p "$root/$group"
  echo "[$(date -Is)] start $group"
  KANI_JOBS=1 \
  AL_KANI_HARNESS_GROUP="$group" \
  AL_KANI_TIMEOUT_MS=600000 \
  AL_KANI_LOG_DIR="$root/$group" \
  mise run test-formal-kani > "$root/$group.runner.log" 2>&1
  rc=$?
  printf '%s\n' "$rc" > "$root/$group.exitcode"
  echo "[$(date -Is)] end $group exit=$rc"
done
