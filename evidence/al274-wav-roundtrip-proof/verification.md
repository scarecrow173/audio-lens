# 検証結果: WAV writer→reader round-trip proofs

基点は `91322e8e`（作業開始時の `origin/main`、PR #426 merge 後）。検証対象
SHA は implementation/proof commit（`test(formal)` commit）であり、evidence
commit は logs・audit metadata・参照のみを追加する。audit manifest は
evidence artifact の canonical committed blob bytes を SHA-256 で束縛し、
exact final PR head は push 後に PR 本文へ記録する（commit は自身の
commit id を含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定した。slice 選定の経緯とし
て、coverage matrix 監査で残 Required/NotRun のうち、C6 len65+
（RSS 約 4.8–5.5 GiB > 4 GiB budget で infeasible 確定済み）と
AVI-TIME-004 sampled 2-packet 合成（5 solver 全て 600 秒 timeout で
infeasible 確定済み）を除くと、WAV-ROUNDTRIP-010 が最小の coherent 前進
単位であることを確認した。直前 2 slice が `decode_samples` の
stream-order と `WavWriter::write_samples` の encode stream-order を
それぞれ固定 stereo 2 frame の bounded domain で所有したのに対し、
writer 出力を公開 reader entry `decode_wav` の parser plumbing
（`wav_layout` chunk walk・`parse_fmt`・`WavDataLayout`・body slice・
`decode_samples` dispatch・`decoded` field 写像）へ通す end-to-end の
値合成を照合する local proof がなかった。legacy `writer_round_trip_*`
whole-call proof は symbolic channels/rate + Vec samples の solver 負荷で
canonical timeout（観測 632–947 秒）により NotRun であり、本 slice は
その負荷を除いた bounded 分割である。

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
| `mise exec -- prek run --all-files` | 0 | Pass（初回は biome/whitespace hook が file を整形修正、修正後の再実行で Pass。`prek.log`） |
| `mise run measure-formal-cost-smoke` | 0 | Pass（`cost-smoke.log`、errors なし） |

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL
mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更して
いない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag
はなく、新規 proof には `kani::assume` input narrowing・fmt/alloc/IO stub がない
（`io::Cursor<Vec<u8>>`/`io::Cursor<&[u8]>` は実 `Write`/`Seek`/`Read` impl を通す）。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=wav-roundtrip AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-roundtrip-proof/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary（pre-mutation） | pass | 5 proofs 全件 | 計 438961 ms | max 3556412 KiB |
| mutation | fail（期待どおり） | 5 proofs 全件 FAILED | 計 210228 ms | max 1547840 KiB |
| post-revert canonical | pass | 5 proofs 全件 | 計 408719 ms | max 3556668 KiB |

post-revert canonical lane の verdict は `kani-post-revert/verdict.json`、
raw log は `kani-post-revert/kani-*.txt` に各 `VERIFICATION:- SUCCESSFUL` がある。
proof ごとの post-revert 実測:

| harness | domain | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `wav_roundtrip_pcm_s16_bounded_exact` | stereo 2 frame | 92638 ms | 3027644 KiB |
| `wav_roundtrip_pcm_s24_bounded_exact` | stereo 2 frame | 78856 ms | 3316796 KiB |
| `wav_roundtrip_pcm_s32_bounded_exact` | stereo 2 frame | 91752 ms | 3294652 KiB |
| `wav_roundtrip_float32_bounded_exact` | stereo 2 frame | 86171 ms | 3556668 KiB |
| `wav_roundtrip_float64_bounded_exact` | stereo 1 frame | 59302 ms | 2495164 KiB |

設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす（最遅は s16 の 92638 ms、
最大 RSS は float32 の 3556668 KiB ≈ 3.39 GiB）。

### f64 bound 縮小の記録

