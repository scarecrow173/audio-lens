# 検証結果: WAV decode_samples shape enum proofs

基点は `origin/main`（作業開始時、PR #427 merge 後）。検証対象 SHA は
implementation/proof commit（`test(formal)` commit）であり、evidence commit は
logs・audit metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR head は push 後に
PR 本文へ記録する（commit は自身の commit id を含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定した。slice 選定の経緯として、
MP4-PCM-EXTRACT-007 C6 の bounded-length tail-window frontier が prefix 長
0..=64 で打ち止め（len 65..=72 の singleton-len 延伸は RSS 約 4.81〜5.53 GiB を
実測し 4 GiB 予算超過、証明不能と確定）であることを確認し、C6 以外の残
Required/NotRun から WAV-PCM-CONV-007 の production `decode_samples`
channel/frame shape 統合を対象に切り替えた。

設計は 3 段階で収束した。第 1 形態は symbolic fmt field を持つ
`decode_samples` 全域化を狙ったが、5 構成（全 symbolic 2 proof、per-layout
8 proof、data length concrete pin、bitwuzla solver、`kani::assume` 整合
guard）全てが 600 秒（最後の 2 件は 300 秒 cap）budget 内に完走せず、
`is_multiple_of(block_align)` の symbolic 除数が根本原因と特定して断念した。
第 2 形態は fmt を全て concrete に pin した shape-major 8 proof だったが、
canary/post-revert とも全 proof が `VERIFICATION:- SUCCESSFUL` を返す一方、
channels×frames=4 の shape で peak RSS 約 8.4 GiB、channels×frames=2 で
約 5.5 GiB と Required local proof の 4 GiB 予算を超過したため採用せず、
第 3 形態の layout-major 13 proof（6 supported layout × shape 群
{le3, eq4} + fault）へ再転換した。shape-major 形態の生ログは
`attempts/shape-major-8proof/` に保存する。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2 で実行した。生ログは
`normal-verification.log` に集約した。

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

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は
Windows 側 `mise run test-formal-kani` が WSL mirror 内で実行する。
`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag
はなく、新規 proof には `#[kani::unwind(24)]`（f32 widen oracle の bit loop
のため。fault proof のみ `#[kani::unwind(32)]` で mid-frame reason の
memcmp 25 byte をカバー）、loop bound、`kani::assume`、fmt/alloc/IO stub
がない。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=wav-decode-shape-enum AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-decode-shape-enum-proof/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary（pre-mutation） | pass | 13 proofs 全件 | 計 358733 ms | max 765828 KiB |
| mutation | fail（期待どおり） | width16 の le3/eq4 のみ FAILED、他 11 Pass | 計 400755 ms | max 766760 KiB |
| post-revert canonical | pass | 13 proofs 全件 | 計 438642 ms | max 764776 KiB |

post-revert canonical lane の verdict は `kani-post-revert/verdict.json`、
raw log は `kani-post-revert/kani-*.txt` に各 `VERIFICATION:- SUCCESSFUL` が
ある。設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす（最遅は
`width8_eq4` の 58338 ms、最大 RSS は fault の 764776 KiB ≈ 0.73 GiB）。
shape proof 個別の peak RSS は約 663〜700 MiB で、stream-order proof
（約 620 MiB）と同程度の cost に収まった。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `decode_samples` の s16 dispatch byte
order を `[raw[0], raw[1]]` から `[raw[1], raw[0]]` へ変更した
（`mutation-byte-order-swap.diff`）。wire byte の位置対応を直接反転させる
composition-layer mutation であり、診断的 mutation ではない。

- mutation lane: exit 1、lane verdict `fail`。
- `wav_decode_samples_shape_width16_le3_bounded_exact` と
  `wav_decode_samples_shape_width16_eq4_bounded_exact`:
  `VERIFICATION:- FAILED`、
  `Failed Checks: assertion failed: samples[i].to_bits() == bits`。
  他 11 proof は dispatch arm が無変更のため Pass のまま。
- mutation raw log: `kani-mutation/`。
- 復元: pre-mutation backup から byte-for-byte 復元し、`revert-check.txt`
  が pre-mutation/mutated/post-revert の wav.rs sha256 を記録する
  （pre-mutation = post-revert =
  `a8f2917c87c1bb196be4895b4e1daceaca55d19e36b91c936019abc25e613a44`、
  mutated = `cdf606ff5409ed863e6ea956b759654e3ebbe19d626f32fb3395b5634d95ed0b`）。
  `wav.rs.before-mutation` は検証済み復元 bytes を保存し、mutation diff の
  再現に使う。

