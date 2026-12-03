#!/bin/sh
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
expected='empty-base-domain
sat
empty-base
unsat
classification-and-error-precedence
unsat
skip-and-empty-append
unsat
success-progress-and-length
unsat
prefix-preservation
unsat
selected-suffix-order-and-byte
unsat
suffix-covers-output
unsat
bounded-length-under-capacity-premise
unsat
first-error-and-stop
unsat
all-examined-entries-succeeded
unsat
overlapping-copy-domain-with-output-longer-than-input
sat
selected-overflow-domain
sat
selected-past-end-domain
sat
unselected-overflow-domain
sat'

output=$(z3 -smt2 "$here/c2-selected-copy.smt2" 2>&1) || {
    printf '%s\n' "$output"
    exit 1
}
printf '%s\n' "$output"
if [ "$output" != "$expected" ]; then
    printf '%s\n' 'C2 selected-copy model: unexpected solver results' >&2
    exit 1
fi
printf '%s\n' 'C2 selected-copy model: Pass'
