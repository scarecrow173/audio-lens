# MP4 PCM decode error/accept boundary analysis

Issue #274 slice: `mp4-pcm-decode-error` group（6 Kani proofs）で
`decode_pcm_bytes` の validation→MediaError/`SampleFormat` 写像を
bounded `(channels, data_len)` sweep で閉じる。`mp4-pcm-decode-shape-enum`
（slice20）が residual として明示した「error 経路 reason text」のうち、
static reason を持つ MidSample/MidFrame 分類と accept 境界・返り値
`SampleFormat` label を対象にする。

## 1. slice 選定の経緯

coverage matrix の残 Required/NotRun と各 group の `unproven_scope`
を走査した。既知の残件のうち、WAV-PCM-CONV-007 overall
（symbolic fmt decode_samples 統合は slice19 で measured-infeasible
確定済み）、WAV-ROUNDTRIP-010 arbitrary length/symbolic fmt/whole-call、
MP4-PCM-EXTRACT-007 の channels×frames>4・symbolic layout・全 byte
域・parser whole-call は大 domain または既測 infeasible であり、
本 slice の対象にしない。C6 bounded-length tail-window は len 65+
延伸が RSS 予算超過で証明不能と確定済み（slice20 boundary-analysis
§1 と同じ実測）。

残る bounded/enumerated で成立する最小 coherent slice として、
shape-enum proof が所有を明示的に除外した `decode_pcm_bytes` の
error/accept 境界を選んだ。同 proof の `unproven_scope` は
「decode_pcm_bytes error 経路の reason text 形式検証」を残しており、
そのうち MidSample/MidFrame は production が static literal を返す
ため solver budget リスクがなく、UnsupportedWidth のみ `format!`
構築を伴う。validation 判定そのものは
`mp4_decode_pcm_validation_bounded_exact` が full scalar domain で
所有済みであり、本 slice はその分類結果が production
`decode_pcm_bytes` から `MediaError` variant・reason text・
`Ok((samples, SampleFormat))` へ正しく写像される接続層を対象にする。

## 2. 対象 seam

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
`pcm_decode_validation` の全域正しさは既存 proof が所有し、本
proof は production `decode_pcm_bytes` を直接呼んで、oracle の分類
に対応する返り値契約を照合する（oracle gap を作らない）。

## 3. 採用 domain: bounded (channels × data_len) sweep

各 proof は 1 つの concrete `PcmLayout`（width ごとに
`bits = WIDTH×8`、channels はループ変数、sample_rate=48000 固定）
で次を sweep する。

- `channels ∈ {0, 1, 2, 3}`（u16）
- `data_len` 候補: `{0, W-1, W, W+1, CW-1, CW, CW+W, 2CW}`
  （`W`=sample width byte 数、`C`=channels、`CW`=frame width。
  saturating 補正と先頭一致 dedup で実効 4〜8 個、最大
  `2×3×8=48` byte）
- data は `[0u8; 64]` の concrete zero byte 列の prefix slice。
  error 経路は data を読まず、accept 経路でも本 group は
  `samples.len()` と `SampleFormat` label のみ照合するため
  byte 値の symbolic 化は不要（per-sample wire 値は
  stream-order/shape-enum proof が所有）
- symbolic 変数: integer proof は `signed`・`big_endian` の両 bool、
  float proof は `signed=true` 固定で `big_endian` のみ
  （`pcm_layout` が float entry に signed=true を立てる production
  事実に一致）

layout は 6 concrete width: integer 8/16/24/32（WIDTH=1/2/3/4）、
float 32/64（WIDTH=4/8）。`bits` は `(WIDTH*8) as u16` で concrete
のため `pcm_sample_width_value` は常に `Some(WIDTH)` を返し、
`UnsupportedWidth` 分類は本 domain では到達不能（`unreachable!`
で明示）。channels=0 の edge は `is_multiple_of(0)` 意味論
（`data_len==0` のみ Accept）を oracle が明示的に写しており、
len=0 → Accept（0 sample の `Ok`）、len>0 → MidFrame を検査する。

