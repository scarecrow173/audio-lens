# WAV-ROUNDTRIP-010 / WAV-PCM-CONV-007: writer→reader round-trip の検証境界

対象は Issue #274 の WAV-ROUNDTRIP-010 と WAV-PCM-CONV-007 のうち、
production `WavWriter::write_samples`/`finish` が生成した RIFF/WAVE byte
列を、公開 reader entry `decode_wav`（`crates/al-media/src/wav.rs`）が
正しい `DecodedAudio` へ復号する bounded round-trip seam である。
`wav_layout` の chunk walk・`parse_fmt`・`WavDataLayout`・body slice・
`decode_samples` dispatch・`decoded()` の field 写像を含む end-to-end の
合成を、既存の独立 oracle で照合する。本書は実装前に確定した境界である。

この slice が所有しないもの: 任意 channel/frame 数・任意長 sample 列・
arbitrary-length stream・全 byte domain の入力側（reader 方向の任意
byte 列）、`WavWriter::new`/`write_samples`/`finish` の parameter・error
経路、pad byte 経路、非 `io::Cursor` backend、dynamic Vec/alloc/I/O/
diagnostics、公開無変換転送 API（transparent same-format transfer）、
parser integration whole-call、公開 API 全体 no-panic、f32 NaN の
符号・payload・quiet bit 同一性。

## 0. slice 選定の経緯

coverage matrix 監査の結果、残 Required/NotRun のうち、C6 len65+
（RSS 約 4.8–5.5 GiB > 4 GiB budget で infeasible 確定済み）と
AVI-TIME-004 sampled 2-packet 合成（5 solver 全て 600 秒 timeout で
infeasible 確定済み）を除くと、WAV-ROUNDTRIP-010 が最小の coherent
前進単位である。

WAV-ROUNDTRIP-010 の現行保証は次の通り分布している。

- proptest `writer_output_round_trips_losslessly`: 任意 params・任意長
  sample の round-trip を Property Tested Pass で補完するが、形式的
  bounded exhaustive 証明ではない。
- legacy inventory `writer_round_trip_pcm_s16/s24/s32/float32/float64`:
  symbolic channels/rate + symbolic sample の whole-call proof で、
  canonical lane timeout（観測 632–947 秒、予算超過）により NotRun。
  Required assurance には使えない。
- deterministic `wav_public_readers_and_writer_preserve_float32_classification`:
  固定 Float32 NaN 例の数値 round-trip Pass（NaN 分類のみ）。

matrix の `unproven_scope` は「clamp/round が効く任意 f64、PcmU8/PcmS8
writer 不在」「公開無変換転送は Required/NotRun」を残し、WAV-PCM-CONV-007
側も「writer/reader round-trip 全体」を未証明として記録している。
legacy whole-call proof が timeout した原因は symbolic params
（channels 1..=4・rate 1..=192000）と Vec sample・1 frame 構成による
solver 負荷の複合であり、直前 2 slice が確立した「固定 stereo 2 frame・
concrete params・全 f64 bit pattern domain」の bounded 分割はこの
負荷を除ける。すなわち round-trip の合成 seam 自体は狭く、各側
（encode stream-order・decode stream-order・scalar helper）は既に
Pass で所有済みであり、欠けているのは `decode_wav` の parser plumbing
（chunk walk・fmt parse・data layout・body slice・field 写像）と両側を
接続する end-to-end 値の照合だけである。本 slice はこの接続を
bounded domain で形式的に閉じる。

## 1. Property と製品リスク

`WavWriter` は `f64` sample 列を RIFF/WAVE byte 列へ変換する唯一の
production writer 経路で、`decode_wav` はその出力を含む任意の
RIFF/WAVE byte 列を `DecodedAudio` へ復号する公開 reader 経路である。
両者の間には `wav_layout`（RIFF signature・riff_size・chunk walk・
required chunk 判定）→ `parse_fmt` → `WavDataLayout::new`（block
alignment・total_frames）→ body slice → `decoded()` → `decode_samples`
（`sample_layout` dispatch・per-width scalar decode・Vec 組立）→
`DecodedAudio` field 写像という一連の plumbing がある。

