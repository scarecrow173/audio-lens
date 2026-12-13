# 検証結果: WAV decode_samples shape enum wider domain

基点は `origin/main`（作業開始時 HEAD `9000f9ec`、PR #444 merge
後）。検証対象 SHA は implementation/proof commit
（`test(formal)` commit）であり、evidence commit は logs・audit
metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR
head は push 後に PR 本文へ記録する（commit は自身の commit id を
含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定した。slice 選定の
経緯として、coverage matrix の残 Required/NotRun を走査し、
`wav-decode-shape-enum-wide`（PR #442）が residual として明示した
「channels×frames>6 の shape・channels≥7・frames≥7 への一般化」の
うち bounded/enumerated で成立する product 7..=8 band
`[(1,7)(7,1)(1,8)(8,1)(2,4)(4,2)]` を対象にした。merge 済みの同型
slice と同じ layout-major 構造を WAV `decode_samples` seam へ適用し、
新 group `wav-decode-shape-enum-wider`（6 proof）として追加した。
既存 product≤4 shape（`wav-decode-shape-enum` の le3/eq4 群と
`wav-pcm-stream-order` の stereo 2 frame）・product 5..=6 shape
（`wav-decode-shape-enum-wide`）との合併で、channels≤8・frames≤8・
channels×frames≤8 の全 20 (channels,frames) 組を完結する。
channels×frames>8 の shape・任意長 stream・symbolic fmt・全 byte
domain・parser whole-call・writer/round-trip は残件として維持する。
canonical harness 数は 240→246、canonical local は 221→227 に増える。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.0、mise 2026.11.2 で実行した。
生ログは `normal-verification.log` に集約した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 151 件を含む全対象テスト |
| `mise run test-formal` | 0 | Pass。formal_containers 8・formal_wav 11・pcm_nan_classification 3 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass |
| `mise run measure-formal-cost-smoke` | 0 | Pass（print-plan のみで Kani 実行なし） |
| `mise exec -- prek run --all-files` | 0 | Pass（初回は trailing whitespace/EOF/biome hook が selective-closure 再生成 log と generated matrix を修正し、再実行で全 hook Pass。`prek.log` は最終 Pass run） |

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。
runner は Windows 側 `mise run test-formal-kani` が WSL mirror 内で
実行する。`KANI_JOBS=1`（runner は harness を逐次実行）、
`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する
runner flag はなく、proof の `#[kani::unwind(24)]`（shape 反復 6・
decode 内 sample 反復 ≤8・assert 照合 ≤8・oracle bit loop ≤22 より
深い）、loop bound、`kani::assume`、fmt/alloc/IO stub は先行 slice
と同系統。wider 専用 storage は layouts 0..=4 が 32 byte
（`symbolic_wav_stream_storage_wider`）、layout 5 が 64 byte
（`symbolic_wav_stream_storage_wider_f64`）で、product 8 の最大需要
（width≤4 は 8×4=32 byte、width8 は 8×8=64 byte）をそれぞれの
上限内に収める。既存 proof の storage・domain・unwind は一切変更
していない。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=wav-decode-shape-enum-wider AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-decode-shape-enum-wider/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary subset（最重量 3 proof: width24 + width32 + float64） | pass | 3 proofs | 計 595883 ms | max 1892368 KiB |
| canary（pre-mutation、全 6 proofs） | pass | 6 proofs 全件 | 計 654904 ms | max 1891820 KiB |
| mutation | fail（期待どおり） | width16 のみ FAILED、他 5 件 Pass | 計 393278 ms | max 1889140 KiB |
| post-revert canonical | pass | 6 proofs 全件 | 計 821644 ms | max 1892828 KiB |

post-revert canonical lane の verdict は
`kani-post-revert/verdict.json`、raw log は
`kani-post-revert/kani-*.txt` に各 `VERIFICATION:- SUCCESSFUL` が
ある。設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす（最大
RSS は 1892828 KiB ≈ 1.81 GiB で budget の約 45%、最長 proof は
float32 の 270551 ms で budget の約 45%）。subset canary の 3 proof
も全件 budget 内（最長 width32 235469 ms・max RSS 1892368 KiB）で、
domain 縮小は不要と判断した。wide slice post-revert（計 738389 ms・
max 1474504 KiB）比で時間は約 1.11 倍・RSS は約 1.28 倍に増えたが、
shape 反復あたりの最大 sample 数が 6 から 8 へ、sample/decode 合計が
34 から 46 へ増えた分であり、いずれも budget 内に収まる。なお本
slice の lane は別 workspace の Kani lane と WSL2 を共有しており、
float32/float64 の post-revert 時間（270551/190664 ms）は canary 時
（91982/44052 ms）より contention で増えているが、budget 判定には
影響しない。

## Mutation detection と byte-for-byte revert

semantic mutation として、先行 slice と同じ production
`decode_samples` の s16 dispatch byte order 反転
（`[raw[0], raw[1]]` → `[raw[1], raw[0]]`、
`mutation-byte-order-swap.diff`）を適用した。wire byte の位置対応を
直接反転させる composition-layer mutation であり、wider domain
でも oracle が機能することを実証する。

- mutation lane: exit 1、lane verdict `fail`（5 verified / 1 failed）。
- `wav_decode_samples_shape_wider_width16_bounded_exact` のみが
  `VERIFICATION:- FAILED`。width8/width24/width32 は mutation が
  s16 arm のみを触るため Pass、float32/float64 は別 dispatch arm
  のため Pass — 先行 slice と同じ検出パターン。
