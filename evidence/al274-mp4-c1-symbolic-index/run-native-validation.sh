#!/usr/bin/env bash
set +e
cd "$(git rev-parse --show-toplevel)" || exit 97
out="evidence/al274-mp4-c1-symbolic-index/native"
mkdir -p "$out"
run_one() {
  name="$1"
  shift
  {
    printf '$'
    printf ' %s' "$@"
    printf '\n'
    "$@"
    rc=$?
    echo "exit=$rc"
  } > "$out/$name.log" 2>&1
  rc=$(sed -n 's/^exit=\([0-9][0-9]*\)$/\1/p' "$out/$name.log" | tail -1)
  printf '%s\n' "${rc:-99}" > "$out/$name.exitcode"
  echo "[$(date -Is)] $name exit=${rc:-99}"
}
run_one check mise run check al-media
run_one lint mise run lint al-media
run_one test mise run test al-media
run_one test-formal mise run test-formal
run_one measure-formal-cost-smoke mise run measure-formal-cost-smoke
