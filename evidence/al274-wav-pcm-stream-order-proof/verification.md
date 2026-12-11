# 検証結果: WAV decode_samples stream-order proofs

基点は `09e3b087`（作業開始時の `origin/main`、PR #422 merge 後）。検証対象 SHA は
implementation/proof commit（`test(formal)` commit）であり、evidence commit は
logs・audit metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR head は push 後に
PR 本文へ記録する（commit は自身の commit id を含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定した。slice 選定の経緯として、
MP4-PCM-EXTRACT-007 C6 の bounded-length tail-window frontier が prefix 長 0..=64 で
打ち止め（len 65..=72 の singleton-len 延伸は canary/diagnostic で RSS 約
4.81〜5.53 GiB を実測し 4 GiB 予算超過、証明不能と確定）であることを確認し、
C6 以外の残 Required/NotRun から WAV-PCM-CONV-007 の production
`decode_samples` stream-order 合成を対象に切り替えた。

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
| `mise exec -- prek run --all-files` | 0 | Pass（初回は biome が複数 file を整形修正し exit 1、修正後の再実行で Pass） |

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL
mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更して
いない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag
はなく、新規 proof には `#[kani::unwind(10)]`（float32 のみ oracle の f32→f64
widening bit loop のため `#[kani::unwind(24)]`）、loop bound、`kani::assume`、
fmt/alloc/IO stub がない。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=wav-pcm-stream-order AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-pcm-stream-order-proof/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary（pre-mutation） | pass | 6 proofs 全件 | 計 122002 ms | max 636196 KiB |
| mutation | fail（期待どおり） | width16 のみ FAILED、他 5 Pass | 計 120949 ms | max 635536 KiB |
| post-revert canonical | pass | 6 proofs 全件 | 計 119486 ms | max 635888 KiB |

post-revert canonical lane の verdict は `kani-post-revert/verdict.json`、
raw log は `kani-post-revert/kani-*.txt` に各 `VERIFICATION:- SUCCESSFUL` がある。
設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす（最遅は float32 の 21783 ms、
最大 RSS は float32 の 635888 KiB）。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `decode_samples` の s16 dispatch byte order を
`[raw[0], raw[1]]` から `[raw[1], raw[0]]` へ変更した
（`mutation-byte-order-swap.diff`）。wire byte の位置対応を直接反転させる
composition-layer mutation であり、診断的 mutation ではない。

- mutation lane: exit 1、lane verdict `fail`。
- `wav_decode_samples_stream_order_width16_bounded_exact`: `VERIFICATION:- FAILED`、
  `Failed Checks: assertion failed: samples[i].to_bits() == bits`。
  他 5 layout は dispatch arm が無変更のため Pass のまま。
- mutation raw log: `kani-mutation/`。
- 復元: pre-mutation backup から byte-for-byte 復元し、`revert-check.txt` が
  pre-mutation/post-revert の wav.rs sha256 一致
  （`69bed0ecae5eb7b34f9c3f5d3f6fdee1b6bba0c411eae3cc83522b154a4bcf30`）を記録する。
  `wav.rs.before-mutation` は検証済み復元 bytes を保存し、mutation diff の
  再現に使う。

scalar conversion proof（`wav_pcm_integer_sample_width16_exact` 等）は
`decode_wav_pcm_s16_sample` helper を直接呼ぶため、`decode_samples` の dispatch
配列順を入れ替える本 mutation を検出できない。stream-order proof が合成 seam を
所有する根拠である。

post-revert canonical lane は上表のとおり Pass に戻った。

## Production seam と保証範囲

proof harness は production `decode_samples` を `FmtChunk` + data bytes で直接呼び、
返り値の `samples[i]` を独立 oracle（既存 scalar proof と同じ bit-level oracle）と
照合する。proof-only implementation で本物の判定を迂回していない。oracle が
production helper を再利用する場合でも、検査対象は `decode_samples` の
chunks_exact loop・width/format_tag dispatch・`sample_format`/`codec` 名・
mid-frame 拒否という合成層であり、per-sample 変換 semantics は scalar proof 群が
所有する。

証明範囲は固定 stereo（channels=2）2 frame（4 samples）の 6 layout
（u8/s16/s24/s32/f32/f64 PCM）における、最大 32 byte の 8 値 alphabet byte domain
の stream-order 合成に限る。任意 channel/frame 数・任意長 stream への一般化、
data byte 全 256 値 domain、fmt field の symbolic 化・不正 layout、chunk
scan/parser integration whole-call、writer encode/round-trip、diagnostics、
I/O、allocation、公開 API 全体 no-panic は証明していない。WAV-PCM-CONV-007
Property overall は引き続き Required/NotRun である。

## Cost comparison

本 group は canary 計 122002 ms / max observed RSS 636196 KiB、post-revert 計
119486 ms / 635888 KiB。1 proof あたり約 18〜22 秒・約 620 MiB で、scalar
conversion proof 群や track-inclusion proof（約 27〜30 秒・約 1.15 GiB）より
軽い cost である。bounded tail-window 系（len 64 で約 2.91 GB）とは input domain
が異なるため直接の速度比は計算しない。

## Coverage matrix

`build-matrix.mjs` で `coverage-matrix.json` / `coverage-matrix.md` /
`cost-comparison.md` を再生成し、`validate-matrix.mjs` が
`canonical=185 local=166 legacy=19 spike_excluded=12 proptest=14
deterministic=23 properties=30` で PASS した（`build-matrix.log`、
`validate-matrix.log`）。`measure-formal-cost-smoke` も exit 0
（`cost-smoke.log`、print-plan のみで Kani 実行なし）。

Judge nit 修正として、`evidence/al274-kani-coverage-matrix/README.md` と
boundary spec の len 65..=72 RSS 表記を KiB→GiB 誤換算の `5.04〜5.80 GiB` から
実値 `約 4.81〜5.53 GiB` へ修正し、`evidence/al274-mp4-pcm-track-inclusion-proof/verification.md`
の同表記も揃えた（merge 済み PR #422 本文は対象外）。

## NotRun / Unsupported / NotApplicable

- WAV-PCM-CONV-007 の任意 channel/frame 数・任意長 stream・alphabet 外 byte
  domain・fmt symbolic・parser integration whole-call: NotRun。
- MP4-PCM-EXTRACT-007 C6 len 65+・任意長 Vec・whole parser symbolic: NotRun
  （RSS 予算超過の実測により今回も実装せず）。
- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この slice の
  必須検証ではない。
- controlled assurance-pack の現行 member 集合に対する再測定: NotRun
  （`cost_matrix.current_registry_extension` の規則どおり、selective 実測を合算しない）。
- branch CI: NotApplicable/NotRun。merge 後の main SHA に対する CI 証拠は
  Coordinator が確認する。
- 統合 CI: NotRun。
- GUI/hardware/audio-device gate: NotApplicable。
- `/usr/bin/time -v`: WSL Ubuntu で利用可能であり、全 Kani proof で max RSS を
  測定した。
