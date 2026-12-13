Refs #274

## Summary

Third analysis-only boundary slice after PR #449. Selects `wav-pcm-conv-assurance-boundary-closeout` (docs/matrix residual normalization) as the next minimal coherent slice, and records why further concrete/enumerative Kani expansion of WAV `decode_samples` is not cost-effective under the current production structure.

- **Recommended next slice**: normalize WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 assurance boundaries across the coverage matrix and both specs. Classify residuals as proven bounded local, measured-infeasible, Deferred, Accepted residual, or product/contract gap. No new harness.
- **Why not more shape enumeration**: `decode_samples` is channel-agnostic after layout validation, so product 9..=10 adds no new production branch. It is extrapolated feasible (max RSS about 2.63-2.89 GiB, aggregate elapsed about 19.9 min) but recorded only as fallback because the grid is asymptotic and the next band approaches the 4 GiB ceiling.
- **Symbolic-length boundary**: mono Ok-path timed out at K=12/10/9 with cbmc RSS about 22-29 GiB; even the reject path hits symbolic-slice-offset cost when length is symbolic. The same boundary blocks naive writer, round-trip, parser, and dynamic Vec expansion.
- **Closeout residuals**: transparent same-format transfer API absence, arbitrary-length production correspondence, MP4/AVI theorem gaps, current 228-member controlled pack re-measurement, and WAV docs/matrix drift are separated as decisions or proposals rather than hidden behind more harnesses.

#### Test plan

- [x] `mise run setup` — Pass
- [x] `mise run measure-formal-cost-smoke` — Pass, print-plan only, 111 groups / 228 members / 0 errors
- [x] `validate-matrix.mjs` — PASS canonical=247 local=228 legacy=19 spike_excluded=12 proptest=14 deterministic=23 properties=30
- [x] JSON/Markdown/reference consistency, `git diff --check`, prek on evidence files — Pass
- [x] Kani/Rust lanes — NotRun, docs/evidence-only slice with no production/test/proof/runner/matrix change

Generated with [Devin](https://devin.ai)
