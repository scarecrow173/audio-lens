# MP4 PCM decode shape enum boundary analysis

Issue #274 slice: `mp4-pcm-decode-shape-enum` group（12 Kani proofs）
で `decode_pcm_bytes` の coverage を bounded channel/frame shape
列挙へ拡張する。`wav-decode-shape-enum`（slice19、PR #430）と同じ
shape grid を MP4 側 seam に適用する。

## 1. slice 選定の経緯

前 slice 候補として MP4 first-PCM-selection の bounded-length
tail-window frontier を len 65..=72 へ延伸する案を検討したが、
`evidence/al274-mp4-pcm-track-inclusion-proof/boundary-analysis.md`
と `docs/specs/formal-verification-boundary.md` が既に記録する実測
（len65 で peak RSS 約 4.81 GiB、len72 で約 5.53 GiB、いずれも
`VERIFICATION:- SUCCESSFUL` だが 4 GiB 予算超過、ledger.json の
`abandoned_frontier_extension` note）により、同一 shape での延伸は
証明不能と確定済みであることを再確認した。`git log` で len65..=72
の harness が commit されていないことも確認し、別 slice へ pivot
した。

coverage matrix の残 Required/NotRun と `unproven_scope` を走査し、
依存の少ない bounded/enumerated で成立する範囲として
MP4-PCM-EXTRACT-007 の `decode_pcm_bytes` seam を選んだ。同 property
の他 seam（first-selection prefix、track inclusion、stream copy、
connection prefix-step）はそれぞれ既に bounded proof を持ち、
`mp4-pcm-decode` group の stream-order proof が唯一
channels×frames=(2,2) の stereo 2 frame に固定されていることが
residual（「monoや3+ channel、1 frameや3+ frame」）の直接原因である。

## 2. 対象 seam

`crates/al-media/src/mp4.rs` の `decode_pcm_bytes(layout, data)`:

1. `pcm_decode_validation(float, bits, channels, data_len)` で
   width 解決 → mid-sample → mid-frame（frame width =
   width×channels）の受理判定
2. `sample_count = data.len() / width` で sample 数を確定し
   `Vec<f64>` を確保
3. `0..sample_count` の順次 decode（`decode_pcm_sample_at` →
   `decode_pcm_integer_sample` / `decode_pcm_f32_sample` /
   `decode_pcm_f64_sample`）で frame-major・channel-minor の
   interleave 順 `sample_index = frame×channels + channel` に対応する
   sample 列を生成
4. `(float, signed, bits)` から `SampleFormat` を導出して返す

既存 proof（`mp4_decode_pcm_*_stream_order_*` 6 件 +
`mp4_decode_pcm_validation_bounded_exact`）は全て
channels=2・frames=2 の単一 shape に固定されている。本 slice は
この seam を **channels×frames の bounded shape 列挙**で閉じる。
layout は width ごとに concrete であり、symbolic なのは data byte
（8 値 alphabet）・signed・big_endian のみ。

## 3. 採用 domain: bounded shape 列挙（layout-major）

shape grid は `wav-decode-shape-enum` と同一: channels{1,2,3,4} ×
frames{1,2,3,4} のうち channels×frames≤4 の 7 shape を 2 群に分割

- le3 群（channels×frames≤3、1 decode あたり最大 3 sample）:
  (1,1) / (1,2) / (2,1) / (1,3) / (3,1)
- eq4 群（channels×frames=4、最大 4 sample）:
  (1,4) / (4,1)

(2,2) は `mp4-pcm-decode` group の stream-order proof 6 件が既に
所有するため本 group では除外する。

上限 channels×frames≤4 の根拠: 最大 sample width=8 byte（f64）の
ため data_len=channels×frames×width≤32 byte が必要であり、
float proof は既存 `[[u8; WIDTH]; 4]` storage（flatten 32 byte）、
integer proof は `symbolic_pcm_stream_storage`（16 byte、
width≤4 で eq4 がちょうど 16 byte）に収まる範囲がこの grid である。
channels×frames>4 の shape（例: 2ch×3frame、3ch×2frame、
3ch×3frame）は f64 layout で 32 byte を超えるため本 slice の
residual とする。

layout-major 構造（1 proof = 1 width × shape 群、shape を proof 内で
直列 decode）は `wav-decode-shape-enum` の RSS 実測で採用が確定し
た形態であり、shape-major（1 proof が全 layout を直列）は同実測で
4 GiB 予算超過が確認済みのため最初から採用しない。

## 4. proof 一覧（12 harness）

| proof | domain | 期待 |
| --- | --- | --- |
| `mp4_decode_pcm_integer_shape_{le3,eq4}_width{8,16,24,32}_bounded_exact` | 1 integer width × shape 群 | Ok、per-sample oracle |
| `mp4_decode_pcm_float_shape_{le3,eq4}_width{32,64}_bounded_exact` | 1 float width × shape 群 | Ok、per-sample oracle（NaN は分類のみ） |

