# MP4 PCM decode validation/order proof evidence

Issue #274 の MP4-PCM-EXTRACT-007 partial slice。production `decode_pcm_bytes` が所有する mid-sample/mid-frame validation composition と、fixed stereo/two-frame integer stream における ordering/interleaving を検証する。MP4-PCM-EXTRACT-007 Property 全体や Issue #274 全体を close する evidence ではない。

## verdict

- canonical `mp4-pcm-decode`: pass、5/5、84.794 s、max RSS 507316 KiB。
- post-revert `mp4-pcm-decode`: pass、5/5、89.121 s、max RSS 507660 KiB。
- mutation: lane exit 1 / verdict fail。validation frame stride を `width` へ縮める mutation を `mp4_decode_pcm_validation_bounded_exact` が `VERIFICATION:- FAILED` で検出。4 件の stream proof は aligned input のみを使うため Pass したが、これは検出証拠に使わない。
- regression: `mp4-pcm-extraction` pass 5/5、38.005 s、max RSS 432664 KiB。`mp4-pcm-stream-copy` pass 2/2、192.814 s、max RSS 3526952 KiB。
- Runtime Verification: fmt/check/lint/test/test-formal、runner syntax、matrix validator はすべて exit 0。

## proof boundary

`pcm_decode_validation` は production `decode_pcm_bytes` から実際に呼ばれる private pure seam で、unsupported width、mid-sample、mid-frame、accept(width) を返す。validation proof は full bool/u16 scalar axis と 8 structural representative data length の exact complement を independent u128 oracle と照合する。zero channel では zero length accept、positive length mid-frame という private seam の現行契約を明示する。

stream ordering proof は width ごとに 2 channel/2 frame/4 sample の integer stream で production `decode_pcm_bytes` を直接呼び、output index `frame * channels + channel`、wire byte offset、endianness、signed/unsigned-offset を独立 oracle と照合する。byte alphabet は `{00,01,7f,80,fe,ff,55,aa}`。`kani::assume`、fmt/alloc/IO stub、proof-only production 置換、unwinding assertion 無効化はない。

## residual NotRun scope

MP4-PCM-EXTRACT-007 Property 全体、mono/3+ channel、1/3+ frame、任意長/大容量 stream、任意 byte alphabet の ordering、4+ entry stream-copy、multi-chunk end-to-end materialization、float32/float64 conversion bit-exactness、parser integration、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic、runner/Daily tactical redesign、WAV/AVI residual、完全 cost matrix、Issue close は残る。

## files

- `boundary-analysis.md`: 実装前 boundary/domain/oracle/residual と実測による境界確定。
- `verification.md`: Runtime/Formal/mutation/revert/regression/CI verification。
- `ledger.json`: machine-readable verdict/cost/evidence index。
- `cost-comparison.md`: 限定 cost 比較と solver cost cliff。
- `actions.jsonl`: 判断、失敗、mutation/revert、再実行記録。
- `kani-canonical/`, `kani-mutation/`, `kani-post-revert/`, `kani-regression-extraction/`, `kani-regression-stream-copy/`: verdict JSON と raw Kani logs。
- `mutation-revert/`: byte-for-byte revert の SHA256/cmp 記録。
