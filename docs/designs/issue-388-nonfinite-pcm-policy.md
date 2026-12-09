---
id: "DESIGN-0388nonfinitepcmseam01"
type: "design"
status: "approved"
title: "Issue #388 non-finite PCM policy seam の consumer 採用"
created: "2026-11-25"
updated: "2026-11-25"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/388"
    - "https://github.com/scarecrow173/ruviform/issues/1171"
    - "https://github.com/scarecrow173/ruviform/issues/1233"
  changes:
    added:
      - type: "file"
        path: "crates/al-locate/src/nonfinite.rs"
      - type: "file"
        path: "crates/al-analysis/tests/rf388_nonfinite_oracle.rs"
      - type: "file"
        path: "crates/al-media/tests/nonfinite_artifact_oracle.rs"
      - type: "file"
        path: "docs/designs/issue-388-nonfinite-pcm-policy.md"
    modified:
      - type: "file"
        path: "Cargo.lock"
      - type: "file"
        path: "crates/al-locate/Cargo.toml"
      - type: "file"
        path: "crates/al-locate/src/decode.rs"
      - type: "file"
        path: "crates/al-locate/src/normalize.rs"
      - type: "file"
        path: "crates/al-analysis/src/cheap.rs"
      - type: "file"
        path: "crates/al-analysis/src/stage.rs"
      - type: "file"
        path: "crates/al-analysis/src/records.rs"
    deleted: []
    renamed: []
    moved: []
    generated:
      - type: "file"
        path: "ui/vendor/ruviform"
  implements: []
  implemented-by: []
  depends-on: []
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/designs/issue-127-rf628-consumer-oracle.md"
  refines: []
  refined-by: []
  derives-from: []
  derived-by: []
  verifies: []
  verified-by: []
  references: []
  defers: []
  deferred-by: []
---

# Issue #388 non-finite PCM policy seam の consumer 採用

## Context

ruviform#1171 は non-finite PCM の policy vocabulary（`Propagate` /
`Reject` / `Replace`）、分類値、bounded scan、stateful DSP 前の policy 適用
を ruviform に置く。ruviform#1233 は offline consumer 向けに全位置と
kind ごとの件数を返す detailed scan を追加し、IEEE 分類と planar index
走査の正本を upstream に置く。substitute value は policy enum に入れず、
境界ごとの prep-time config とする。AudioLens は file-based 解析ツールで
あり、リアルタイム出力の terminal seam は持たない。本 Issue では
`39d245889dc875c47ccc6efa29f1fe2522fdc0d9` の ruviform seam を
AudioLens の artifact・decode・analysis・normalize 境界へ接続する。

## Product policy mapping

| 境界 | ruviform policy | AudioLens の製品意味 | 成果物 / Validity |
| --- | --- | --- | --- |
| ingest → `decoded_pcm` artifact | `Propagate`（bit を書き換えない） | ソース PCM の観測を保存する。f64 WAV では f64 bit 列と順序をそのまま保存する。f32 入力は f64 への数値変換であり、finite/subnormal/±0/±Inf は exact、NaN は NaN 分類を保持するが quiet bit/payload は変換 semantics に従う。 | artifact は解析前の正本。ingest は NaN を欠損へ置換しない。 |
| `decode_input` → `DecodedInput` | `Propagate` | `ruviform_dsp::scan_planar_f64_detailed` で channel ごとに検査する。NaN は missing、±Inf は invalid observation、finite（±0/subnormal を含む）は valid f64 support。payload/quiet bit は解析意味にしない。 | `DecodedInput.nonfinite` に scanned/valid/missing/±Inf count と kind 付き half-open event range を保持する。PCM 値は書き換えない。 |
| cheap analysis の明示的 input-quality rows | `Propagate` + missing-aware aggregation | `input.valid_sample_count`、`input.nonfinite_missing_fraction`、`level.finite_sample_peak`、`level.finite_dc_offset`、`level.finite_rms_dbfs` は finite sample のみを support に使う。 | valid sample が 0 のとき `insufficient_support`。1 つでも finite があれば、欠損率は値と params で表し、partial を表す Validity variant は新設しない。 |
| cheap analysis の既存 raw numeric algorithms | `Propagate` | NaN/±Inf は IEEE 演算に従って伝播する代表経路を残す。例: whole-signal DC は NaN へ、RMS dBFS は既存 floor へ落ちる。 | この挙動を欠損置換と混同しない。missing-aware な値は `level.finite_*` を使う。 |
| cheap feature / tensor artifact | `Propagate` | `input_nonfinite_events` tensor は `[start, end, kind]`（end exclusive、kind 1=NaN, 2=+Inf, 3=-Inf）を保存する。 | feature params と tensor provenance に policy/outcome/count、ruviform resolved rev・precision `f64` を記録する。 |
| locate normalization / resampler | `Reject` | resampler は stateful DSP 境界なので、処理前に non-finite を検出した channel を reject し、normalized artifact を作らない。 | error は explicit。normalized/residual artifact は finite 契約を維持する。 |
| terminal output | NotApplicable | AudioLens の本 scope は file-based analysis dataset であり、device output seam は持たない。 | substitute value は使わない。`Replace` は採用しない。 |