unwind: shape proof は 12（最大 loop は shape 反復 5・decode 内
sample 反復 4・oracle byte 反復 8 の中で shape 反復が上限。
既存 stream-order proof の unwind(5)/(9) に shape 反復を加えた
margin）。

## 5. oracle

- `verify_pcm_integer_stream_order_shapes::<WIDTH>(shapes)`:
  `PCM_STREAM_SHAPE_LE3`/`PCM_STREAM_SHAPE_EQ4` の (channels,
  frames) を回し、各 iteration で concrete width から
  `PcmLayout{float:false, signed, big_endian（両者 symbolic）,
  bits: WIDTH×8, channels, sample_rate:48000}` を構成して
  `decode_pcm_bytes(&layout, &storage[..channels×frames×WIDTH])`
  を呼ぶ。`samples.len()=channels×frames`、返り値の
  `SampleFormat` が width/sign 契約（8bit は signed で
  PcmU8/PcmS8 を区別、16bit 以上は常に signed label）と一致
  すること、`expected_pcm_stream_sample::<WIDTH>`（内部は独立
  oracle `expected_pcm_integer_sample` の u128 算術）で sample
  ごとの期待 f64 を計算し `samples[frame×channels+channel]`
  と照合。
- `verify_pcm_float_stream_order_shapes::<WIDTH>(storage, format,
  expected_non_nan_bits, shapes)`: 同じ shape 反復で float layout
  （signed=true 固定、big_endian symbolic）を構成し、
  `expected_float_wire_bits` + `expected_widened_non_nan_bits`
  系の独立 oracle で照合。f32 NaN は payload/sign residual を許容し
  NaN class のみ断言（既存 float stream-order proof と同じ境界）。

error 経路（UnsupportedWidth/MidSample/MidFrame の
`MediaError::malformed` reason text）は `mp4_decode_pcm_validation_
bounded_exact` が受理判定の全域を所有し、reason text は native test
（`pcm_decode_layout` 系、`assert_eq!(reason, "PCM sample data ends
mid-sample")` 等）が所有するため本 group の対象外とする。
UnsupportedWidth は production が `format!` で reason を構築する
ため、`wav-decode-shape-enum` で実測済みの solver budget 問題を
踏む可能性があり、安易に proof 化しない。

## 6. mutation 検証（実測済み）

semantic mutation として、production `decode_pcm_integer_sample` の
endian dispatch を反転した（`if big_endian` → `if !big_endian`、
`mutation-endian-dispatch-swap.diff`）。wire byte の位置対応を直接
反転させる composition-layer mutation であり、診断的 mutation では
ない。

実測結果（`kani-mutation/verdict.json`、exit 1、lane verdict `fail`）:

- `mp4_decode_pcm_integer_shape_{le3,eq4}_width{16,24,32}` の
  6 proof が `VERIFICATION:- FAILED`（assertion failed:
  per-position sample oracle 照合）。`big_endian` が symbolic なため
  両 endian 領域で wire byte 順が逆転し反例が存在する。
- `mp4_decode_pcm_integer_shape_{le3,eq4}_width8` の 2 proof は
  Pass のまま。width=1 byte の sample は byte 順を持たず、endian
  dispatch が値に影響しないため検出対象外である（oracle と
  production が一致するのが正しい）。
- float proof 4 件は `decode_pcm_f32/f64_sample` の別 dispatch を
  使うため影響を受けず Pass のまま。

byte-for-byte revert 後（`revert-check.txt`、pre-mutation =
post-revert sha256、`cmp` exit 0）に post-revert canonical lane で
12/12 Pass を再確認した。scalar conversion proof
（`mp4_decode_pcm_integer_sample_*_exact`）は helper を直接呼ぶため
本 mutation の対象経路を共有するが、shape-enum proof が
`decode_pcm_bytes` 合成 seam（validation→sample_count→順次 decode→
SampleFormat 導出）を所有する根拠である。

## 7. residual（正直な境界）

- channels×frames>4 の shape、channels≥5、frames≥5
  （f64 layout で 32 byte storage を超える領域）
- symbolic fmt/layout field、symbolic/arbitrary-length data、
  全 256 値 byte domain（alphabet 8 値に限定）
- decode_pcm_bytes の error 経路 reason text の形式検証
  （validation 判定は `mp4_decode_pcm_validation_bounded_exact` が
  所有、reason text は native test が所有。UnsupportedWidth の
  format! 構築は solver budget リスクのため未着手）
- parser integration whole-call、multi-chunk materialization、
  sample table/payload extraction の任意長接続、compressed codec
  semantics、diagnostics/I/O/allocation、公開 API 全体 no-panic

MP4-PCM-EXTRACT-007 の overall verdict は local Pass / overall
NotRun のまま（任意長 production connection は別 slice の領域）。
