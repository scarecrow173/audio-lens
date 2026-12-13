Refs #274

## Why

PR #442 closed the WAV `decode_samples` shape-enum grid at channels×frames≤6 (14 pairs). Issue #274 needs the next minimal coherent verification slice selected before implementation; this PR fixes that boundary analysis only — no proof harness, runner, mise task, matrix, or production changes.

## What changed

- `evidence/al274-next-boundary/`: boundary analysis selecting `wav-decode-shape-enum-wider` (channels×frames product 7..=8 band, 6 shapes {(1,7)(7,1)(1,8)(8,1)(2,4)(4,2)}, layout-major, 6 proofs) as the next slice. Per-candidate evaluation covers guarantees/boundary/harness split/cost extrapolation/RSS feasibility/exclusion rationale; arbitrary-length symbolic data length recorded as the deferred next candidate.

## Scope

Evidence/docs only. `Cargo.lock`, ruviform rev, matrix counts, production code untouched.

## Tradeoffs

Shape enumeration is asymptotic — product≤8 does not complete the grid, and slice19-measured symbolic fmt/data-length walls mean arbitrary (channels,frames) generalization needs a separate production-structure proposal (recorded, not implemented). Cost/RSS figures are extrapolations from PR #442 measurements pending the implementation slice's canary.

## Blast Radius

None — new files under `evidence/al274-next-boundary/` only.

## Verification

- `mise run setup`: Pass; `measure-formal-cost-smoke` (print-plan): Pass, 109 groups / 0 errors
- `validate-matrix.mjs`: PASS canonical=240 local=221 (unchanged); `git diff --check` + prek on new files: Pass
- Kani lanes / formal cost measurement: NotRun (docs/evidence-only per verify-workspace; new proofs not implemented)

Generated with [Devin](https://devin.ai)