scalar conversion proof（`wav_pcm_integer_sample_width16_exact` 等）は
`decode_wav_pcm_s16_sample` helper を直接呼ぶため、`decode_samples` の
dispatch 配列順を入れ替える本 mutation を検出できない。shape-enum proof が
合成 seam を所有する根拠である。

post-revert canonical lane は上表のとおり Pass に戻った。

## Production seam と保証範囲

proof harness は production `decode_samples` を `FmtChunk` + data bytes で
直接呼び、返り値の `samples[i]` を独立 oracle（既存 scalar proof と同じ
bit-level oracle）と照合する。proof-only implementation で本物の判定を
迂回していない。oracle が production helper を再利用する場合でも、検査対象は
`decode_samples` の sample_layout→`is_multiple_of(block_align)`→
`chunks_exact` loop・width/format_tag dispatch・`sample_format`/`codec` 名・
mid-frame 拒否という合成層であり、per-sample 変換 semantics は scalar proof
群が所有する。

証明範囲は 6 supported layout × bounded shape grid
（channels{1,2,3,4}×frames{1,2,3,4} のうち channels×frames≤4、
(2,2) を除く 7 shape を le3/eq4 の 2 群に分割）の concrete fmt における、
最大 32 byte の 8 値 alphabet byte domain の shape 合成に限る。fmt field
（format_tag/bits_per_sample/channels/sample_rate/block_align/byte_rate）は
全て concrete であり symbolic ではない。任意 channel/frame 数・任意長
stream への一般化、data byte 全 256 値 domain、fmt field の symbolic 化・
不正 layout、unsupported fmt の decode_samples 統合拒否、chunk
scan/parser integration whole-call、writer encode/round-trip、
diagnostics、I/O、allocation、公開 API 全体 no-panic は証明していない。
WAV-PCM-CONV-007 Property overall は引き続き Required/NotRun である。

## Cost comparison

本 group は canary 計 358733 ms / max observed RSS 765828 KiB、
post-revert 計 438642 ms / 764776 KiB。1 proof あたり約 19〜58 秒・
約 0.63〜0.73 GiB で、scalar conversion proof 群や track-inclusion proof
（約 27〜30 秒・約 1.15 GiB）、stream-order proof（約 18〜22 秒・約
0.62 GiB）と同程度の cost である。bounded tail-window 系（len 64 で
約 2.91 GB）とは input domain が異なるため直接の速度比は計算しない。
shape-major 形態（不採用）の実測は channels×frames=4 で約 8.4 GiB・
channels×frames=2 で約 5.5 GiB であり、layout-major 分割が 4 GiB 予算へ
収める決め手となった。

## Coverage matrix

`build-matrix.mjs` で `coverage-matrix.json` / `coverage-matrix.md` /
`cost-comparison.md` を再生成し、`validate-matrix.mjs` が
`canonical=210 local=191 legacy=19 spike_excluded=12 proptest=14
deterministic=23 properties=30` で PASS した（`build-matrix.log`、
`validate-matrix.log`）。`measure-formal-cost-smoke` も exit 0
（`cost-smoke.log`、print-plan のみで Kani 実行なし）。

## NotRun / Unsupported / NotApplicable

- WAV-PCM-CONV-007 の任意 channel/frame 数（channels×frames>4 の shape、
  channels≥5、frames≥5）・任意長 stream・alphabet 外 byte domain・
  fmt symbolic・unsupported fmt の decode_samples 統合拒否・parser
  integration whole-call: NotRun。
- MP4-PCM-EXTRACT-007 C6 len 65+・任意長 Vec・whole parser symbolic:
  NotRun（RSS 予算超過の実測により今回も実装せず）。
- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この
  slice の必須検証ではない。
- controlled assurance-pack の現行 member 集合に対する再測定: NotRun
  （`cost_matrix.current_registry_extension` の規則どおり、selective 実測を
  合算しない）。
- branch CI: NotApplicable/NotRun。merge 後の main SHA に対する CI 証拠は
  Coordinator が確認する。
- 統合 CI: NotRun。
- GUI/hardware/audio-device gate: NotApplicable。
- `/usr/bin/time -v`: WSL Ubuntu で利用可能であり、全 Kani proof で max
  RSS を測定した。
