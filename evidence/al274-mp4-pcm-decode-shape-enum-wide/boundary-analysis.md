# MP4 PCM decode shape enum wide domain boundary analysis

Issue #274 slice: `mp4-pcm-decode-shape-enum-wide` group（6 Kani
proofs）で `decode_pcm_bytes` の bounded channel/frame shape 列挙を
`channels×frames≤4` grid から `channels×frames≤6` grid へ拡張する。
slice20（`evidence/al274-mp4-pcm-decode-shape-enum-proof/`、PR
#431）が residual として明示した「channels×frames>4 の shape・
channels≥5・frames≥5」を対象にする。error/accept 境界の
channels≥4・5 frame 以上は slice22
（`evidence/al274-mp4-pcm-decode-error-wide/`）が canary で
budget 超過を実測済みのため本 slice の対象にしない（§5）。

## 1. slice 選定の経緯

coverage matrix の残 Required/NotRun を走査した。MP4-PCM-EXTRACT-007
の残件のうち bounded/enumerated で成立するのは shape enum の
product>4 領域だけである。根拠:

- `mp4-pcm-decode-shape-enum`（12 proof）の post-revert 実測は
  計 358837 ms・max RSS 568404 KiB で、4 GiB budget に対して
  約 13% の余裕がある。同じ proof 形状のまま shape 数を増やす
  拡張は cost 的に最も成立しやすい残件である。
- 対照的に `mp4-pcm-decode-error`（6 proof）は post-revert 計
  1686665 ms・max RSS 4037336 KiB（budget の約 96%）であり、
  channels≥4・5 frame 以上への拡張は slice22 の canary が
  600 秒 timeout で infeasible を実測済みである。
- 任意長/大容量 stream・multi-chunk materialization・parser
  integration whole-call・compressed codec semantics・
  diagnostics/I/O/allocation・公開 API 全体 no-panic は設計境界外
  または Deferred。
- UnsupportedWidth の `format!` reason text は
  `wav-decode-shape-enum` で実測済みの solver budget 問題があり、
  symbolic layout field（bits/channels の symbolic 化）は width
  dispatch が runtime 値になるため同様に大 domain リスクがある。
  受理判定 classifier の全域は既存
  `mp4_decode_pcm_validation_bounded_exact` が所有する。
- data byte の全 256 値 domain は scalar proof（全 bit pattern）
  と alphabet stream-order/shape proof の組合せで実質的に補完
  されており、position 対応の残差は小さい。shape 網羅の方が
  宣言済み residual として優先度が高い。
- WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 の残件（symbolic fmt・
  channels×frames>4・任意長・f64 2 frame domain・whole-call）
  は同型の shape 拡張が可能だが、1 slice 1 seam の既存粒度
  （#430 WAV / #431 MP4 が別 slice）に倣い MP4 側を先に閉じる。
  WAV 側は後続 slice の対象とする。

## 2. 対象 seam（slice20 と同一）

`crates/al-media/src/mp4.rs` の `decode_pcm_bytes(layout, data)`
（production、proof-only 置換なし）:

1. `pcm_decode_validation(float, bits, channels, data_len)` で
   width 解決 → mid-sample → mid-frame（frame width =
   width×channels）の受理判定
2. `sample_count = data.len() / width` で sample 数を確定し
   `Vec<f64>` を確保
3. `0..sample_count` の順次 decode で wire 順の sample 列を生成
4. `(float, signed, bits)` から `SampleFormat` を導出して返す

本 slice が所有するのは Ok 経路の bounded shape 列挙である。
error 経路（MidSample/MidFrame/UnsupportedWidth の `MediaError`
写像）は `mp4-pcm-decode-error` group と native test が所有し、
受理判定 classifier の全域は `mp4_decode_pcm_validation_
bounded_exact` が所有する。本 group は production
`decode_pcm_bytes` を直接呼び、独立 oracle と照合する
（oracle 契約は #431/#432 で確立済み）。

## 3. 採用 domain: bounded shape 列挙 wide 群（layout-major）

既存 grid は channels{1,2,3,4}×frames{1,2,3,4} のうち
channels×frames≤4 の 8 shape をカバーする（le3 群 5 shape +
eq4 群 2 shape + (2,2) は `mp4-pcm-decode` stream-order が所有）。
本 slice は product 5..=6 の 6 shape を新群 `wide` として追加する:

- wide 群（channels×frames ∈ {5,6}、1 decode あたり最大 6
  sample）: (1,5) / (5,1) / (1,6) / (6,1) / (2,3) / (3,2)

この 6 shape と既存 8 shape の合併は、channels≤6・frames≤6・
channels×frames≤6 を満たす全 14 (channels,frames) 組を網羅する
（product≤6 の格子が完結する）。channels≥7 または frames≥7 は
product≥7 を要求するため residual に残る。product>6 の内部形状
（例: (2,4)=8・(3,3)=9・(4,2)=8）は channels≤6・frames≤6 の
範囲内でも未証明のままである。

