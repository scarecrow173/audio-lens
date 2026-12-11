# WAV-PCM-CONV-007: writer encode stream-order の検証境界

対象は Issue #274 の WAV-PCM-CONV-007 のうち、production
`WavWriter::write_samples` → `WavEncoding::encode_sample` →
`encode_pcm_s16/s24/s32/f32/f64`（`crates/al-media/src/wav.rs`）をまたぐ
encode 側 stream-order の bounded seam である。本書は実装前に確定した
境界である。`write_samples` の任意長入力・任意 channel/frame 数・
`WavWriter::new` の parameter 検証・`finish` の pad/seek error 経路・
writer/reader round-trip 合成・parser integration・公開 API whole-call・
I/O・allocation 一般はこの slice の保証に含めない。

## 0. slice 選定の経緯

coverage matrix 監査の結果、残 Required/NotRun のうち、直前 slice が所有した
AVI-TIME-004 clock accumulation（sampled 2-packet 合成は 5 solver 全て
600 秒 timeout で infeasible 確定済み）と、C6 len65+（RSS ~4.8–5.5 GiB で
infeasible 確定済み）を除くと、WAV-PCM-CONV-007 の残ギャップが最小の
coherent 前進単位である。

WAV-PCM-CONV-007 の現行保証は次の通り分布している。

- decode 側 scalar helper: `wav-pcm-conversion`（整数 4 幅）と
  `wav-pcm-float-conversion`（float 2 幅）が全 f64 bit pattern を所有。
- decode 側 stream-order: `wav-pcm-stream-order` が
  `decode_samples` の固定 stereo 2 frame × 6 layout（alphabet byte domain）
  を所有。
- encode 側 scalar helper: `wav-writer-integer-encode`（s16/s24/s32）と
  `wav-writer-float-encode`（f32/f64）が全 f64 bit pattern を所有。
- encode 側 stream-order: **未証明**。`write_samples` の sample loop・
  `Vec` 連結・`data_len` 累積・`finish` backpatch・2 回呼び出しをまたぐ
  出力 byte 列の位置対応は、現行どの local proof も照合していない。

matrix の `unproven_scope` は「frame interleaving/sample loop ordering の
任意 channel/frame 数・任意長 stream・alphabet 外 byte domain への一般化」
を残し、connection_conditions は「`WavWriter::write_samples` が使う
`WavEncoding::encode_sample` の integer/float 分岐が同じ production scalar
helper を呼ぶこと」を要求している。scalar helper proof は seam の
helper 単体しか照合せず、`write_samples` の loop 順・`extend_from_slice`
連結・`write_all`・`data_len` 累積・header/data size backpatch の合成は
runtime regression と proptest にのみ委ねられている。本 slice はこの
encode 側合成 seam を、decode 側 stream-order と同じ固定 stereo 2 frame
の bounded domain で形式的に閉じる。

残る他候補（AVI-PCM-005、AVI-STREAM-002、AVI-MOVI-003、MP4-PCM-EXTRACT-007
C6）は、直前 slice と同じく残 gap が arbitrary-length/parser integration
中心で、budget 内の最小前進単位としては WAV writer encode の方が
seam が狭く証拠構造も確立しているため、本 slice を選んだ。

## 1. Property と製品リスク

`WavWriter` は `f64` sample 列を RIFF/WAVE byte 列へ変換する唯一の
production writer 経路である。`write_samples` は呼び出しごとに
`Vec::with_capacity` で buffer を確保し、`for &v in samples` の順に
`WavEncoding::encode_sample` を呼んで `extend_from_slice` で連結し、
`write_all` で出力して `data_len` を累積する。`finish` は `data_len` から
RIFF/data size を計算して header を backpatch する。

この合成を誤ると、sample の順序が入れ替わる・byte order が壊れる・
`data_len` と実出力長がずれる・size field が誤る、のいずれかが起き、
生成 WAV が decode 側と不整合になる。WAV は AudioLens が出力する唯一の
lossless PCM コンテナであり、writer→reader round-trip は製品の
export/検証経路の基盤である。

この slice が所有する性質は次の通りである。

**WAV-PCM-CONV-007 writer encode stream-order。** 固定 stereo
（channels=2）2 frame（4 samples）の symbolic f64 入力（各 sample は全
2^64 bit pattern）を、2 回の `write_samples` 呼び出し
（`[s0, s1]` → `[s2, s3]`）で `WavWriter<io::Cursor<Vec<u8>>>` に流し、
`finish` まで完走した出力 byte 列全体を独立 oracle と照合する。

1. 出力長は `44 + 4 * WIDTH`（data_len は常に偶数で pad byte なし）。
2. 44 byte header は `WavWriterHeader` の固定配置どおりで、
   `riff_size = 36 + data_len`、`format_tag`/`channels`/`sample_rate`/
   `byte_rate`/`block_align`/`bits_per_sample`/`data` tag/`data_size`
   が encoding に対応する期待値と一致する。
