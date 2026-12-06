#!/usr/bin/env bash
set +e
groups=(
  mp4-table-finite-shape
  mp4-table-chunk-map
  mp4-table-time
  mp4-pcm-connection
  mp4-c1-production-seam
  mp4-c1-chunk-loop
  mp4-c1-size-exhaustion
  mp4-c1-caller-loop
  mp4-c1-caller-success
  mp4-c1-arbitrary-caller
  mp4-c1-caller-adapter
  mp4-c1-spc2-outer-seam
)
: > evidence/al274-mp4-finite-shape-cost/regressions/summary.tsv
for group in "${groups[@]}"; do
  dir="evidence/al274-mp4-finite-shape-cost/regressions/$group"
  mkdir -p "$dir"
  KANI_JOBS=1 AL_KANI_HARNESS_GROUP="$group" AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR="$dir" \
    mise run test-formal-kani > "$dir/lane.txt" 2>&1
  code=$?
  echo "$code" > "$dir/lane.exitcode"
  verdict=$(node -e 'const fs=require("fs");const p=process.argv[1];try{const j=JSON.parse(fs.readFileSync(p,"utf8"));console.log(`${j.verdict}\t${j.cost_summary?.verified_proofs??""}/${j.cost_summary?.selected_proofs??""}\t${j.cost_summary?.total_elapsed_ms??""}\t${j.cost_summary?.max_observed_rss_kb??""}`)}catch(e){console.log("unparsed\t\t\t")}' "$dir/verdict.json" 2>/dev/null)
  printf '%s\t%s\t%s\n' "$group" "$code" "$verdict" >> evidence/al274-mp4-finite-shape-cost/regressions/summary.tsv
  sleep 3
done
