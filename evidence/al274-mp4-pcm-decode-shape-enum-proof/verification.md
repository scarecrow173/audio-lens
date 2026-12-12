# 検証結果: MP4 decode_pcm_bytes shape enum proofs

基点は `origin/main`（作業開始時、PR #430 merge 後、HEAD
`27f9ea085bd19d7c65f11998664c67a1a45b9481`）。検証対象 SHA は
implementation/proof commit（`test(formal)` commit）であり、evidence commit は
logs・audit metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR head は push 後に
PR 本文へ記録する（commit は自身の commit id を含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定した。slice 選定の経緯として、
MP4-PCM-EXTRACT-007 C6 の bounded-length tail-window frontier が prefix 長
0..=64 で打ち止め（len 65..=72 の延伸は `evidence/al274-mp4-pcm-track-inclusion-proof/
boundary-analysis.md` と commit `2898945c` が記録する実測 RSS 約 4.81〜5.53 GiB
で 4 GiB 予算超過、証明不能と確定済み）であることを再確認し、本 slice 開始時に
一度実装した len65..=72 延伸を全て revert した上で、C6 以外の残
Required/NotRun から `mp4-pcm-decode` group が所有する stereo 2 frame 単一
shape の `decode_pcm_bytes` seam を対象に切り替えた。`wav-decode-shape-enum`
（slice19、PR #430）と同じ channels×frames≤4 shape grid を MP4 側へ適用する
`mp4-pcm-decode-shape-enum` group 12 proof を追加した。

設計は WAV 側の実測知見をそのまま適用した。shape-major（1 proof が全 layout を
直列 decode）は `wav-decode-shape-enum` で peak RSS 約 8.4 GiB と 4 GiB 予算を
超過済みのため最初から採用せず、layout-major（1 proof = 1 width × shape 群、
shape を proof 内で直列 decode）を採用した。MP4 には WAV の fmt-validation 層が
なく `PcmLayout` は proof ごとに concrete であり、symbolic なのは data byte
（8 値 alphabet `PCM_STREAM_BYTE_ALPHABET`）と signed/big_endian flag のみで
あるため、WAV で問題になった `is_multiple_of(block_align)` の symbolic 除数や
`into_media_error` の format! 構築は本 seam に存在しない。integer proof は
`symbolic_pcm_stream_storage`（16 byte、width≤4 で eq4 がちょうど収まる）、
float proof は `symbolic_float_wire32/64`（WIDTH×4 byte storage）を使う。

レビュー指摘を受け、integer shape proof にも返り値 `SampleFormat` の
width/sign 契約 assertion を追加した（8bit は signed で PcmU8/PcmS8 を
区別、16bit 以降は常に signed label）。本書の lane 実測値は assertion
追加後の最終 proof code に対する再実行結果である。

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
はなく、新規 proof には `#[kani::unwind(12)]`（shape 反復 5・decode 内 sample
反復 4・oracle byte 反復 8 の中で shape 反復が上限。既存 stream-order proof の
unwind(5)/(9) に shape 反復を加えた margin）、loop bound、`kani::assume`、
fmt/alloc/IO stub がない。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-decode-shape-enum AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-decode-shape-enum-proof/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary（pre-mutation） | pass | 12 proofs 全件 | 計 347767 ms | max 569144 KiB |
| mutation | fail（期待どおり） | integer width16/24/32 の le3/eq4 の 6 件 FAILED、他 6 Pass | 計 247268 ms | max 556192 KiB |
| post-revert canonical | pass | 12 proofs 全件 | 計 358837 ms | max 568404 KiB |

post-revert canonical lane の verdict は `kani-post-revert/verdict.json`、
raw log は `kani-post-revert/kani-*.txt` に各 `VERIFICATION:- SUCCESSFUL` が
ある。設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす（最遅は
`integer_shape_le3_width24` の 54523 ms、最大 RSS は同 proof 群の
568404 KiB ≈ 0.54 GiB）。個別 proof の peak RSS は約 539〜555 MiB で、
既存 `mp4-pcm-decode` stream-order proof（約 0.5 GiB）と同程度の cost に
収まった。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `decode_pcm_integer_sample` の endian
dispatch を反転した（`if big_endian` → `if !big_endian`、
`mutation-endian-dispatch-swap.diff`）。wire byte の位置対応を直接反転させる
composition-layer mutation であり、診断的 mutation ではない。

- mutation lane: exit 1、lane verdict `fail`（6 verified / 6 failed）。
- `mp4_decode_pcm_integer_shape_{le3,eq4}_width{16,24,32}` の 6 proof:
  `VERIFICATION:- FAILED`、per-position sample oracle 照合の assertion
  failure。`big_endian` が symbolic なため両 endian 領域で wire byte 順が
  逆転し反例が存在する。
