#!/bin/sh
set -u
run_lane() {
  name=$1
  shift
  "$@" > "evidence/al274-mp4-c1-caller-loop-induction/validation/$name.txt" 2>&1
  code=$?
  printf '%s\n' "$code" > "evidence/al274-mp4-c1-caller-loop-induction/validation/$name.exitcode"
  printf '%s %s\n' "$name" "$code"
}
run_lane fmt mise run fmt
run_lane check-al-media mise run check al-media
run_lane lint-al-media mise run lint al-media
run_lane test-al-media mise run test al-media
run_lane test-formal mise run test-formal
run_lane measure-formal-cost-smoke mise run measure-formal-cost-smoke
run_lane node-check-runner node --check tools/run-formal-kani.mjs
run_lane node-check-matrix-build node --check evidence/al274-kani-coverage-matrix/build-matrix.mjs
run_lane node-check-matrix-validate node --check evidence/al274-kani-coverage-matrix/validate-matrix.mjs
