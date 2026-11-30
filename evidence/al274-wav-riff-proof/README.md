# WAV RIFF size/input length proof evidence

Issue #274 の WAV-RIFF-002 slice。production `wav_layout` が呼ぶ scalar pure helper `riff_size_matches_file_len` に対し、full u32 RIFF size/full u64 file length の valid/invalid exact complement を Kani で検証する。Issue #274 全体や WAV parser 全体を close する evidence ではない。

## verdict

- canonical post-revert `wav-riff`: pass、1/1、5.867 s、max RSS 257712 KiB。raw result は `VERIFICATION:- SUCCESSFUL`。
- canonical pre-mutation: pass、1/1、8.795 s、max RSS 311532 KiB（`kani-pre-mutation/`）。
- mutation: lane exit 1 / verdict fail。subtraction offset を `8` から `7` へ壊す mutation を `wav_riff_size_file_len_exact` が `VERIFICATION:- FAILED` で検出。
- revert: byte-for-byte copy。SHA256 `72bd87a8d00e8d63e3359466a9ddf52d6fbe1bf74e5aee4817b9407cdeb6df0b` が一致し、cmp exit 0。
- regression: `wav-chunk-scan` pass 2/2、`wav-range` pass 2/2。
- Runtime Verification: 正規 mise laneの結果は `verification.md` と `native/` を参照。

## proof boundary

`riff_size_matches_file_len` は production `wav_layout` から実際に呼ばれる private pure helper で、最小 header length、checked subtraction、`riff_size == file_len - 8` の accept/reject complementだけを持つ。`kani::assume`、fmt/alloc/IO stub、proof-only production 置換、unwinding assertion 無効化はない。

## residual NotRun scope

signature/read/seek、chunk scan、fmt/data chunk semantics、PCM layout/conversion/decode、diagnostics、I/O、allocation、公開 API 全体 no-panic、dynamic arbitrary length parser integration、WAV-FMT-005、WAV-PCM-LAYOUT-006、WAV-PCM-CONV-007、WAV-WRITER-009、MP4/AVI residual、完全 cost matrix、Issue close は残る。

## files

- `boundary-analysis.md`: 実装前 boundary/domain/oracle/residual と実測による境界確定。
- `verification.md`: Runtime/Formal/mutation/revert/regression verification。
- `ledger.json`: machine-readable verdict/cost/evidence index。
- `actions.jsonl`: 判断、mutation/revert、再実行記録。
- `kani-canonical/`, `kani-pre-mutation/`, `kani-mutation/`: verdict JSON と raw Kani logs。
- `mutation-revert/`: byte-for-byte revert の SHA256/cmp 記録。
- `native/`: runtime verification logs。
