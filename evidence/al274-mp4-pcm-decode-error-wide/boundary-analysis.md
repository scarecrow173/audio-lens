# MP4 PCM decode error/accept boundary — wide domain analysis

Issue #274 slice: `mp4-pcm-decode-error` group（6 Kani proofs）の
bounded `(channels, data_len)` sweep を拡張し、`decode_pcm_bytes` の
validation→`MediaError`/`SampleFormat` 写像を data_len 4 frame 相当
までの領域で閉じる。slice21
（`evidence/al274-mp4-pcm-decode-error/`）が residual として明示した
「3 frame 以上の (channels,data_len) 組合せへの一般化」を対象にする。
channels≥4 への拡張は canary 実測で budget 超過が判明したため本
slice では行わず residual に残す（§4）。

## 1. slice 選定の経緯

coverage matrix の残 Required/NotRun と各 group の `unproven_scope`
を走査した。MP4-PCM-EXTRACT-007 の残件のうち、channels×frames>4
shape の accept 経路 per-sample wire value（shape enum の別 seam）、
任意長/大容量 stream、data byte の全 256 値 domain、symbolic layout
field、UnsupportedWidth の `format!` reason text（solver budget
リスクで slice21 が未証明確定）、C1/C2 任意長 production
connection、parser integration whole-call は大 domain・既測
infeasible・Deferred のため本 slice の対象にしない。C6 len65+ は
RSS 予算超過で証明不能確定済み。

WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 の残件（symbolic fmt・
channels×frames>4・任意長・whole-call・f64 2 frame domain）も同様に
大 domain または既測 infeasible であり、bounded/enumerated で成立
する最小 coherent slice として、本 group の sweep domain 拡張を選んだ。

## 2. 対象 seam（slice21 と同一）

`crates/al-media/src/mp4.rs` の `decode_pcm_bytes(layout, data)`
（production、proof-only 置換なし）:

1. `pcm_decode_validation(float, bits, channels, data_len)` が
   `Accept{width}` / `UnsupportedWidth` / `MidSample` / `MidFrame`
   に分類
2. `Accept` のみ `sample_count = data.len()/width` の `Vec<f64>` を
   `0..sample_count` で decode し、`(float, signed, bits)` から
   `SampleFormat` を導出して `Ok` を返す
3. `MidSample` → `MediaError::malformed("PCM sample data ends
   mid-sample")`、`MidFrame` → `malformed("PCM sample data ends
   mid-frame")` の static reason、`UnsupportedWidth` →
   `MediaError::input_unavailable(format!(...))`

本 slice が所有するのは 2・3 の写像である。分類器
`pcm_decode_validation` の全域正しさは既存
`mp4_decode_pcm_validation_bounded_exact` が所有し、本 proof は
production `decode_pcm_bytes` を直接呼んで、oracle の分類に対応する
返り値契約を照合する（oracle gap を作らない）。

## 3. 採用 domain の拡張

slice21 の domain から data_len 軸だけを広げる。proof 数・
harness 名・group 名・oracle・channels 集合は変更しない。

- `channels`: `{0,1,2,3}`（slice21 と同一。channels≥4 は canary で
  budget 超過を実測し residual へ。§4）
- `data_len` 候補: `{0, W-1, W, W+1, CW-1, CW, CW+W, 2CW}` →
  `{0, W-1, W, W+1, CW-1, CW, CW+W, 2CW, 2CW+W, 3CW, 3CW+W, 4CW}`。
  `kCW+jW` 形の mid-frame probe を frame 3・4 境界へ延ばし、
  accept を 3 frame・4 frame へ拡張する（「3 frame 以上」の
  accept/reject 組合せを含む）。saturating 補正と先頭一致 dedup は
  slice21 と同じで、C=0・C=1 では候補が縮退する。
- data: `[0u8; 64]` → `[0u8; 128]` の concrete zero byte 列。
  最大 len は `4×8×3=96` byte（float64 width8・channels3 の
  4 frame accept）で 128 byte に収まる。
- symbolic 変数: slice21 と同じ（integer は `signed`・`big_endian`、
  float は `signed=true` 固定で `big_endian` のみ）。

unwind は proof ごとに 48 を維持する。支配的 loop は変わらず
MidSample/MidFrame の `reason == "..."` memcmp 走査（30 byte
literal）であり、accept decode の sample 反復は最大 `4×3=12`、
channels 反復 4・len 反復 ≤12 はいずれも 48 未満。canary で
unwinding assertion の非発火を実測して確定する。

## 4. cost 見積もりと計測計画

slice21 post-revert 実測は 6 proof 合計 507339 ms・max RSS
1481024 KiB（最遅 `integer_error_width32` 95.5 s、
`float_error_width32` 143.8 s）。domain 拡張は len 候補約 1.5 倍・
accept decode sample 数最大約 3.3 倍（18→60 decode/証明）で、
accept 経路の concrete decode が主な増分である。

