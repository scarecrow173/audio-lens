# 検証結果: WAV writer encode stream-order proofs

基点は `6d3c54dd`（作業開始時の `origin/main`、PR #424 merge 後）。検証対象 SHA は
implementation/proof commit（`test(formal)` commit）であり、evidence commit は
logs・audit metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR head は push 後に
PR 本文へ記録する（commit は自身の commit id を含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定した。slice 選定の経緯として、
coverage matrix 監査で残 Required/NotRun のうち、C6 len65+（RSS 約 4.8–5.5 GiB
> 4 GiB budget で infeasible 確定済み）と AVI-TIME-004 sampled 2-packet 合成
（5 solver 全て 600 秒 timeout で infeasible 確定済み）を除くと、WAV-PCM-CONV-007
の encode 側 stream-order が decode 側と対称の最小 coherent gap であることを
確認した。直前 slice が `decode_samples` の固定 stereo 2 frame × 6 layout
stream-order を所有したのに対し、`WavWriter::write_samples` →
`WavEncoding::encode_sample` → `encode_pcm_*` の合成 seam は scalar helper
proof のみで、sample loop 順・`Vec` 連結・`data_len` 累積・`finish` backpatch・
複数回呼び出しをまたぐ出力 byte 列の位置対応を照合する local proof がなかった。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2 で実行した。生ログは
`normal-verification.log` に集約した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass（`cargo fmt --check` clean） |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 151 件を含む全対象テスト |
| `mise run test-formal` | 0 | Pass。formal_containers 8・formal_wav 11・pcm_nan_classification 3 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass |
| `mise exec -- prek run --all-files` | 0 | Pass（初回は biome が file を整形修正、修正後の再実行で Pass） |
| `mise run measure-formal-cost-smoke` | 0 | Pass（`cost-smoke.log`） |

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL
mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更して
いない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag
はなく、新規 proof には `kani::assume` input narrowing・fmt/alloc/IO stub がない
（`io::Cursor<Vec<u8>>` は実 `Write`/`Seek` impl を通す）。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=wav-writer-stream-order AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-writer-stream-order-proof/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary（pre-mutation） | pass | 5 proofs 全件 | 計 268113 ms | max 1942844 KiB |
| mutation | fail（期待どおり） | 5 proofs 全件 FAILED | 計 244662 ms | max 2070456 KiB |
| post-revert canonical | pass | 5 proofs 全件 | 計 292635 ms | max 1942716 KiB |

post-revert canonical lane の verdict は `kani-post-revert/verdict.json`、
raw log は `kani-post-revert/kani-*.txt` に各 `VERIFICATION:- SUCCESSFUL` がある。
proof ごとの post-revert 実測:

| harness | elapsed | max RSS |
| --- | ---: | ---: |
| `wav_writer_stream_order_s16_bounded_exact` | 70358 ms | 1682624 KiB |
| `wav_writer_stream_order_s24_bounded_exact` | 58419 ms | 1694520 KiB |
| `wav_writer_stream_order_s32_bounded_exact` | 65403 ms | 1801404 KiB |
| `wav_writer_stream_order_float32_bounded_exact` | 54521 ms | 1942716 KiB |
| `wav_writer_stream_order_float64_bounded_exact` | 43934 ms | 1366332 KiB |

設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす（最遅は s16 の 70358 ms、
最大 RSS は float32 の 1942716 KiB ≈ 1.94 GiB）。legacy `writer_round_trip_*`
whole-call proof（decode を含み 600–947 秒 timeout）とは保証範囲も計測条件も
異なり、速度比は算出しない。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `WavWriter::write_samples` の sample loop
順を反転する変更（`for &v in samples` → `for &v in samples.iter().rev()`）を
`mutation-writer-stream-order-reverse.diff` に記録した。これは encode 側
accumulation seam（sample loop の順序保存）を壊す defect であり、scalar helper
proof（`encode_pcm_*` を直接呼ぶ `wav-writer-integer-encode`/
`wav-writer-float-encode`）は影響を受けない。mutation lane では全 5 proof が
position 対応の wire byte 不一致で `VERIFICATION:- FAILED` となった
（`assertion failed: &out[start..start + WIDTH] == expected.as_slice()`、
`kani-mutation/kani-*.txt`）。

revert は `wav.rs.before-mutation`（= post-revert bytes）から復元し、
sha256 `3254af9ed45996ba18c746901ff2a39204028ac4057e6ef9694c9cc766f4182c`
で byte-for-byte 一致を確認した（`revert-check.txt`）。post-revert
canonical lane は上表のとおり Pass。

## Production seam と保証範囲

