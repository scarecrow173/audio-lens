---
id: "TSPEC-al274Mp4TableOverall"
type: "test-spec"
status: "proposed"
title: "Issue #274 MP4-TABLE-005 Property overall verification"
created: "2026-12-04"
updated: "2026-12-04"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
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
    - "docs/specs/al274-mp4-table-overall.md"
    - "docs/designs/al274-mp4-table-overall.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/test-specs/al274-cost-matrix-completion.md"
  refines: []
  refined-by: []
  derives-from:
    - "POLICIES.md"
  derived-by: []
  verifies:
    - "docs/specs/al274-mp4-table-overall.md"
    - "docs/designs/al274-mp4-table-overall.md"
  verified-by: []
  references:
    - "evidence/al274-mp4-table-overall/verification.md"
  defers:
    - "MP4-TABLE-005 arbitrary-length/full-integer table proof"
    - "MP4 parser whole-call symbolic proof"
  deferred-by: []
metadata:
  experiments:
    adopted: []
    rejected: []
---

# Issue #274 MP4-TABLE-005 Property overall verification

## Required parser oracle

- `finite_multi_run_table_drives_timing_and_pcm_order_through_parser`: valid multi-run stts/ctts/stsc、4 chunk、5 sample の timing/PCM ordering を実 parser で観測する。
- `ctts_sample_count_mismatch_is_malformed`: ctts count mismatch を malformed で拒否する。
- `stsc_overmapped_sample_count_is_malformed`: stsc が stsz より多く写像する table を malformed で拒否する。
- `stsc_undermapped_sample_count_is_malformed`: stsc が stsz より少なく写像する table を malformed で拒否する。

## Formal/selective regression

- `mp4-table-chunk-map`
- `mp4-table-time`
- `mp4-table-finite-shape`
- `mp4_chunk_map_prefix_step_bounded_exact`

cost matrix の controlled assurance-pack measurement を canonical cost evidence とし、local rerun を置き換えない。

## Mutation/revert

- ctts count validation removal が ctts oracle で検出されること。
- build_chunk_map final count validation removal が stsc undermapping oracle で検出されること。
- production file が byte-for-byte revert されること。

## Verdict rule

実行した検証だけを Pass と記録する。実行していない whole-call symbolic proof、任意長 invariant、diagnostics/I/O/allocation は Deferred/Unsupported のまま残す。
