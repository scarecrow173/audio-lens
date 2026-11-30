# WAV PCM layout scalar validation proof evidence

Issue #274 の WAV-PCM-LAYOUT-006 slice。production `sample_layout` が呼ぶ scalar helper `validate_wav_sample_layout` に対し、full u16/u16/u16/u32/u32/u16 scalar domain で supported/unsupported/malformed の accept/reject exact complement を Kani で検証した。Issue #274 全体、WAV parser 全体、PCM conversion、MP4/AVI residual を close する evidence ではない。

## verdict

- canonical post-revert `wav-pcm-layout`: pass、1/1、12.699 s、max RSS 259864 KiB。raw result は `VERIFICATION:- SUCCESSFUL`。
- canonical pre-mutation: pass、1/1、16.574 s、max RSS 337520 KiB（`kani-pre-mutation/`）。
- mutation: lane exit 1 / verdict fail。byte_rate equality 判定を反転する mutation を `wav_pcm_layout_validation_exact` が `VERIFICATION:- FAILED` で検出。
- revert: byte-for-byte copy。SHA256 `1340a08034dafcb28c4a0a82a0862f2d4ad322e82e75be0fa716d55423d2b6d3` が一致し、cmp exit 0。
- regression: `wav-riff` pass 1/1、`wav-chunk-scan` pass 2/2、`wav-range` pass 2/2。
- Runtime Verification: 正規 mise laneの結果は `verification.md` と `native/` を参照。

## proof boundary

`validate_wav_sample_layout` は production `sample_layout` から実際に呼ばれる private scalar helperで、supported matrix、zero gate、block_align equality、byte_rate equality だけを持つ。`kani::assume`、fmt/alloc/IO stub、proof-only production 置換、unwinding assertion 無効化はない。`sample_layout` は compact error reason を既存 `MediaError` message へ写像し、error kind/message/precedence を変えない。

## residual NotRun scope

data length/frame alignment、PCM conversion、Vec decode、chunk scan、fmt/data presence/order、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic、writer round-trip、WAV-FMT-005、WAV-PCM-CONV-007、WAV-WRITER-009、MP4/AVI residual、完全 cost matrix、Issue close は残る。

## files

- `boundary-analysis.md`: 実装前 boundary/domain/oracle/residual と実測による境界確定。
- `verification.md`: Runtime/Formal/mutation/revert/regression verification。
- `ledger.json`: machine-readable verdict/cost/evidence index。
- `actions.jsonl`: 判断、mutation/revert、再実行記録。
- `kani-canonical/`, `kani-pre-mutation/`, `kani-mutation/`: verdict JSON と raw Kani logs。
- `mutation-revert/`: byte-for-byte revert の SHA256/cmp 記録。
- `native/`: runtime verification logs。