## Representation contract

- NaN の sign/quiet bit/payload は解析上の missing identity ではない。
  `ruviform-audio-core::NonFiniteSampleKind` も意図的にこれらを含まない。
- artifact boundary の bit mutation oracle は別物である。f64 WAV input →
  `decoded_pcm` artifact では bit と順序の保存が製品契約なので、NaN→finite、
  NaN→±Inf、quiet bit 反転、payload 改変、sample order 改変を独立 oracle が
  検出する。
- f32 WAV/MP4 input の f64 widening では、NaN payload/quiet bit の保存を
  製品契約にしない。これは ruviform#1171 の conversion semantics と
  既存 `pcm_nan_classification` の受入残差に一致する。
- serde JSON は non-finite scalar を表現できない。raw propagation の
  non-finite scalar は JSON 上 `null` になりうるため、機械判定には
  `input_nonfinite_events`・count・finite rows を使う。

## Consumer oracle

1. `rf388_nan_missing_validity_provenance_and_events_match_independent_oracle`
   - qNaN/sNaN/異なる payload、±Inf、±0、subnormal を含む f64 input を
     実 `CheapAnalysisStage` に通す。
   - 独立 oracle が missing index ranges、valid sample count、finite peak/DC/RMS、
     support count、Validity、ruviform rev/`precision=f64`、tensor provenanceを
     照合する。
   - raw `level.dc_offset` が non-finite（JSON null）へ伝播することを確認する。
   - finite support 0 の input が `insufficient_support` になることを確認する。
2. `rf388_f64_artifact_bit_oracle_accepts_preservation_and_detects_mutations`
   - 実 `IngestStage` の f64 WAV → `decoded_pcm` artifact が input bit 列を
     順序込みで保存することを確認する。
   - 独立 bit oracle が NaN→finite、NaN→±Inf、quiet bit flip、payload change、
     sample reorder を拒否することを確認する。
3. `resample_boundary_rejects_nonfinite_before_stateful_processing`
   - normalization boundary の `Reject` policy を直接検査する。

ruviform oracle の Pass は consumer 証拠へ転用しない。ruviform側の
scan/apply unit test は mechanism の証拠であり、上記の AudioLens artifact/
stage/manifest 経路の証拠とは分離する。

## Tradeoffs / residual risk

- 既存 raw algorithm を全面的に missing-aware へは変更しない。製品意味を
  明示する新しい finite rows を追加し、raw propagation は代表経路として残す。
  全 algorithm の欠損対応設計は別 Issue の範囲である。
- Validity enum に partial/missing variant は追加しない。現在の契約では
  support count、missing fraction、event tensor、params が欠損の正本であり、
  finite support 0 のみ `insufficient_support` とする。
- event tensor は非有限 sample 数に比例する。offline analysis artifact としては
  明示性を優先し、巨大な欠損入力の圧縮上限は設けていない。
