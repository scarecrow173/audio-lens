#!/bin/sh
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
main_expected='"accept-exact-complement"
unsat
"trailing-exact-complement"
unsat
"exact-consumption-length"
unsat
"result-tuples-correspondence"
unsat
"ordered-concatenation"
unsat
"index-correspondence"
unsat'
witness_expected='"accepted-domain-witness"
sat
"missing-size-rejection-witness"
sat
"overflow-rejection-witness"
sat
"trailing-rejection-witness"
sat'
injection_expected='"trailing-acceptance-counterexample-injection"
unsat
"missing-size-acceptance-counterexample-injection"
unsat
"overflow-acceptance-counterexample-injection"
unsat'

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

check_output 'C1 caller-loop induction model' "$main_expected" \
    cvc5 --force-logic=ALL --dt-stc-ind --int-wf-ind --incremental --tlimit-per=5000 \
    "$here/c1-caller-loop-induction.smt2"
check_output 'C1 caller-loop domain witness' "$witness_expected" \
    cvc5 --force-logic=ALL --incremental --finite-model-find --fmf-fun --tlimit-per=5000 \
    "$here/c1-caller-loop-domain-witness.smt2"
check_output 'C1 caller-loop counterexample injection' "$injection_expected" \
    cvc5 --force-logic=ALL --incremental --tlimit-per=5000 \
    "$here/c1-caller-loop-counterexample-injection.smt2"
printf '%s\n' 'C1 caller-loop induction model: Pass'
