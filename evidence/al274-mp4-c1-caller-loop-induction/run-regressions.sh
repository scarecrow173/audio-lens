#!/bin/sh
set -u
for group in mp4-c1-arbitrary-caller mp4-c1-caller-success mp4-c1-caller-loop mp4-c1-size-exhaustion mp4-c1-chunk-loop mp4-c1-production-seam mp4-pcm-connection mp4-table-chunk-map; do
  out="evidence/al274-mp4-c1-caller-loop-induction/regressions/$group"
  mkdir -p "$out/kani"
  AL_KANI_HARNESS_GROUP="$group" AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR="$out/kani" mise run test-formal-kani > "$out/lane.txt" 2>&1
  code=$?
  printf '%s
' "$code" > "$out/lane.exitcode"
  printf '%s %s
' "$group" "$code"
done
