# 検証結果: MP4 decode_pcm_bytes shape enum wide domain

基点は `origin/main`（作業開始時、PR #433 merge 後、HEAD
`88d6e02a`）。検証対象 SHA は implementation/proof commit
（`test(formal)` commit）であり、evidence commit は logs・audit
metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR
head は push 後に PR 本文へ記録する（commit は自身の commit id を
含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定した。slice 選定の
経緯として、coverage matrix の残 Required/NotRun を走査し、
`mp4-pcm-decode-shape-enum`（slice20、PR #431）が `unproven_scope`
に明示した「channels×frames>4 の shape・channels≥5・frames≥5 への
一般化」のうち bounded/enumerated で成立する product 5..=6 領域を
対象にした。error/accept 境界の channels≥4・5 frame 以上は slice22
（PR #433）の canary が 600 秒 timeout で infeasible を実測済みの
ため本 slice の対象にせず、channels×frames≤6 の shape 列挙
（product≤4 の既存 8 shape と合併して channels≤6・frames≤6・
channels×frames≤6 の全 14 組を完結）のみを新 group
`mp4-pcm-decode-shape-enum-wide`（6 proof）として追加した。
canonical harness 数は 228→234、canonical local は 209→215 に増える。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2 で実行した。
生ログは `normal-verification.log` に集約した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 151 件を含む全対象テスト |
| `mise run test-formal` | 0 | Pass。formal_containers 8・formal_wav 11・pcm_nan_classification 3 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass |
| `mise exec -- prek run --all-files` | 0 | Pass |

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。
runner は Windows 側 `mise run test-formal-kani` が WSL mirror 内で
実行する。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を
無効化する runner flag はなく、proof の `#[kani::unwind(12)]`
（shape 反復 6・decode 内 sample 反復 ≤6・oracle byte 反復 ≤8
より深い）、loop bound、`kani::assume`、fmt/alloc/IO stub は
slice20 と同一。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-decode-shape-enum-wide AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-decode-shape-enum-wide/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary subset（最重量 2 proof: int width32 + float width64） | pass | 2 proofs | 計 197380 ms | max 1611044 KiB |
| canary（pre-mutation、全 6 proofs） | pass | 6 proofs 全件 | 計 478188 ms | max 1609628 KiB |
| mutation | fail（期待どおり） | integer width16/24/32 の 3 件 FAILED、他 3 件 Pass | 計 263940 ms | max 1593672 KiB |
| post-revert canonical | pass | 6 proofs 全件 | 計 605869 ms | max 1609856 KiB |

post-revert canonical lane の verdict は
`kani-post-revert/verdict.json`、raw log は
`kani-post-revert/kani-*.txt` に各 `VERIFICATION:- SUCCESSFUL` が
ある。設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす（最遅は
`integer_shape_wide_width32` の 291211 ms、最大 RSS は同 proof の
1609856 KiB ≈ 1.54 GiB で budget の約 38%）。slice22 の
`mp4-pcm-decode-error` post-revert（計 1686665 ms・max
4037336 KiB ≈ budget の 96%）と異なり、本 group は reason literal
の memcmp 走査を持たない shape 群のため cost 構造が別系統であり、
余裕は十分である。

## Mutation detection と byte-for-byte revert

semantic mutation として、slice20 と同じ production
`decode_pcm_integer_sample` の endian dispatch 反転
（`if big_endian` → `if !big_endian`、
`mutation-endian-dispatch-swap.diff`）を適用した。
composition-layer mutation であり、`big_endian` が symbolic なため
両 endian 領域で反例が存在する。wide domain でも oracle が
機能することを実証する。

- mutation lane: exit 1、lane verdict `fail`（3 verified / 3 failed）。
- integer width16/24/32 の 3 proof が `VERIFICATION:- FAILED`
  （per-sample bit oracle の assertion failure）。width8 は 1 byte
  sample で endian が値に影響しないため Pass、float width32/64 は
  別 dispatch のため影響を受けず Pass — slice20 と同じ検出
  パターン。
- mutation raw log: `kani-mutation/`。
- 復元: pre-mutation backup から byte-for-byte 復元し、
  `revert-check.txt` が pre-mutation/mutated/post-revert の mp4.rs
  sha256 を記録する（pre-mutation = post-revert =
  `1635fdb38216f3cd9af15fa9bd3be23f0c23aae5ba315903fd1ccf8c158d3511`、
  mutated = `6d465156d4e53372ffae7417037d1de783c60a853a777721d227b49be6659093`）。
  `mp4.rs.before-mutation` は検証済み復元 bytes を保存し、
  mutation diff の再現に使う。revert 後の bytes は fmt-clean で
  変更を受けておらず、post-revert canonical lane がこの bytes を
  そのまま検証した。最終 commit 対象 source の sha256 は
  `tested-source-sha256.txt` に記録する。