unwind は proof ごとに 48。支配的 loop は MidSample/MidFrame で
発火する `reason == "..."` の `memcmp` 走査（reason literal は
30 byte）であり、channels 反復 4・len 反復 ≤8・accept 時の sample
decode 反復 ≤6 より深い。`wav_decode_samples_shape_fault` が
26 byte literal に unwind(32) を使った先例に倣い margin を取る。

## 4. proof 一覧（6 harness）

| proof | domain |
| --- | --- |
| `mp4_decode_pcm_integer_error_width{8,16,24,32}_bounded_exact` | concrete integer layout × channels{0,1,2,3} × bounded data_len sweep、signed/big_endian symbolic |
| `mp4_decode_pcm_float_error_width{32,64}_bounded_exact` | concrete float layout（signed=true）× 同 sweep、big_endian symbolic |

各 proof は `verify_decode_pcm_error_mapping::<WIDTH>(float)` を呼び、
分類ごとに:

- `Accept{width}`: `decode_pcm_bytes` が `Ok` を返し
  `width==WIDTH`、`samples.len()==len/width`、
  `format==expected_decode_pcm_error_format::<WIDTH>(float,signed)`
  （8bit unsigned→PcmU8・signed→PcmS8、16/24/32→PcmS16/24/32、
  float→Float32/64 の width/sign 契約）
- `MidSample`/`MidFrame`: `Err(MediaError::Malformed{reason})` で
  reason が `"PCM sample data ends mid-sample"` /
  `"PCM sample data ends mid-frame"` と exact 一致
- `UnsupportedWidth`: `unreachable!`（supported width のみの domain）

分類の期待値は既存独立 oracle `expected_decode_pcm_validation`
（u128 剰余演算・channels==0 の明示分岐を持つ production 非依存
実装、`mp4_decode_pcm_validation_bounded_exact` と共有）を再利用
する。`expected_decode_pcm_error_format` は `SampleFormat` 導出則の
独立写像であり、production の `match (float, signed, bits)` を
再実装しない literal 対応表である。

## 5. mutation 検証（実測済み）

semantic mutation として、production `decode_pcm_bytes` の
MidSample/MidFrame static reason literal を相互に swap した
（`mutation-mid-frame-reason-swap.diff`）。error 経路の reason text
所有を直接反転させる composition-layer mutation であり、診断的
mutation ではない。

実測結果（`kani-mutation/verdict.json`、exit 1、lane verdict
`fail`）:

- 6 proof 全件が `VERIFICATION:- FAILED`。raw log の assertion は
  `reason == "PCM sample data ends mid-frame"` /
  `reason == "PCM sample data ends mid-sample"` の exact 一致照合
  であり、swap により MidSample 分類の入力が mid-frame reason を、
  MidFrame 分類の入力が mid-sample reason を返す反例が存在する。
- byte-for-byte revert 後（`revert-check.txt`、pre-mutation =
  post-revert sha256、`cmp` exit 0）に post-revert canonical lane
  で 6/6 Pass を再確認した。

## 6. residual（正直な境界）

- channels≥4・3 frame 以上の (channels,data_len) 組合せへの一般化
  （本 sweep は channels≤3・frames≤2・data_len≤48 byte に固定）
- 任意長/大容量 stream・multi-chunk end-to-end materialization
- data byte の全 256 値 domain（concrete 0 のみ）・symbolic
  layout field（channels/bits/rate は concrete）
- channels×frames>4 shape の accept 経路 per-sample wire value
  （本 group の accept case は `samples.len()` と `SampleFormat`
  label のみ照合。wire 値は shape-enum proof が channels×frames≤4
  で所有）
- `decode_pcm_bytes` UnsupportedWidth 経路の `format!` reason
  text（`MediaError::input_unavailable` の動的文字列構築は
  `wav-decode-shape-enum` で実測済みの solver budget リスク。
  受理判定分類は `mp4_decode_pcm_validation_bounded_exact` が
  full domain で所有）
- C1/C2 任意長 production connection・parser integration
  whole-call、compressed codec semantics、diagnostics/I/O/
  allocation、公開 API 全体 no-panic

MP4-PCM-EXTRACT-007 の overall verdict は local proof Pass /
Property overall NotRun のまま。
