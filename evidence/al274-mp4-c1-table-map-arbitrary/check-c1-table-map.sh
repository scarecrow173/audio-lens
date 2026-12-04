#!/bin/sh
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
expected='stsc-base-domain
sat
stsc-run-step-progress
unsat
stsc-prefix-preservation
unsat
stsc-suffix-assignment-and-chunk-window
unsat
stsc-final-cover
unsat
stsc-nonfinal-frontier
unsat
append-base-domain
sat
append-success-progress-cursor-and-offset
unsat
append-cursor-map-invariant
unsat
append-prefix-preservation
unsat
append-suffix-tuple
unsat
append-zero-size-progress
unsat
append-final-sample-is-checked
unsat
append-missing-size-priority
unsat
append-overflow-classification-and-partial-tuple
unsat
append-success-domain
sat
append-overflow-domain
sat
append-missing-domain
sat
table-chunk-composition-domain
sat
table-chunk-progress-and-cursor-map-invariant
unsat
table-final-exact-exhaustion-accepts
unsat
table-trailing-size-reject
unsat'

output=$(z3 -smt2 "$here/c1-table-map.smt2" 2>&1) || {
    printf '%s\n' "$output"
    exit 1
}
printf '%s\n' "$output"
if [ "$output" != "$expected" ]; then
    printf '%s\n' 'C1 table-map model: unexpected solver results' >&2
    exit 1
fi
printf '%s\n' 'C1 table-map model: Pass'