post-revert canonical lane は上表のとおり Pass に戻った。

## Production seam と保証範囲

proof harness は production `decode_pcm_bytes` を concrete
`PcmLayout` + concrete data prefix で直接呼び、返り値を独立 oracle
（`assert_pcm_stream_position`・`expected_widened_non_nan_bits` 等の
u128/ビット算術、production 非依存）と照合する。分類器
`pcm_decode_validation` の全域正しさは既存
`mp4_decode_pcm_validation_bounded_exact` が所有し、error/accept
境界の reason text・accept 境界・SampleFormat label は
`mp4-pcm-decode-error` が所有する。本 group は Ok 経路の bounded
shape 列挙における per-position sample bit と SampleFormat label の
写像を所有する。scalar 変換 semantics は既存 scalar/stream-order/
shape-enum proof 群が所有する。

証明範囲は 6 concrete layout（integer width8/16/24/32・float
32/64）× wide shape 群 6 shape（(1,5)(5,1)(1,6)(6,1)(2,3)(3,2)、
channels×frames∈{5,6}、最大 6 sample/decode、integer は 24 byte・
float は WIDTH×6 sample の symbolic storage、alphabet 8 値 byte
domain、signed/big_endian symbolic）のみに限る。
channels×frames>6 の shape（channels≥7・frames≥7・product>6 内部
形状 (2,4)(3,3)(4,2) 等を含む）・任意長 stream・全 byte domain・
symbolic layout field・error 経路 reason text・parser integration
whole-call・multi-chunk materialization・compressed codec
semantics・diagnostics・I/O・allocation・公開 API 全体 no-panic は
証明していない。MP4-PCM-EXTRACT-007 Property overall は引き続き
Required/NotRun である。

## Cost comparison

本 group は post-revert 計 605869 ms / max observed RSS 1609856
KiB。1 proof あたり約 32〜291 秒・約 0.72〜1.54 GiB で、decode
sample 反復（最大 6 sample/shape × 6 shape）と oracle byte 反復
（≤8）が支配的 cost である。`integer_shape_wide_width32` の
1609856 KiB は 4 GiB budget の約 38% で、同 group 内で最も余裕が
薄いが十分な headroom がある。slice20 `mp4-pcm-decode-shape-enum`
post-revert（計 358837 ms・max 568404 KiB）比で時間は約 1.7 倍・
RSS は約 2.8 倍に増えたが、いずれも budget 内に収まる。
`cost-comparison.md` の `current_registry_extension` に 6 member
の未計測枠として記録される（selective 実測を assurance-pack
cost へ合算しない既存規則どおり）。

## Coverage matrix

`build-matrix.mjs` で `coverage-matrix.json` / `coverage-matrix.md` /
`cost-comparison.md` を再生成し、`validate-matrix.mjs` が
`canonical=234 local=215 legacy=19 spike_excluded=12 proptest=14
deterministic=23 properties=30` で PASS した（`build-matrix.log`、
`validate-matrix.log`）。`measure-formal-cost-smoke` も exit 0
（`cost-smoke.log`、print-plan のみで Kani 実行なし）。
MP4-PCM-EXTRACT-007 の `overall_verdict` は
「local proof Pass / Property overall NotRun」のまま。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 の channels×frames>6 の shape
  （channels≥7・frames≥7・product>6 内部形状を含む）・任意長
  stream・alphabet 外 byte domain・symbolic layout field・
  error 経路 reason text・parser integration whole-call:
  NotRun。
- MP4-PCM-EXTRACT-007 error/accept 境界の channels≥4・5 frame
  以上: NotRun（slice22 canary で 600 秒 timeout の infeasible
  実測済み、再挑戦せず）。
- WAV-PCM-CONV-007 overall・symbolic fmt decode_samples 統合:
  NotRun（slice19 で measured-infeasible 確定済み、再挑戦せず）。
- WAV-ROUNDTRIP-010 arbitrary length/symbolic fmt/whole-call:
  NotRun。
- WAV 側の同型 shape 拡張（channels×frames>4）は後続 slice の
  対象として残る。
- MP4-PCM-EXTRACT-007 C6 len65+・任意長 Vec・whole parser
  symbolic: NotRun（RSS 予算超過の実測により証明不能確定済み）。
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