3. data section の position `i`（`i in 0..4`）の `WIDTH` byte は、
   sample `i` の f64 bit pattern に対する独立 oracle の期待 wire byte
   列と一致する。整数幅は `expected_sample::<WIDTH>` oracle の整数値を
   two's complement little-endian へ写像し、f64 は bit 同一、f32 は
   非 NaN の正確な binary32 bit と NaN 分類を照合する。

これにより、次の production 事実を bounded domain で証明する。

- `WavEncoding::encode_sample` の variant dispatch が各 encoding で
  正しい helper を呼ぶこと（5 proof が encoding ごとに分担）。
- `write_samples` の sample loop が呼び出し順・要素順を保存すること
  （2 回呼び出しをまたぐ位置対応）。
- 各 sample の wire byte が little-endian で `WIDTH` byte に固定される
  こと。
- `Vec` 連結と `data_len` 累積が `finish` の `data_size`/`riff_size`
  backpatch と一致すること。

scalar helper の値正しさ（round/clamp/cast/NaN 分類）は既存の
`wav-writer-integer-encode`/`wav-writer-float-encode` proof が全 bit
pattern で所有しており、本 slice の oracle はそれらと同じ独立 oracle
を再利用する（production helper を呼ばない）。

## 2. exact input domain

入力は `WavWriter::write_samples` の `&[f64]` 要素だけである。

- 各 sample の bit pattern: full `u64`（`f64::from_bits(kani::any())`）。
  NaN・±Inf・subnormal・負値を含む全域。入力 narrowing の `assume` は
  使わない。
- sample 数: 固定 4（stereo 2 frame）。`channels=2`、`sample_rate=48000`
  は固定値。2 回の `write_samples` 呼び出しに `[s0,s1]`/`[s2,s3]` を
  分割して渡し、呼び出し境界をまたぐ順序を対象に含める。
- encoding: proof ごとに `PcmS16`/`PcmS24`/`PcmS32`/`Float32`/`Float64`
  の 1 variant に固定（5 harness で全 variant を網羅）。
- writer backend: `io::Cursor<Vec<u8>>` 固定。実 `Write`/`Seek` impl を
  通し、I/O stub は使わない。

storage は proof 内の固定長 `[f64; 4]` と `Cursor<Vec<u8>>` の出力
buffer のみで、symbolic-length Vec・dynamic allocation・任意長 stream は
含まない。`WavWriterHeader::new`/`WavWriterFinish::new` の parameter
検証・error 経路は `channels=2`/`rate=48000`/小さい `data_len` で
到達しないため対象外（WAV-WRITER-009 の既存 proof が所有）。

## 3. 証明する性質

各 proof は共通の `verify_wav_writer_stream_order::<WIDTH>` helper を
通し、encoding 固有の期待値（`format_tag`/`bits_per_sample`/幅別
`byte_rate`/`block_align`）と sample ごとの期待 wire byte を受け取る。

1. `WavWriter::new(Cursor::new(Vec::new()), encoding, 2, 48_000)` が
   `Ok` を返し、`write_samples(&samples[0..2])`・
   `write_samples(&samples[2..4])`・`finish()` が全て `Ok` を返す。
2. 出力 `Vec<u8>` の長さが `44 + 4 * WIDTH` と一致する。
3. header 44 byte の各 field（`RIFF`/`WAVE`/`fmt `/16/`format_tag`/
   `channels`/`sample_rate`/`byte_rate`/`block_align`/`bits_per_sample`/
   `data`/`data_size`）が encoding から独立に計算した期待値と一致する。
   これは `WavWriterHeader::new`/`bytes` と `WavWriterFinish::new` の
   backpatch を合成した照合である。
4. data position `i` の `WIDTH` byte が oracle 期待値と一致する。
   f32 の NaN 入力のみ payload 照合を外し、wire word の NaN 分類
   （exponent 全 1・mantissa 非 0）を断言する。これは scalar proof と
   同じ分類境界であり、f64→f32 `as` cast が NaN payload を保存しない
   ことを前提にしない。

oracle は production `encode_pcm_*` を呼ばず、`expected_sample::<WIDTH>`
（writer_integer_proofs の既存独立 oracle）・`expected_f32_wire`
（writer_float_proofs から抽出した独立 oracle）・`bits.to_le_bytes()`
（f64 の自明な bit 同一）を使う。

## 4. production への接続条件

1. production `WavWriter::new`/`write_samples`/`finish`、
   `WavEncoding::encode_sample`、`encode_pcm_*` が唯一の seam であり、
   harness はこれらを直接呼ぶ。proof 専用の production 置換・
   `cfg(kani)` による製品分岐・fmt/alloc/IO stub・任意の `kani::assume`
   input narrowing は使わない。
2. `write_samples` が `is_multiple_of(channels)` を検査し、sample loop が
   `self.encoding.encode_sample(v, &mut buf)` を呼び、`write_all` 後に
   `data_len += buf.len()` すること。`finish` が `WavWriterFinish::new`
   の `riff_size`/`data_size`/`pad` を `seek`+`write_all` で backpatch
   すること。これらの接続は本 proof が直接照合する。
