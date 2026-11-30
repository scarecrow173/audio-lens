# WAV PCM integer conversion scalar exact proof evidence

Issue #274 の WAV-PCM-CONV-007 integer conversion subboundary slice。production `decode_samples` が呼ぶ u8 unsigned offset binary と s16/s24/s32 little-endian signed integer conversion を scalar helper へ抽出し、fixed byte width ごとの全 bit pattern が独立 oracle と bit-exact に一致することを Kani で検証した。Issue #274 全体、WAV-PCM-CONV-007 Property 全体、float conversion、writer encode、MP4/AVI residual を close する evidence ではない。

## verdict

- canonical post-revert `wav-pcm-conversion`: pass、4/4、25.610 s、max RSS 320196 KiB。raw result は 4 proof とも `VERIFICATION:- SUCCESSFUL`。
- canonical pre-mutation: pass、4/4、31.093 s、max RSS 320680 KiB（`kani-pre-mutation/`）。
- mutation: lane exit 1 / verdict fail。24-bit sign extension 除去を `wav_pcm_integer_sample_width24_exact` が `VERIFICATION:- FAILED` で検出。width8/16/32 は無関係に Pass。
- revert: byte-for-byte copy。SHA256 `6cf1f4d22acb65a55aa989ac6575fdb9079328d09993b2923c6d7f91d828adc1` が一致し、cmp exit 0。
- regression: `wav-pcm-layout` pass 1/1、`wav-range` pass 2/2。
- Runtime Verification: 正規 mise lane は `verification.md` と `native/` を参照。

## proof boundary

proof 対象は production `decode_samples` の integer arm から実際に呼ばれる 4 個の private scalar helper `decode_wav_pcm_u8_sample` / `decode_wav_pcm_s16_sample` / `decode_wav_pcm_s24_sample` / `decode_wav_pcm_s32_sample` である。helper は `String` allocation、diagnostic formatting、`Vec`、I/O を持たない。`kani::assume`、fmt/alloc/IO stub、proof-only production 置換、unwinding assertion 無効化はない。

input domain は width ごとの fixed symbolic byte storage の全 bit pattern であり、input narrowing や exact-cover split は使わなかった。oracle は production の endian conversion/sign extension を写さず、bit/weight 演算から unsigned magnitude、符号、offset を構成する。

## residual NotRun scope

float32/float64 conversion、writer encode clamp/round/cast、data length/frame alignment、frame interleaving、sample loop ordering、Vec decode、chunk scan、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic、WAV-FMT-005、WAV-WRITER-009、MP4/AVI residual、完全 cost matrix、runner tactical redesign、Issue close は残る。

## files

- `boundary-analysis.md`: 実装前 boundary/domain/oracle/residual と実測による境界確定。
- `verification.md`: Runtime/Formal/mutation/revert/regression verification。
- `ledger.json`: machine-readable verdict/cost/evidence index。
- `actions.jsonl`: 判断、mutation/revert、再実行記録。
- `kani-canonical/`, `kani-pre-mutation/`, `kani-mutation/`: verdict JSON と raw Kani logs。
- `mutation-revert/`: byte-for-byte revert の SHA256/cmp 記録。
- `native/`: runtime verification logs。
