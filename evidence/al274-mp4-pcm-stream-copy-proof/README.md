# evidence: MP4 PCM bounded sample-stream materialization/copy proof

Issue #274 の partial slice `feature/274-mp4-pcm-stream-copy-proof` の証跡。対象は MP4-PCM-EXTRACT-007 のうち、production `extract_sample_bytes` が所有する bounded sample-stream materialization/copy composition と first-error precedence である。MP4-PCM-EXTRACT-007 Property 全体の Pass 化ではない。

run id は `run_e9e66b833704`。

## 読む順番

1. [boundary-analysis.md](boundary-analysis.md): proof が所有する範囲、exact input domain、independent oracle、assume/stub 方針、未証明領域。
2. [verification.md](verification.md): Runtime/Formal Verification、per-proof verdict/elapsed/max RSS、mutation、byte-for-byte/full revert、post-revert lane、branch CI、NotRun/NotApplicable。
3. [ledger.json](ledger.json): property、proof verdict、cost、mutation、regression、residual scope の機械可読 ledger。
4. [cost-comparison.md](cost-comparison.md): 旧 whole-call/container proof、関連 regression、今回の proof family の限定 cost 比較。
5. [actions.jsonl](actions.jsonl): 実装・検証・mutation・同期判断の時系列。
6. [environment.txt](environment.txt): OS/toolchain/Kani/CBMC 環境。

## canonical evidence の扱い

canonical/post-revert lane は pass、mutation lane は意図どおり fail、regression group は passである。失敗した初回/第2回試行も削除せず保存し、verification.md と ledger.json に記録する。
