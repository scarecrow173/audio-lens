#!/usr/bin/env bash
set -u
if [ "$#" -lt 2 ]; then
  echo "usage: run-lane-with-snapshot.sh <name> <command...>" >&2
  exit 2
fi
name="$1"
shift
outdir="$(cd "$(dirname "$0")" && pwd)"
snapshot="$outdir/artifact-snapshot"
mkdir -p "$snapshot"
"$outdir/run-lane.sh" "$name" "$@" &
lane_pid=$!
bench_pid=""
for _ in $(seq 1 240); do
  bench_pid=$(powershell.exe -NoProfile -Command "(Get-CimInstance Win32_Process | Where-Object { \$_.Name -like 'frozen_pipeline*' } | Select-Object -First 1 -ExpandProperty ProcessId)" 2>/dev/null | tr -d '\r' | awk 'NF { print $1; exit }')
  if [ -n "$bench_pid" ]; then
    break
  fi
  sleep 0.5
done
watch_pid=""
scratch=""
if [ -n "$bench_pid" ]; then
  win_temp=$(node -p 'process.env.TEMP || process.env.TMP')
  scratch="${win_temp}\al257-frozen-bench-${bench_pid}\jobs"
  node "$outdir/snapshot-watch.mjs" "$scratch" "$snapshot" >/dev/null 2>&1 &
  watch_pid=$!
fi
wait "$lane_pid"
status=$?
if [ -n "$watch_pid" ]; then
  kill "$watch_pid" 2>/dev/null || true
  wait "$watch_pid" 2>/dev/null || true
fi
{
  printf 'bench_process_id=%s\n' "${bench_pid:-not-found}"
  printf 'scratch_jobs_dir=%s\n' "${scratch:-not-found}"
  printf 'snapshot_dir=%s\n' "$snapshot"
} > "$outdir/$name.snapshot.meta"
exit "$status"
