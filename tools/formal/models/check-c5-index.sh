#!/bin/sh
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
expected=$(cat <<'EOF'
empty-domain
sat
accepted-length-to-model
unsat
sample-count
unsat
loop-bounds-and-progress
unsat
nontrivial-domain
sat
coordinate-to-index
unsat
wire-window
unsat
index-to-coordinate
unsat
EOF
)
output=$(z3 -smt2 "$here/c5-index.smt2" 2>&1) || {
    printf '%s\n' "$output"
    exit 1
}
printf '%s\n' "$output"
if [ "$output" != "$expected" ]; then
    printf '%s\n' 'C5 integer model: unexpected solver results' >&2
    exit 1
fi
printf '%s\n' 'C5 integer model: Pass'
