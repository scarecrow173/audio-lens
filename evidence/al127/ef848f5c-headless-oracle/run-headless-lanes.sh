#!/usr/bin/env bash
set +e
out="evidence/al127/ef848f5c-headless-oracle/lane-output"

run_lane() {
  name="$1"
  shift
  start=$(date +%s)
  "$@" > "${out}/${name}.log.txt" 2>&1
  ec=$?
  end=$(date +%s)
  printf 'command=%s\nexit=%s\nwall_seconds=%s\n' "$*" "$ec" "$((end-start))" > "${out}/${name}.meta"
}

run_lane check-ruviform-lock mise run check-ruviform-lock
run_lane check-ruviform-rev mise run check-ruviform-rev
run_lane test-al-media mise run test al-media
run_lane test-al-locate mise run test al-locate
run_lane test-al-job mise run test al-job
run_lane test-al-dataset mise run test al-dataset

start=$(date +%s)
mise run bench-frozen > "${out}/bench-frozen.stdout.log.txt" 2> "${out}/bench-frozen.stderr.log.txt"
ec=$?
end=$(date +%s)
printf 'command=mise run bench-frozen\nexit=%s\nwall_seconds=%s\n' "$ec" "$((end-start))" > "${out}/bench-frozen.meta"

exit 0