- `mp4_decode_pcm_integer_shape_{le3,eq4}_width8` の 2 proof は Pass の
  まま。width=1 byte の sample は byte 順を持たず endian dispatch が値に
  影響しないため、検出対象外である（oracle と production が一致するのが
  正しい）。
- float proof 4 件は `decode_pcm_f32/f64_sample` の別 dispatch を使うため
  影響を受けず Pass のまま。
- mutation raw log: `kani-mutation/`。
- 復元: pre-mutation backup から byte-for-byte 復元し、`revert-check.txt`
  が pre-mutation/mutated/post-revert の mp4.rs sha256 を記録する
  （pre-mutation = post-revert =
  `3eac61fb768809b178968d809e07d94752e69ca68e6d976364a4476f0d880bb2`、
  mutated = `469388d16a5e33f523d43368366581c9401edffe6b235381cc599eb9815ae788`）。
  `mp4.rs.before-mutation` は検証済み復元 bytes を保存し、mutation diff の
  再現に使う。

scalar conversion proof（`mp4_decode_pcm_integer_sample_*_exact`）は
`decode_pcm_integer_sample` helper を直接呼ぶため本 mutation の対象経路を
共有するが、shape-enum proof が `decode_pcm_bytes` の合成 seam
（`pcm_decode_validation`→`sample_count` 確定→`0..sample_count` 順次
decode→`SampleFormat` 導出）を所有する根拠である。

post-revert canonical lane は上表のとおり Pass に戻った。

## Production seam と保証範囲

proof harness は production `decode_pcm_bytes` を concrete `PcmLayout` +
data bytes で直接呼び、返り値の `samples` と `SampleFormat` を独立
oracle と照合する（integer は width/sign 契約の format label、float は
format label と NaN 分類を含む）。proof-only implementation で本物の
判定を迂回していない。oracle は
`expected_pcm_integer_sample`（u128 算術）・`expected_float_wire_bits` /
`expected_widened_non_nan_bits` の独立実装であり、production helper を
再利用しない。検査対象は `decode_pcm_bytes` の validation→sample_count→
per-position decode→`SampleFormat` 導出という合成層であり、per-sample
変換 semantics は既存 scalar proof 群が所有する。

証明範囲は 6 width（integer 8/16/24/32・float 32/64）× bounded shape grid
（channels{1,2,3,4}×frames{1,2,3,4} のうち channels×frames≤4、(2,2) を
除く 7 shape を le3/eq4 の 2 群に分割）の concrete layout における、
最大 32 byte の 8 値 alphabet byte domain の shape 合成に限る。
channels×frames>4 の shape、channels≥5、frames≥5、任意長 stream、
symbolic layout field、data byte 全 256 値 domain、decode_pcm_bytes の
error 経路 reason text 形式検証（UnsupportedWidth の format! 構築は
solver budget リスク。受理判定は `mp4_decode_pcm_validation_bounded_exact`、
reason text は native test が所有）、parser integration whole-call、
multi-chunk materialization、compressed codec semantics、diagnostics、
I/O、allocation、公開 API 全体 no-panic は証明していない。
MP4-PCM-EXTRACT-007 Property overall は引き続き Required/NotRun である。

## Cost comparison

本 group は canary 計 347767 ms / max observed RSS 569144 KiB、
post-revert 計 358837 ms / 568404 KiB。1 proof あたり約 17〜55 秒・
約 0.53〜0.54 GiB で、既存 `mp4-pcm-decode` stream-order proof
（約 13〜21 秒・約 0.5 GiB）と同程度の cost である。`wav-decode-shape-enum`
（約 19〜58 秒・約 0.63〜0.73 GiB）よりやや軽い。bounded tail-window 系
（len 64 で約 2.91 GB）とは input domain が異なるため直接の速度比は
計算しない。

## Coverage matrix

`build-matrix.mjs` で `coverage-matrix.json` / `coverage-matrix.md` /
`cost-comparison.md` を再生成し、`validate-matrix.mjs` が
`canonical=222 local=203 legacy=19 spike_excluded=12 proptest=14
deterministic=23 properties=30` で PASS した（`build-matrix.log`、
`validate-matrix.log`）。`measure-formal-cost-smoke` も exit 0
（`cost-smoke.log`、print-plan のみで Kani 実行なし）。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 の channels×frames>4 の shape・channels≥5・
  frames≥5・任意長 stream・alphabet 外 byte domain・symbolic layout
  field・error 経路 reason text・parser integration whole-call:
  NotRun。
- MP4-PCM-EXTRACT-007 C6 len 65+・任意長 Vec・whole parser symbolic:
  NotRun（RSS 予算超過の実測により今回も実装せず）。
- WAV-PCM-CONV-007 overall・symbolic fmt decode_samples 統合:
  NotRun（slice19 で measured-infeasible 確定済み、再挑戦せず）。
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