`wav_roundtrip_float64_bounded_exact` は stereo 2 frame（4 samples、実効
256 symbolic bit を全て保存）では 600 秒 budget を超過した。初回 group
canary と、NaN 分類 oracle へ変更した再試行（`kani-canary-f64-v2/`、
4 samples domain、`verdict.json` timeout 600000ms）の双方で timeout
となり、oracle 変更では解消しなかった。symbolic bit 数を半分の stereo
1 frame（2 samples、128 bit）へ下げると 47.8–59.3 秒・約 2.4 GiB で
Pass した（`kani-canary/`・`kani-post-revert/` の f64 raw log）。他
4 encoding は lossy 変換で実効 bit 数が小さいため stereo 2 frame を
維持する。f64 の 2 frame domain への拡張は solver cost の更なる構造
分割が必要であり、本 slice では扱わない（residual NotRun scope）。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `decode_wav` の body slice を
`&data[layout.data.data_offset as usize..data_end as usize]` から
`..(data_end - 1) as usize` へ 1 byte 狭める off-by-one を
`mutation-decode-wav-body-slice-short.diff` に記録した。これは
`decode_samples` の `is_multiple_of(frame_bytes)` 判定を全 encoding で
失敗させ、`decode_wav` が valid な writer 出力を `data chunk ends
mid-frame` で拒否する defect を作る。decode stream-order proof は
`decode_samples` を直接呼ぶためこの plumbing defect を観測できず、
writer stream-order proof は出力 byte を直接照合するため同様に観測
できない。**本 slice の round-trip proof のみが `decode_wav` の body
slice 経路を通るため、この mutation の検出は round-trip proof 群の
独自カバレッジを示す。**

mutation lane では全 5 proof が `decode_wav(...).expect(...)` の
`std::result::unwrap_failed`（panic）で `VERIFICATION:- FAILED` となった
（`kani-mutation/kani-*.txt`）。値 assert ではなく受理経路の破壊を
検出した。

revert は `wav.rs.before-mutation`（= post-revert bytes）から復元し、
sha256 `098cf1feedb9fd23afc97d030eb27cee7eb8eb80f0dec00001ea01b6cda2ee8a`
で byte-for-byte 一致を確認した（`revert-check.txt`）。post-revert
canonical lane は上表のとおり Pass。

## Production seam と保証範囲

5 proof は production `WavWriter::new`/`write_samples`/`finish`、
`WavEncoding::encode_sample`、`encode_pcm_*`、および公開 reader entry
`decode_wav`（`wav_layout`/`parse_fmt`/`WavDataLayout::new`/body
slice/`decoded`/`decode_samples`/`sample_layout`）を直接呼ぶ合成 seam
である。s16/s24/s32/f32 は固定 stereo 2 frame（4 samples、各全 `f64`
bit pattern）を channels=2 ごとの `write_samples` 呼び出しで 2 回流し、
f64 は stereo 1 frame（2 samples）を 1 回流す。各 proof は
`DecodedAudio` の `channels`/`sample_rate`/`bits_per_sample`/
`sample_format`/`codec`/`frames()`/`samples.len()` と `samples[i]` の
f64 bit pattern を独立 oracle の期待復号値と照合する。oracle は
production helper を呼ばず、整数幅は `expected_sample::<WIDTH>`
（writer_integer_proofs の既存独立 oracle）の整数値を `as f64` して
`.to_bits()`、f32 は `expected_f32_wire`（encode scalar oracle）の
wire bits を IEEE-754 一意 widening（`f64::from(f32::from_bits)`）で
`.to_bits()`、f64 は非 NaN で入力 bits と同一、f32・f64 の NaN 入力は
`None` で NaN 分類のみ断言する。

証明しない領域: 任意 channel/frame 数・任意長 sample 列・任意長
stream、`write_samples` の `is_multiple_of` error 経路・`WavWriter::new`
の parameter error・`finish` の size limit error・pad byte 経路、
`W: Write + Seek` の Cursor 以外 backend、reader 方向の任意 byte 列
入力（corruption/partial/unknown chunk 順序）、dynamic Vec
growth・allocation 一般・I/O error・diagnostics、公開無変換転送 API
（transparent same-format transfer）、parser integration whole-call、
公開 API 全体 no-panic、f32/f64 NaN の符号・payload・quiet bit
同一性、f64 の stereo 2 frame domain、PcmU8/PcmS8 writer。これらは
residual NotRun scope として ledger と coverage matrix に残す。