- mutation raw log: `kani-mutation/`。
- 復元: pre-mutation backup から byte-for-byte 復元し、
  `revert-check.txt` が pre-mutation/mutated/post-revert の wav.rs
  sha256 を記録する（pre-mutation = post-revert =
  `293a61f9df334ccd14f35afe5a187bb49ee9b274a938e31d78b09c6d2e39949c`、
  mutated = `b614522beeb43524b0c91ea8f00049659e55efbe3ad9eae83ebbe8785c788874`）。
  `wav.rs.before-mutation` は検証済み復元 bytes を保存し、
  mutation diff の再現に使う。revert 後の bytes は fmt-clean で
  変更を受けておらず、post-revert canonical lane がこの bytes を
  そのまま検証した。最終 commit 対象 source の sha256 は
  `tested-source-sha256.txt` に記録する。

post-revert canonical lane は上表のとおり Pass に戻った。

## Production seam と保証範囲

proof harness は production `decode_samples` を concrete fmt +
wider storage（8 値 alphabet の symbolic byte domain）で直接呼び、
返り値を独立 oracle（`shape_layout_expectation`・
`expected_shape_layout_sample_bits`・`assert_shape_layout_decode`、
先行 slice と同一経路）と照合する。scalar per-sample 変換
semantics は既存 `wav-pcm-conversion`/`wav-pcm-float-conversion`
proof 群が、stereo 2 frame の stream-order は
`wav-pcm-stream-order` が、product≤4 の shape enum は
`wav-decode-shape-enum` が、product 5..=6 は
`wav-decode-shape-enum-wide` が、mid-frame fault は同 group の
fault proof が所有する。本 group は Ok 経路の bounded shape 列挙に
おける per-position sample bit・sample_format/codec label の写像を
product 7..=8 領域で所有する。

証明範囲は 6 concrete layout（u8/s16/s24/s32/f32/f64）× wider
shape 群 6 shape（(1,7)(7,1)(1,8)(8,1)(2,4)(4,2)、
channels×frames∈{7,8}、最大 8 sample/decode、integer/float32 は
32 byte・float64 は 64 byte の symbolic storage、alphabet 8 値 byte
domain、channels/frames/sample_rate/block_align/format_tag は
concrete、PCM data bytes は symbolic）のみに限る。
channels×frames>8 の shape（channels≥9・frames≥9・product>8 内部
形状 (3,3)(2,5)(5,2)(2,6)(6,2)(3,4)(4,3) 等を含む）・任意長
stream・alphabet 外 byte domain・symbolic fmt field・error 経路・
parser integration whole-call・writer/round-trip・diagnostics・
I/O・allocation・公開 API 全体 no-panic は証明していない。
WAV-PCM-CONV-007 Property overall は引き続き
Required/NotRun である。

## Cost comparison

本 group は post-revert 計 821644 ms / max observed RSS 1892828
KiB。1 proof あたり約 44〜271 秒・約 0.90〜1.81 GiB で、decode
sample 反復（最大 46 sample/group）と oracle 照合が支配的 cost
である。最大 RSS の `width32` 1892828 KiB は 4 GiB budget の約
45% で十分な headroom がある。wide slice `wav-decode-shape-enum-
wide` post-revert（計 738389 ms・max 1474504 KiB）比で時間は約
1.11 倍・RSS は約 1.28 倍。`cost-comparison.md` の
`current_registry_extension` に 6 member の未計測枠として記録
される（selective 実測を assurance-pack cost へ合算しない既存
規則どおり）。

## Coverage matrix

`build-matrix.mjs` で `coverage-matrix.json` / `coverage-matrix.md` /
`cost-comparison.md` を再生成し、`validate-matrix.mjs` が
`canonical=246 local=227 legacy=19 spike_excluded=12 proptest=14
deterministic=23 properties=30` で PASS した（`build-matrix.log`、
`validate-matrix.log`）。`measure-formal-cost-smoke` も exit 0
（`cost-smoke.log`、print-plan のみで Kani 実行なし）。
`al274-wav-selective-closure` の mutation/native ledger は新しい
wav.rs bytes に対して再 baseline した（5 mutation 全件 detected・
byte-for-byte revert、5 native task 全件 exit 0）。WAV-PCM-CONV-007
の `overall_verdict` は Required/NotRun のまま（local proof のみ
Pass）。

## NotRun / Unsupported / NotApplicable

- WAV-PCM-CONV-007 の channels×frames>8 の shape
  （channels≥9・frames≥9・product>8 内部形状を含む）・任意長
  stream・alphabet 外 byte domain・symbolic fmt field・error 経路・
  parser integration whole-call・writer/round-trip: NotRun。
- symbolic fmt を通した `decode_samples` 統合: NotRun（先行 slice
  で measured-infeasible 確定済み、再挑戦せず）。
- WAV-ROUNDTRIP-010 arbitrary length/symbolic fmt/whole-call:
  NotRun。
- MP4 側の残件（channels×frames>6 shape・error/accept 境界の
  channels≥4・5 frame 以上・C6 len65+）: NotRun。
- 未選択 Kani group、legacy timeout proof を含む全件 lane:
  NotRun。この slice の必須検証ではない。
- controlled assurance-pack の現行 member 集合に対する再測定:
  NotRun（`cost_matrix.current_registry_extension` の規則どおり、
  selective 実測を合算しない）。
- branch CI: NotApplicable/NotRun。merge 後の main SHA に対する
  CI 証拠は Coordinator が確認する。
- 統合 CI: NotRun。
- GUI/hardware/audio-device gate: NotApplicable。
- `/usr/bin/time -v`: WSL Ubuntu で利用可能であり、全 Kani proof で
  max RSS を測定した。