storage 制約: integer proof は width≤4 byte のため最大
data_len=4×6=24 byte、float proof は width≤8 byte のため最大
data_len=8×6=48 byte が必要である。既存の
`symbolic_pcm_stream_storage`（16 byte）と float の
`[[u8; WIDTH]; 4]` storage では不足するため、wide 専用の
`symbolic_pcm_stream_storage_wide`（24 byte）と const generic
`SAMPLES` 化した float storage（6 sample）を追加する。既存 proof
の storage・domain・unwind は一切変更しない（既存 proof の
symbolic 入力を増やすと記録済み cost が変わるため）。

layout-major 構造（1 proof = 1 width × wide shape 群、shape を
proof 内で直列 decode）は slice20 と同一であり、shape-major は
`wav-decode-shape-enum` の RSS 実測で 4 GiB 予算超過が確認済みの
ため採用しない。

## 4. proof 一覧（6 harness、新規 group
`mp4-pcm-decode-shape-enum-wide`）

| proof | domain | 期待 |
| --- | --- | --- |
| `mp4_decode_pcm_integer_shape_wide_width{8,16,24,32}_bounded_exact` | 1 integer width × wide 6 shape | Ok、per-sample oracle、SampleFormat label |
| `mp4_decode_pcm_float_shape_wide_width{32,64}_bounded_exact` | 1 float width × wide 6 shape | Ok、per-sample oracle（NaN は分類のみ）、SampleFormat label |

各 proof は既存の `verify_pcm_integer_stream_order_shapes` /
`verify_pcm_float_stream_order_shapes` を storage/sample 数だけ
変えて再利用し、oracle ロジックは既存 shape proof と同一経路を
共有する（独立 oracle `expected_pcm_integer_sample` /
`expected_float_wire_bits` / `expected_widened_non_nan_bits` の
u128/ビット算術は production 非依存）。

unwind は proof ごとに 12 を維持する。支配的 loop は shape 反復
6・decode 内 sample 反復 ≤6・oracle byte 反復 ≤8 で、いずれも
12 未満。canary で unwinding assertion の非発火を実測して確定
する。

## 5. cost 見積もりと計測計画

slice20 post-revert 実測: 12 proof 合計 358837 ms・max RSS
568404 KiB（最遅 `integer_shape_le3_width24` 54523 ms）。wide 群は
1 proof あたりの decode sample 数が最大 34（6 shape の product
合計）で le3 群の 11・eq4 群の 8 より多いが、proof あたりの
symbolic 量は alphabet selector byte 数に比例し、integer は
16→24 byte・float64 は 32→48 byte に留まる。error group の
30 byte reason memcmp（unwind 48・RSS 3.85 GiB）を持たないため、
shape 群のコスト構造とは別系統である。

計測計画: まず最重量 2 proof（`integer_shape_wide_width32`・
`float_shape_wide_width64`）を `AL_KANI_HARNESSES` subset で
canary 実行し、RSS/時間を実測する。4 GiB budget・600 秒
per-harness budget を超える場合は domain を縮小（例: product
5..=6 の部分集合）して再 canary し、実測値を証拠化する。
feasible と判明した場合のみ全 6 proof の pre-mutation lane・
mutation lane・post-revert canonical lane を実行する。

## 6. mutation 検証（計画）

slice20 と同じ semantic mutation（production
`decode_pcm_integer_sample` の endian dispatch 反転、
`if big_endian` → `if !big_endian`）を適用する。wire byte の位置
対応を直接反転させる composition-layer mutation であり、
`big_endian` が symbolic なため両 endian 領域で反例が存在する。
wide domain でも oracle が機能することを実証し、byte-for-byte
revert を sha256 で検証する。width8 は 1 byte sample で endian
が値に影響しないため検出対象外、float proof は別 dispatch の
ため影響を受けない — slice20 と同じ検出パターンを期待する。

## 7. residual（正直な境界）

- channels×frames>6 の shape（channels≥7・frames≥7 を含む。
  product≤6 grid は本 slice で完結するが、(2,4)=8・(3,3)=9
  等の product>6 内部形状は未証明）
- error/accept 境界の channels≥4・5 frame 以上（canary で
  infeasible 実測済み）・任意長/大容量 stream・multi-chunk
  end-to-end materialization
- data byte の全 256 値 domain（alphabet 8 値に限定）・
  symbolic layout field（bits/channels/rate の symbolic 化）
- decode_pcm_bytes の UnsupportedWidth `format!` reason text
  （solver budget リスクで未証明。受理判定は
  `mp4_decode_pcm_validation_bounded_exact`、MidSample/MidFrame
  static reason text は `mp4-pcm-decode-error` が所有）
- C1/C2 任意長 production connection・parser integration
  whole-call・len65+ sample-description scan・track-inclusion
  prefix 長 5+・compressed codec semantics・diagnostics/I/O/
  allocation・公開 API 全体 no-panic
- WAV-PCM-CONV-007 の同型 shape 拡張（channels×frames>4）は
  後続 slice の対象

MP4-PCM-EXTRACT-007 の overall verdict は local proof Pass /
Property overall NotRun のまま。
