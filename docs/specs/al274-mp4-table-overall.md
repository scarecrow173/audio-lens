---
id: "SPEC-al274Mp4TableOverall"
type: "spec"
status: "proposed"
title: "Issue #274 MP4-TABLE-005 Property overall closure slice"
created: "2026-12-04"
updated: "2026-12-04"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
      - type: "doc"
        path: "docs/specs/al274-mp4-table-overall.md"
      - type: "doc"
        path: "docs/designs/al274-mp4-table-overall.md"
      - type: "doc"
        path: "docs/test-specs/al274-mp4-table-overall.md"
      - type: "dir"
        path: "evidence/al274-mp4-table-overall/"
    modified:
      - type: "file"
        path: "crates/al-media/tests/mp4.rs"
      - type: "dir"
        path: "evidence/al274-kani-coverage-matrix/"
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on:
    - "POLICIES.md"
    - "docs/specs/formal-verification-boundary.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/specs/al274-cost-matrix-completion.md"
    - "docs/specs/al274-closeout-evaluation.md"
  refines: []
  refined-by: []
  derives-from:
    - "POLICIES.md"
  derived-by: []
  verifies: []
  verified-by:
    - "docs/test-specs/al274-mp4-table-overall.md"
  references:
    - "evidence/al274-kani-coverage-matrix/coverage-matrix.json"
  defers:
    - "MP4-TABLE-005 arbitrary-length/full-integer table proof"
    - "MP4 parser whole-call symbolic proof"
  deferred-by: []
metadata:
  experiments:
    adopted: []
    rejected:
      - "full-width direct multi-chunk composition as canonical evidence (known memory-cost cliff)"
---

# Issue #274 MP4-TABLE-005 Property overall closure slice

## Purpose

MP4-TABLE-005 の `local proof Pass / Property overall NotRun` を、実測された bounded proof、parser integration oracle、mutation、cost evidence に基づいて解消する。Issue #274 全体は close しない。

## Scope

- stts/ctts/PTS、stsc/stsz/stco の既存 finite-shape proof を Required member set として明示する。
- `mp4_chunk_map_prefix_step_bounded_exact` を MP4-TABLE-005 にも帰属させ、prefix transition evidence として集計する。
- parser integration oracle に ctts/stsc count mismatch の negative oracle を追加する。
- coverage matrix を実測 verdict で更新する。

## Non-goals

- 任意長/full integer table の machine-checked theorem。
- parser whole-call symbolic proof。
- MP4-PCM-EXTRACT-007、AVI/WAV residual。
- diagnostics、I/O、allocation、公開 API 全体 no-panic。
- docs index 更新。

## Acceptance

Property overall `Pass` は、上記 bounded model と deterministic parser oracle の Required member set に限定する。残る未証明領域は Deferred/Unsupported として matrix に残す。