5 proof は production `WavWriter::new`/`write_samples`/`finish`、
`WavEncoding::encode_sample`、`encode_pcm_s16/s24/s32/f32/f64` を直接呼ぶ
合成 seam であり、固定 stereo 2 frame（4 samples、各全 `f64` bit pattern）
を 2 回の `write_samples` 呼び出しで流す。各 proof は出力 44 byte header
（`RIFF`/`WAVE`/`fmt `/format_tag/channels/sample_rate/byte_rate/
block_align/bits_per_sample/`data`/data_size）と data position i の
`WIDTH` byte を独立 oracle と照合する。oracle は production helper を
呼ばず、整数幅は `expected_sample::<WIDTH>`（writer_integer_proofs の
既存独立 oracle）を two's complement little-endian へ写像し、f64 は
`bits.to_le_bytes()` の bit 同一、f32 は非 NaN の正確な binary32 bit と
NaN 分類を使う。

証明しない領域: 任意 channel/frame 数・任意長 sample 列・任意長 stream、
`is_multiple_of`/`WavWriter::new` parameter/`finish` size-limit/pad byte の
error 経路、`W: Write + Seek` の Cursor 以外 backend、dynamic Vec
growth・allocation 一般・I/O error・diagnostics、writer/reader round-trip
合成・parser integration whole-call・公開 API 全体 no-panic、f32 NaN の
符号・payload・quiet bit 同一性。これらは residual NotRun scope として
ledger と coverage matrix に残す。

`al274-wav-selective-closure` の mutation/native ledger は、wav.rs の
source hash が本 slice で変わったため `mutation-check.mjs` の再実行と
native 5 task の再記録で現行 hash へ更新した（5 mutation 全て
detected + byte-for-byte revert、native 5 task 全て exit 0）。

## Cost comparison

| group | post-revert elapsed | max RSS | 備考 |
| --- | ---: | ---: | --- |
| `wav-writer-stream-order`（5 proofs） | 計 292635 ms | 1942716 KiB | 4 sample + WavWriter 合成。scalar encode group（計約 25–31 秒）より重いが budget 内 |
| `wav-writer-integer-encode`（3 proofs） | 計約 25–31 秒 | 約 320 MiB | scalar helper のみ。保証範囲が異なり速度比は算出しない |

## Coverage matrix

`build-matrix.mjs` に `wav-writer-stream-order` の groupMeta・
verdictPath・WAV-PCM-CONV-007 の allocation/connection/unproven override
更新を追加し、`validate-matrix.mjs` の期待値を canonical=192 / local=173 /
legacy=19 へ更新した。再生成結果: harnesses=192, local=173, legacy=19,
spike=12, proptest=14, deterministic=23, properties=30。
`validate-matrix` PASS、`measure-formal-cost-smoke` PASS（errors なし）。
WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 は Required/NotRun を維持し、
precision conversion: Pass・transparent same-format transfer: NotRun の
boundary 行も変更していない。

## NotRun / Unsupported / NotApplicable

- 任意 channel 数・任意 frame 数・任意長 sample 列・任意長 stream への
  一般化（固定 stereo 2 frame・4 sample・2 `write_samples` 呼び出し）。
- `write_samples` の `is_multiple_of` error 経路・`WavWriter::new` の
  parameter error（channels=0/rate=0/block_align/byte_rate overflow）・
  `finish` の `data_len` size limit error・pad byte 経路（本 domain の
  data_len は常に偶数）。
- `W: Write + Seek` の `io::Cursor<Vec<u8>>` 以外の backend・seek/write
  error 伝播。
- dynamic Vec growth・allocation 一般・I/O error・diagnostics。
- writer/reader round-trip 合成・parser integration whole-call・chunk
  scan・公開 API 全体 no-panic。
- f32 NaN の符号・payload・quiet bit 同一性（`as` cast の分類のみ）。
- WAV-PCM-CONV-007 の残 gap: arbitrary channel/frame count、arbitrary-length
  stream、symbolic fmt、parser integration whole-call、dynamic Vec decode。
  WAV-ROUNDTRIP-010 の公開無変換転送 API は Required/NotRun のまま。

これらは residual NotRun scope として ledger と coverage matrix に残す。

## RF 還元判定

WAV writer の sample loop 順序保存・little-endian 固定長 wire 連結・
`data_len` 累積と RIFF size backpatch は、chunked media writer で一般化
しうる arithmetic/order である。ただし現行契約には `WavWriter` の
`io::Write + Seek` backend、`WavEncoding` の 5 variant、44 byte RIFF
header、`data_len` の u64→u32 制約、`is_multiple_of(channels)` 検査、
既存 malformed reason 写像が結び付く。本 slice では Ruviform 側
ファイルや Issue を変更せず、候補と理由を PR 本文へ記録する。
ruviform#1015 の重複起票はしない。