`al274-wav-selective-closure` の mutation/native ledger は、wav.rs の
source hash が本 slice で変わったため `mutation-check.mjs` の再実行と
native 5 task の再記録で現行 hash へ更新した（5 mutation 全て
detected + byte-for-byte revert、native 5 task 全て exit 0）。

## Cost comparison

| group | post-revert elapsed | max RSS | 備考 |
| --- | ---: | ---: | --- |
| `wav-roundtrip`（5 proofs） | 計 408719 ms | 3556668 KiB | writer+decode_wav 合成。decode stream-order（6 proof）や writer stream-order（5 proof）より重いが budget 内 |
| `wav-writer-stream-order`（5 proofs） | 計 292635 ms | 1942716 KiB | encode 側のみ。decode_wav plumbing 追加で約 1.4 倍の RSS |

## Coverage matrix

`build-matrix.mjs` に `wav-roundtrip` の groupMeta・verdictPath・
WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 の allocation/connection/
unproven override 更新を追加し、`validate-matrix.mjs` の期待値を
canonical=197 / local=178 / legacy=19 へ更新した。再生成結果:
harnesses=197, local=178, legacy=19, spike=12, proptest=14,
deterministic=23, properties=30。`validate-matrix` PASS、
`measure-formal-cost-smoke` PASS（errors なし）。WAV-PCM-CONV-007 /
WAV-ROUNDTRIP-010 は Required/NotRun を維持し、precision conversion:
Pass・transparent same-format transfer: NotRun の boundary 行も変更
していない。

## NotRun / Unsupported / NotApplicable

- 任意 channel 数・任意 frame 数・任意長 sample 列・任意長 stream への
  一般化（s16/s24/s32/f32 は固定 stereo 2 frame・4 sample、f64 は
  stereo 1 frame・2 sample）。
- f64 の stereo 2 frame（4 samples、256 symbolic bit）domain — 600 秒
  budget 超過で未証明（`kani-canary-f64-v2/` の timeout 記録）。
- `write_samples` の `is_multiple_of` error 経路・`WavWriter::new` の
  parameter error・`finish` の `data_len` size limit error・pad byte
  経路。
- `W: Write + Seek` の `io::Cursor` 以外 backend・seek/write error 伝播。
- reader 方向の任意 byte 列入力（corruption/partial/unknown chunk
  順序）。
- dynamic Vec growth・allocation 一般・I/O error・diagnostics。
- 公開無変換転送 API（transparent same-format transfer）の存在と接続
  （Required/NotRun のまま）。
- parser integration whole-call・公開 API 全体 no-panic。
- f32/f64 NaN の符号・payload・quiet bit 同一性（NaN 入力は分類のみ）。
- PcmU8/PcmS8 writer。
- WAV-PCM-CONV-007 の残 gap: arbitrary channel/frame count、
  arbitrary-length stream、symbolic fmt、parser integration
  whole-call、dynamic Vec decode。WAV-ROUNDTRIP-010 の公開無変換転送
  API は Required/NotRun のまま。

これらは residual NotRun scope として ledger と coverage matrix に残す。

## RF 還元判定

WAV writer→reader の RIFF/WAVE round-trip は、chunked media
container の encode/decode 対称性として Ruviform で一般化しうるが、
現行契約には `WavWriter` の `io::Write + Seek` backend、`WavEncoding`
の 5 variant、44 byte RIFF header、`decode_wav` の chunk walk/fmt
parse/data layout/body slice、`DecodedAudio` の f64 sample 表現、
NaN 分類境界が結び付く。本 slice では Ruviform 側ファイルや Issue を
変更せず、候補と理由を PR 本文へ記録する。ruviform#1015 の重複起票は
しない。