実測した cost cliff: 当初設計の channels{0..7}×frames≤4
（data_len≤224 byte）は `integer_error_width8` が 600 秒で
timeout した（runner verdict `not_run`、`elapsed_ms` 600013。
verbatim の runner 出力を `kani-canary-infeasible/verdict.json`
に保存。成功した縮小 domain の canary が同じ `kani-canary`
directory を再利用したため、timeout run の per-harness log は
残っていない）。accept decode sample 数が 18→280（約 15 倍）に
増え、error memcmp の約 2.8 倍増と合わせて budget を超過した。
channels≥4 を含む全面拡張は現行 proof 形状では実質的に閉じて
いるため、本 slice は frames≤4・channels≤3 の部分域に縮小した。

縮小 domain の canary 実測（`kani-canary/verdict.json`、
`AL_KANI_TIMEOUT_MS=600000`、synvelis-gateway の別 Kani job が
CPU を競合していた条件下）: 6 proof 全件 Pass、計 1543256 ms、
max RSS 4033060 KiB（`integer_error_width32`、wall 397264 ms・
RSS は 4 GiB budget の約 96% で余裕は薄い）。最速は float 系の
約 119〜120 秒・約 1.94 GiB。unwind(48) で unwinding assertion の
非発火を全 proof で確認した。post-revert canonical lane の実測は
verification.md に記録する。

## 5. proof 一覧（6 harness、slice21 と同一）

| proof | domain |
| --- | --- |
| `mp4_decode_pcm_integer_error_width{8,16,24,32}_bounded_exact` | concrete integer layout × channels{0,1,2,3} × bounded data_len sweep（≤4 frame 相当、最大 96 byte）、signed/big_endian symbolic |
| `mp4_decode_pcm_float_error_width{32,64}_bounded_exact` | concrete float layout（signed=true）× 同 sweep、big_endian symbolic |

各 proof は `verify_decode_pcm_error_mapping::<WIDTH>(float)` を呼び、
分類ごとの照合は slice21 と同一:

- `Accept{width}`: `decode_pcm_bytes` が `Ok` を返し
  `width==WIDTH`、`samples.len()==len/width`、
  `format==expected_decode_pcm_error_format::<WIDTH>(float,signed)`
- `MidSample`/`MidFrame`: `Err(MediaError::Malformed{reason})` で
  reason が `"PCM sample data ends mid-sample"` /
  `"PCM sample data ends mid-frame"` と exact 一致
- `UnsupportedWidth`: `unreachable!`（supported width のみの domain）

分類の期待値は既存独立 oracle `expected_decode_pcm_validation`
（u128 剰余演算・channels==0 の明示分岐を持つ production 非依存
実装）を再利用する。

## 6. mutation 検証（実施済み）

slice21 と同じ semantic mutation（production `decode_pcm_bytes` の
MidSample/MidFrame static reason literal の相互 swap、
`mutation-mid-frame-reason-swap.diff`）を適用した。拡張 domain の
6 proof 全件が `VERIFICATION:- FAILED` で検出した
（`kani-mutation/verdict.json`、lane verdict `fail`、各 proof
約 12 秒で reason text assertion failure）。swap は全
(MidSample/MidFrame) case に効くため拡張分の深い frame 境界でも
検出される。byte-for-byte revert は sha256 で検証した
（`revert-check.txt`: pre-mutation == post-revert =
`840d89fb...`、mutated = `ce133d3d...`）。post-revert canonical
lane の時間・RSS は verification.md に記録する。

## 7. residual（正直な境界）

- channels≥4 の (channels,data_len) 組合せへの一般化（channels{0..7}
  ×frames≤4 の全面拡張は canary で 600 秒 timeout を実測。
  本 sweep は channels≤3・frames≤4・data_len≤96 byte に固定）
- 5 frame 以上の data_len 組合せ・任意長/大容量 stream・
  multi-chunk end-to-end materialization
- data byte の全 256 値 domain（concrete 0 のみ）・symbolic layout
  field（channels/bits/rate は concrete）
- channels×frames>4 shape の accept 経路 per-sample wire value
  （本 group の accept case は `samples.len()` と `SampleFormat`
  label のみ照合。wire 値は shape-enum proof が channels×frames≤4
  で所有）
- `decode_pcm_bytes` UnsupportedWidth 経路の `format!` reason
  text（solver budget リスクで未証明。受理判定分類は
  `mp4_decode_pcm_validation_bounded_exact` が全域を所有）
- C1/C2 任意長 production connection・parser integration
  whole-call、compressed codec semantics、diagnostics/I/O/
  allocation、公開 API 全体 no-panic

MP4-PCM-EXTRACT-007 の overall verdict は local proof Pass /
Property overall NotRun のまま。
