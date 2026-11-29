# evidence: MP4 PCM scalar extraction / integer conversion proof

Issue #274 の partial slice `feature/274-mp4-pcm-extraction-proof` の証跡。対象は MP4-PCM-EXTRACT-007 のうち、production `extract_sample_bytes` の sample byte range 判定と production `decode_pcm_bytes` の integer PCM 1 sample fixed-width conversionである。MP4-PCM-EXTRACT-007 Property 全体の Pass 化ではない。

## 読む順番

1. [boundary-analysis.md](boundary-analysis.md): proof が所有する範囲、production seam、exact input domain、coverage matrix、assume/stub 方針、未証明領域。
2. [verification.md](verification.md): Runtime/Formal Verification、per-proof verdict/elapsed/max RSS、mutation、byte-for-byte/full revert、post-revert lane、branch CI、NotRun/NotApplicable。
3. [ledger.json](ledger.json): property、proof verdict、cost、mutation、regression、residual scope の機械可読 ledger。
4. [cost-comparison.md](cost-comparison.md): 旧 whole-call/container proof、関連 regression、今回の proof family の限定 cost 比較。
5. [actions.jsonl](actions.jsonl): dirty worktree 整理、post-revert lane、検証、branch CI、同期判断の時系列。
6. [environment.txt](environment.txt): OS/toolchain/Kani/CBMC 環境。

## 主な raw evidence

- Required canonical lane: `kani-canonical/verdict.json` と `kani-canonical/kani-mp4_*.txt`。初回の clean production に対する 5/5 pass evidence。
- Post-revert canonical lane: `kani-post-revert/verdict.json` と `kani-post-revert/kani-mp4_*.txt`。dirty mutation を復元した後の再実走であり、Completion Gate 修正後の正本 canonical evidence。
- Mutation lane: `kani-mutation/verdict.json` と `kani-mutation/kani-mp4_*.txt`。unsigned centering subtraction 除去を 4 件の integer conversion proof が検出した evidence。
- Supplemental mutation rerun: `kani-mutation-rerun/`。dirty worktree に残っていた mutation 状態を分類した際の再確認 evidenceであり、canonical evidence としては使わない。
- Regression lane: `kani-mp4-table-chunk-map-regression/`、`kani-mp4-pcm-declaration-regression/`、`kani-mp4-scan-regression/`、`kani-mp4-avi-boundary-regression/`。PR head committed evidence で Pass のため、Gate 修正では再実行していない。
- Runtime/hygiene: `native/`。
- Branch CI read-only check: `native/gh-run-list.txt`。workflow trigger の read-only 確認は `native/ci-workflow-trigger.txt`。
- PR #281 read-only check: `native/pr281-readonly-check.txt`。checkout・更新・push・comment・merge・rebase はしていない。
- Dirty worktree 整理: `dirty-worktree-20261129/`。production mutation diff と非 canonical の cached pass logs を隔離保存し、raw log は削除していない。

## canonical evidence の扱い

`dirty-worktree-20261129/kani-canonical-cached-rerun/` は未コミットで残っていた pass logs を保存したもので、canonical evidence として使わない。正式な post-revert evidence は `kani-post-revert/`、mutation detection の正本は `kani-mutation/`、byte-for-byte/full revert の記録は `mp4.rs.before-mutation` と各 `mp4.rs.*.sha256` にある。

失敗・timeout・not_run・abort・再試行を削除していない。Windows 全体 fmt の `os error 206` は今回発生していない。
