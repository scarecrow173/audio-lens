Refs #274

## Why

PR #449 fixed the bounded-length reject proof and recorded the Ok-path and symbolic-length measurements. The remaining WAV candidates either repeat the same channel-agnostic decode path or hit the symbolic-length memory wall. Issue #274 needs the assurance boundary fixed before more proof cost is spent.

## What changed

- Adds `evidence/al274-next-boundary3/`, the third analysis-only boundary analysis.
- Recommends `wav-pcm-conv-assurance-boundary-closeout`: normalize WAV-PCM-CONV-007 and WAV-ROUNDTRIP-010 residuals across the matrix and specs, classifying them as proven bounded local, measured-infeasible, Deferred, Accepted residual, or product/contract gap.
- Records product 9..=10 shape enumeration as fallback only: extrapolated max RSS is about 2.63-2.89 GiB and aggregate elapsed about 19.9 minutes, but it adds no new production branch.
- Separates transparent transfer API absence, arbitrary-length production correspondence, MP4/AVI theorem gaps, controlled 228-member pack re-measurement, and docs/matrix drift as closeout decisions or proposals.

## Scope

Evidence/docs only. No production code, proof harness, runner, mise task, matrix generator, matrix count, `Cargo.lock`, or ruviform rev change.

## Tradeoffs

The recommended slice adds no runtime guarantee by itself. It prevents stale residuals from driving repeated low-value proof work. If a coordinator explicitly requires one more proof, the fallback band is feasible by extrapolation but still not recommended.

## Blast Radius

None. Files are limited to `evidence/al274-next-boundary3/`.

## Verification

- `mise run setup`: Pass
- `mise run measure-formal-cost-smoke`: Pass, print-plan only, 111 groups / 228 members / 0 errors
- `validate-matrix.mjs`: PASS canonical=247 local=228 legacy=19 spike_excluded=12 proptest=14 deterministic=23 properties=30
- JSON/Markdown/reference consistency, `git diff --cached --check`, prek on evidence files: Pass
- Kani/Rust lanes: NotRun, docs/evidence-only slice with no production/test/proof/runner/matrix change

Generated with [Devin](https://devin.ai)
