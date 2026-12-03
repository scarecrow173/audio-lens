---
id: "DESIGN-al274Mp4TableOverall"
type: "design"
status: "draft"
title: "Issue #274 MP4-TABLE-005 Property overall closure design"
created: "2026-12-04"
updated: "2026-12-04"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
      - type: "doc"
        path: "docs/designs/al274-mp4-table-overall.md"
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
  implements:
    - "docs/specs/al274-mp4-table-overall.md"
  implemented-by: []
  depends-on:
    - "docs/specs/al274-mp4-table-overall.md"
    - "docs/specs/formal-verification-boundary.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/designs/al274-cost-matrix-completion.md"
    - "docs/designs/al274-formal-verification-boundary.md"
  refines: []
  refined-by: []
  derives-from:
    - "POLICIES.md"
  derived-by: []
  verifies: []
  verified-by:
    - "docs/test-specs/al274-mp4-table-overall.md"
  references:
    - "evidence/al274-mp4-table-overall/boundary-analysis.md"
    - "evidence/al274-kani-coverage-matrix/coverage-matrix.json"
  defers:
    - "MP4-TABLE-005 arbitrary-length/full-integer table proof"
    - "MP4 parser whole-call symbolic proof"
  deferred-by: []
metadata:
  experiments:
    adopted:
      - "finite-shape proof + prefix transition + deterministic parser oracle + documented induction"
    rejected:
      - "full-width direct multi-chunk symbolic composition"
---

# Issue #274 MP4-TABLE-005 Property overall closure design

## Design policy

新しい任意長証明や full-width multi-chunk proof は追加しない。既に実測されている finite-shape proof と prefix transition proof を Required member set に明示し、parser の count consistency を deterministic oracle で接続する。

## Connection assembly

1. T1: parser が stts/ctts count を stsz と一致させ、`dts_series`/`cts_series`/`pts_series` へ渡す。
2. T2: parser が stsc/stsz map 数を一致させ、`build_chunk_map` が prefix を保って sample map を作る。
3. T3: synthetic writer の valid multi-run MP4 を実 `decode_mp4` に通し、DTS/PTS、packet length、PCM ordering を観測する。

`mp4_chunk_map_prefix_step_bounded_exact` は 1 transition の machine-checked proofであり、任意長 theorem へ自動拡張しない。任意長合成は documented induction と明記する。

## Cost boundary

full u32 size/full u64 offset の direct multi-chunk composition は 8.3 GiB 超の既知 cost cliff があるため採用しない。canonical composition は u8-bounded ordering/boundary、full-width overflow exactness は append seam 側に分離する既存境界を維持する。

## Residual scope

- 任意長/full integer stts/ctts accumulation。
- 任意長/full integer stsc first/spc combination と multi-chunk materialization。
- spc 5+、sizes len 5+、5+ samples/chunks/run entries。
- parser whole-call symbolic proof。
- PCM extraction/conversion、diagnostics、I/O、allocation、公開 API 全体 no-panic。
