Refs #274

## Why

PR #446 closed the WAV `decode_samples` shape-enum grid at channels×frames≤8 (20 pairs). Issue #274 needs the next minimal coherent verification slice selected before implementation; this PR fixes that boundary analysis only — no proof harness, runner, mise task, matrix, or production changes.

## What changed

- `evidence/al274-next-boundary2/`: second boundary analysis. Recommends `wav-decode-bounded-length` — bounded symbolic data length on `decode_samples` (mono Ok-path 6 proofs + multi-frame_bytes reject-path 1 proof) — promoting PR #444's deferred runner-up. Per-candidate evaluation covers band-continuation feasibility, guarantees/boundary/harness split/cost extrapolation/RSS feasibility/exclusion rationale.

## Scope

Evidence/docs only. `Cargo.lock`, ruviform rev, matrix counts, production code untouched.

## Tradeoffs

Symbolic-capacity Vec + symbolic-trip loops are an unmeasured pattern — feasibility is uncertain and canary-first with a shrink ladder is mandatory; even failure yields measured-infeasible evidence closing the candidate. Band continuation (product 9..=10) is feasible by extrapolation but asymptotic with diminishing returns and an approaching RSS ceiling, so it is recorded as fallback rather than recommended. symbolic fmt / unsupported-fmt / byte-domain / whole-call / writer-roundtrip exclusions are reconfirmed with no new evidence.

## Blast Radius

None — new files under `evidence/al274-next-boundary2/` only.

## Verification

- `mise run setup`: Pass; `measure-formal-cost-smoke` (print-plan): Pass, 110 groups / 227 members / 0 errors
- `validate-matrix.mjs`: PASS canonical=246 local=227 (unchanged); `git diff --check` + prek on new files: Pass
- Kani lanes / formal cost measurement: NotRun (docs/evidence-only per verify-workspace; new proofs not implemented)

Generated with [Devin](https://devin.ai)