encode 側と decode 側の scalar/stream-order は個別に証明済みでも、
plumbing が sample を別位置へ置く・fmt field を取り違える・body window
をずらす・codec/sample_format を誤写像する、のいずれかの defect は
end-to-end でしか観測できない。WAV round-trip は AudioLens の
export/検証経路の基盤であり、writer 出力が reader に拒否される・
値が変わる・metadata が嘘をつくことは製品の lossless 契約を直接
毀損する。

この slice が所有する性質は次の通りである。

**WAV-ROUNDTRIP-010 bounded round-trip。** 固定 stereo
（channels=2）の symbolic f64 入力（各 sample は全 2^64 bit pattern）
を `WavWriter<io::Cursor<Vec<u8>>>` に流し、`finish` まで完走した
byte 列を `decode_wav` に入力する。s16/s24/s32/f32 は 2 frame
（4 samples、`[s0,s1]`→`[s2,s3]` の 2 回 `write_samples`）、f64 は
600 秒 budget に収めるため 1 frame（2 samples、1 回
`write_samples`）へ bound を下げる（f64 は全 bit を保存するため
実効 symbolic bit 数が他 encoding の約 2 倍になり、4 samples では
budget を超える。詳細は §2・§5）。

1. `decode_wav` は `Ok` を返す（writer 出力は reader に受理される）。
2. `DecodedAudio` の metadata は encoding に対応する期待値と一致する:
   `channels=2`、`sample_rate=48000`、`bits_per_sample` は
   16/24/32/32/64、`sample_format` は PcmS16/PcmS24/PcmS32/Float32/
   Float64、`codec` は `pcm_s16le`/`pcm_s24le`/`pcm_s32le`/`pcm_f32le`/
   `pcm_f64le`、`frames()` は sample 数 / channels、`samples.len()` は
   sample 数。
3. `decoded.samples[i]` の f64 bit pattern は、入力 bit pattern に
   対する oracle の期待復号値と一致する。整数幅は
   `expected_sample::<WIDTH>` oracle の整数値を `as f64` した値、
   f32 は `expected_f32_wire` oracle の wire bits を IEEE-754 の
   一意な binary32→binary64 widening（`f64::from(f32::from_bits)`）
   で f64 bit へ写像した値、f64 は非 NaN で bit 同一。f32・f64 の
   NaN 入力のみ NaN 分類（`wav_pcm_f64_bits_are_nan`）を断言する
   （NaN payload の bit 同一性は CBMC float mode の solver 限界として
   WAV-PCM-CONV-007 float boundary・f32 proof と同じ residual に置く）。
   f32→f64 widening の bit 算術 oracle による独立性は
   `wav_pcm_float32_sample_exact` が所有し、本 slice は encode wire
   bits の独立 oracle と decode_wav plumbing の合成を照合する
   （bit 算術 widened oracle を oracle に使う初回実装は float32 proof
   が peak RSS 約 4.0 GiB で budget を超えたため、仕様どおりの
   widening へ切り替えた）。

各側の対応は既存 proof が所有する: encode 側は
`wav-writer-stream-order`（出力 byte 位置対応）と
`wav-writer-integer/float-encode`（scalar oracle）、decode 側は
`wav-pcm-stream-order`（`decode_samples` の位置対応・metadata・
mid-frame 拒否）と `wav-pcm-conversion`/`wav-pcm-float-conversion`
（scalar oracle）。本 slice が新たに所有するのは `decode_wav` の
parser plumbing と writer→reader の end-to-end 値合成である。

## 2. 入力 domain・bound・前提

- symbolic 入力: s16/s24/s32/f32 は 4 個、f64 は 2 個の独立 `u64`
  （`f64::from_bits`）。各 sample は全 2^64 bit pattern
  （NaN・±Inf・subnormal・符号を含む）。
- 固定 params: `channels=2`、`sample_rate=48000`、encoding は
  proof ごとの 5 variant の 1 つ。`WavWriter::new` の parameter error
  経路は対象外（concrete params は常に valid）。
- 呼び出し構造: s16/s24/s32/f32 は `write_samples` を channels=2
  ごとの chunk で 2 回呼び、f64 は 1 回呼ぶ。`finish()` →
  `into_inner()` で `Vec<u8>` を得て `decode_wav(&bytes)`。