3. `decode_wav`/`read_wav_range` → `decode_samples` の decode 側 stream
   order は `wav-pcm-stream-order` proof が別途所有し、本 slice は
   encode 側出力 byte 列だけを対象とする。writer→reader round-trip の
   合成は proptest `writer_output_round_trips_losslessly` と
   WAV-ROUNDTRIP-010 の領域であり、本 proof は round-trip を主張しない。

## 5. 検証しない領域

この slice の local proof は次を証明しない。

- 任意 channel 数・任意 frame 数・任意長 sample 列・任意長 stream への
  一般化（固定 stereo 2 frame・4 sample・2 `write_samples` 呼び出し）。
- `write_samples` の `is_multiple_of` error 経路・`WavWriter::new` の
  parameter error 経路（channels=0/rate=0/block_align/byte_rate
  overflow）・`finish` の `data_len > u32::MAX-37` error・pad byte
  経路（本 domain の data_len は常に偶数）。これらは WAV-WRITER-009
  の `wav-writer-structure` proof と runtime regression が所有する。
- `W: Write + Seek` の genericity（`Cursor<Vec<u8>>` 以外の backend、
  seek/write error の伝播）。
- dynamic Vec growth・allocation 一般・I/O error・diagnostics。
- writer/reader round-trip 合成・parser integration whole-call・chunk
  scan・公開 API 全体 no-panic。
- f32 NaN の符号・payload・quiet bit 同一性（`as` cast の分類のみ。
  これは WAV-ROUNDTRIP-010/precision conversion boundary の残件）。

これらは residual NotRun scope として ledger と PR に残す。

## 6. runtime/proptest 接続

既存 WAV proptest と deterministic test は弱めない。
`writer_output_round_trips_losslessly`（proptest）は任意 encoding・
arbitrary sample 列で `WavWriter`→`decode_wav` round-trip を独立 model
で照合しており、本 proof はその encode 側 byte 生成の bounded
exhaustive な位置対応を追加する。`integer_writer_emits_native_scale_pcm_bytes`
等の deterministic test も弱めない。lease 外 test file は変更しない。

## 7. runner と予算

runner に `wav-writer-stream-order` group を追加し、5 proof を漏れなく
選択する。既存 env-detect、WSL mirror、per-harness sequential
execution、timeout semantics、elapsed ms、raw log、`/usr/bin/time -v`
max RSS、verdict schema、fail-closed、group/subset 排他、既定全件挙動は
変えない。

`AL_KANI_TIMEOUT_MS=600000` を canonical budget とし、1 proof 10 分以内・
ピーク RSS 4 GiB 未満を設計予算とする。encode 側 scalar proof は
`wav-writer-integer-encode`（3 proof、post-revert 約 25–31 s）と
`wav-writer-float-encode`（2 proof）が全 bit pattern の scalar 照合を
実用予算内で完了している。本 slice は 1 proof あたり 4 sample（scalar
の 4 倍）+ `WavWriter` の header write 12 回・`write_samples` 2 回・
`finish` backpatch を含む合成だが、sample 数・Vec 長・seek 位置は全て
固定小であり、legacy `writer_round_trip_*`（decode whole-call を含み
600–947 s timeout）のような parser/decode 合成は含まない。timeout/Fail
の場合は、solver 設定だけで帳尻を合わせず、exact decomposition または
Required NotRun/Fail の事実を記録する。legacy timeout proof を含む全件
lane はこの slice の必須検証にしない。

## 8. mutation plan

Able to Fail 証拠として、semantic mutation を 1 つ入れる。採用したのは
production `write_samples` の sample loop 順を反転する mutation
（`for &v in samples` を `for &v in samples.iter().rev()` へ変える）で
ある。これは encode 側 accumulation seam（sample loop の順序保存）を
壊す semantic defect であり、scalar helper proof（`encode_pcm_*` を
直接呼ぶ）は影響を受けないが、本 slice の stream-order proof は
position `i` の wire byte が `samples[3-i]` の oracle 期待値とずれて
`VERIFICATION:- FAILED` になる設計である。診断的 mutation、runner
error、harness compile error、別 proof だけの失敗は検出証拠にしない。
確認後は保存した byte-for-byte copy で復元し、hash が一致することを
確認して post-revert canonical lane を再実行する。

## 9. RF 還元判定

WAV writer の sample loop 順序保存・little-endian 固定長 wire 連結・
`data_len` 累積と RIFF size backpatch は、chunked media writer で一般化
しうる arithmetic/order である。ただし現行契約には `WavWriter` の
`io::Write + Seek` backend、`WavEncoding` の 5 variant、44 byte RIFF
header、`data_len` の u64→u32 制約、`is_multiple_of(channels)` 検査、
既存 malformed reason 写像が結び付く。本 slice では Ruviform 側
ファイルや Issue を変更せず、候補と理由を PR 本文へ記録する。
ruviform#1015 の重複起票はしない。
