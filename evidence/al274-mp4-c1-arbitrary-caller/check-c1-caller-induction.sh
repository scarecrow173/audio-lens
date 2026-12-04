#!/bin/sh
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
main_expected='"singleton-production-step-shape"
unsat
"ordered-concatenation"
unsat
"exact-consumption-length"
unsat
"index-correspondence"
unsat'
witness_expected='"accepted-domain-witness"
sat'

check_output() {
    label=$1
    expected=$2
    shift 2
    output=$("$@" 2>&1) || {
        printf '%s\n' "$output"
        exit 1
    }
    printf '%s\n' "$output"
    if [ "$output" != "$expected" ]; then
        printf '%s\n' "$label: unexpected solver results" >&2
        exit 1
    fi
}

check_output 'C1 caller induction model' "$main_expected" \
    cvc5 --force-logic=ALL --dt-stc-ind --int-wf-ind --incremental --tlimit-per=5000 \
    "$here/c1-caller-induction.smt2"
check_output 'C1 caller induction domain witness' "$witness_expected" \
    cvc5 --force-logic=ALL --incremental --finite-model-find --fmf-fun --tlimit-per=5000 \
    "$here/c1-domain-witness.smt2"
printf '%s\n' 'C1 caller induction model: Pass'