- 出力は常に 44 byte header + `N * WIDTH` byte data（data_len は
  `2ch * frame * WIDTH` で常に偶数、pad byte なし）。
- oracle: 整数幅は `writer_integer_proofs::expected_sample::<WIDTH>`
  （encode scalar oracle、全 f64 bit pattern で証明済み）の整数値を
  `as f64` して `.to_bits()`。f32 は `writer_float_proofs::
  expected_f32_wire`（encode scalar oracle）の wire bits を
  `f64::from(f32::from_bits(wire))`（IEEE-754 一意 widening）で
  `.to_bits()` し、NaN 入力は `None` で NaN 分類のみ。f64 は非 NaN
  で入力 bits をそのまま期待値とし、NaN 入力は `None` で NaN 分類のみ。
- assume・stub・proof-only production 置換なし。unwinding assertions
  有効。`io::Cursor<Vec<u8>>` は実 `Write`/`Seek`/`Read` impl を通す。

## 3. bound（unwind）と loop 網羅

`decode_wav` 経路の loop は全て concrete trip count を持つ:

- `wav_layout` の chunk `loop`: fmt・data の 2 chunk + Complete 判定で
  3 iteration。
- `read_at`/`read_exact`（`io::Cursor`）: concrete size の read で
  1–2 iteration。
- `decode_samples` の `chunks_exact(bytes_per_sample)`: 4 sample
  （f64 は 2 sample）で 2–4 iteration。
- `decoded()`/`DecodedAudio` 組立・`codec.to_owned()`: 固定長。
- verify loop `for i in 0..N`: 2–4 iteration。
- `samples.chunks(2)` の write loop: 1–2 iteration。

最大 loop は 4–5 iteration であり、writer stream-order proof と同じ
`unwind(16)` を全 5 proof に採用する（f32 oracle は IEEE widening の
単一変換で bit loop を持たない）。

## 4. mutation 証拠の設計

production mutation として `decode_wav` の body slice を
`&data[data_offset..data_end]` から `&data[data_offset..data_end - 1]`
へ 1 byte 狭める off-by-one を一時的に入れる。これは `decode_samples`
の `is_multiple_of(frame_bytes)` 判定を全 encoding で失敗させ、
`decode_wav` が valid な writer 出力を `data chunk ends mid-frame`
で拒否する defect を作る。decode stream-order proof は
`decode_samples` を直接呼ぶためこの plumbing defect を観測できず、
writer stream-order proof は出力 byte を直接照合するため同様に
観測できない。**本 slice の round-trip proof のみが `decode_wav` の
body slice 経路を通るため、この mutation の検出は round-trip proof
群の独自カバレッジを示す。**

検出は `.expect()` の panic 経由で `VERIFICATION:- FAILED` となる
（値の assert ではなく受理経路の破壊）。byte-for-byte revert 後に
正規 lane が再 Pass することを確認する。

## 5. 非対象・残 gap の正直な記録

- WAV-ROUNDTRIP-010 の Property overall は NotRun のまま: bounded
  stereo（s16/s24/s32/f32 は 2 frame・f64 は 1 frame）× 5 encoding
  の round-trip は Pass するが、公開無変換転送 API が存在せず
  transparent same-format transfer は Required/NotRun、任意
  channel/frame 数・任意長 stream・clamp/round が効く任意 f64・
  PcmU8/PcmS8 writer は未証明のまま残る。
- f64 の 4 samples（2 frame）domain は全 bit 保存で実効 256 symbolic
  bit となり、600 秒 budget を超過した（初回 canary・NaN 分類 oracle
  変更後の再試行とも timeout）。2 samples（128 bit）へ bound を
  下げて Pass を確認する。4 samples への拡張は solver cost の
  更なる分割（例: sample 数を増やさない別の構造分解）が必要であり、
  本 slice では扱わない。
- WAV-PCM-CONV-007 の「writer/reader round-trip 合成」も同じ bounded
  範囲でのみ前進し、任意長・任意 shape・全 byte domain の round-trip
  は未証明のまま残る。
- reader 方向の任意 byte 列入力（corruption/partial）は
  WAV-CORRUPT-011/WAV-PARTIAL 系の別 Property が所有し、本 slice は
  writer 出力という valid 入力のみを対象とする。
