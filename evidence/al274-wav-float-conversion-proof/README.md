# WAV PCM float conversion scalar exact/classification proof evidence

Issue #274 の WAV-PCM-CONV-007 float32/float64 decode conversion subboundary slice。production `decode_samples` が呼ぶ IEEE float byte-to-f64 conversion を scalar helper へ抽出し、fixed byte width ごとの全 bit pattern について independent oracle と照合した。Issue #274 全体、WAV-PCM-CONV-007 Property 全体、writer encode、MP4/AVI residual を close する evidence ではない。

## verdict

- solver-cost spike: f32 solver 0.45607886 s / wall 6.92 s / max RSS 320296 KiB、f64 solver 0.15849112 s / wall 8.93 s / max RSS 313784 KiB。両方 `VERIFICATION:- SUCCESSFUL`、exit 0。timeout/OOM はなく canonical 採用可と判定。
- canonical final `wav-pcm-float-conversion`: pass、2/2、14.427 s、max RSS 317700 KiB。raw result は 2 proof とも `VERIFICATION:- SUCCESSFUL`。
- canonical pre-mutation: pass、2/2、5.683 s、max RSS 91324 KiB。
- mutation: lane exit 1 / verdict fail。f32 byte order reversal を `wav_pcm_float32_sample_exact` が `VERIFICATION:- FAILED` で検出。f64 は無関係に Pass。
- revert: byte-for-byte copy。SHA256 `51c6b8002a0979d6bc49eea858d5edd22ee1215b603a43c8584ecadc249907f6` が一致し、cmp exit 0。post-revert は pass 2/2、17.262 s、319908 KiB。
- regression: `wav-pcm-conversion` pass 4/4、`wav-pcm-layout` pass 1/1。
- Runtime Verification: 最終正規 mise lane は Pass。初回 `test al-media` は新規 unit regression の hex literal 桁誤りを検出し、test 期待値だけを修正した。

## proof boundary

proof 対象は production `decode_samples` の float arm から実際に呼ばれる private scalar helper `decode_wav_pcm_f32_sample` / `decode_wav_pcm_f64_sample` である。helper は allocation、diagnostic formatting、`Vec`、I/O を持たない。`kani::assume`、stub、proof-only production 置換、unwinding assertion 無効化はない。

input domain は fixed symbolic byte storage の全 bit patternで、input narrowing や exact-cover split は使わなかった。f64 は NaN payload/sign を含む wire bit exactnessを示す。f32 は非 NaN input の widened output bit exactnessを示し、NaN input では NaN classification のみを示す。f32 NaN sign/quiet bit/payload exactness は Rust semantics 上の保証外である。

## residual NotRun scope

f32 NaN payload/sign exact bit 保存、writer encode clamp/round/cast、data length/frame alignment、frame interleaving、sample loop ordering、Vec decode、chunk scan、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic、WAV-FMT-005、WAV-WRITER-009、MP4/AVI residual、完全 cost matrix、runner tactical redesign、Issue close は残る。

## files

`boundary-analysis.md`、`verification.md`、`ledger.json`、`actions.jsonl`、`spike-solver-cost/`、`kani-canonical/`、`kani-pre-mutation/`、`kani-mutation/`、`kani-post-revert/`、`mutation-revert/`、近傍 regression と `native/` logs を参照する。
