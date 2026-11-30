#!/usr/bin/env bash
set -u
if [ "$#" -lt 2 ]; then
  echo "usage: run-lane.sh <name> <command...>" >&2
  exit 2
fi
name="$1"
shift
outdir="$(cd "$(dirname "$0")" && pwd)"
log="$outdir/$name.log.txt"
meta="$outdir/$name.meta"
start_ms=$(date +%s%3N)
start_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)
"$@" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
end_ms=$(date +%s%3N)
end_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)
printf 'command=%s\n' "$*" > "$meta"
printf 'exit_code=%s\n' "$status" >> "$meta"
printf 'start_utc=%s\n' "$start_utc" >> "$meta"
printf 'end_utc=%s\n' "$end_utc" >> "$meta"
printf 'wall_ms=%s\n' "$((end_ms-start_ms))" >> "$meta"
exit "$status"
