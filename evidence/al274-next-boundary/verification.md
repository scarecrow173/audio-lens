# 検証記録

対象は Windows x64 の docs/evidence-only slice。base は
`414d071aef1a00162a601381f11b9768d8f92fe5`（PR #442 merge
commit。`git fetch origin main` 済みで origin/main と一致を
確認）。

| 検証 | コマンド・方法 | exit | 結果 |
| --- | --- | ---: | --- |
| worktree setup | `mise run setup` | 0 | Pass。`apm install` が `apm.lock.yaml` を更新したため `git checkout` で復元（task 範囲外のため非コミット） |
| cost-smoke | `mise run measure-formal-cost-smoke` | 0 | Pass。print-plan のみ（Kani 非実行）、109 groups・errors:[]。[記録](./cost-smoke.log) |
| matrix validation | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=240 / local=221 / legacy=19 / spike_excluded=12 / proptest=14 / deterministic=23 / properties=30（既存 count 不変）。[記録](./validate-matrix.log) |
| 参照整合・JSON | boundary-analysis.md が参照する evidence/tools path 6 件の存在確認、cost-smoke.log の JSON parse | 0 | Pass |
| 軽量衛生 | `git diff --check`、`mise exec -- prek run --files`（新規 evidence file） | 0 | Pass |
| Markdown 自己点検 | 表構造・判定語・相互参照の目視 | 0 | Pass |

Runtime Verification: NotRun。Formal Verification: NotRun。
Rust build/test: NotRun。production/test/proof code・runner・
matrix・mise task を変更していないため、verify-workspace の
docs/evidence-only 基準により Rust lane 再実行は不要である。

cost/RSS 見積もりは PR #442 post-revert 実測（計 738389 ms・max
RSS 1474504 KiB）と slice19・MP4 wide の記録からの外挿であり、
実測ではない。実装 slice が踏襲する canary-first 計画を
[boundary-analysis.md](./boundary-analysis.md) §5 に固定した。
新規 proof は未実装のため Kani lane・`measure-formal-cost`
相当の重い対象は全て NotRun（理由: 対象が存在しない）。

環境は [environment.txt](./environment.txt)、作業履歴は
[actions.jsonl](./actions.jsonl)、ledger は [ledger.json](./ledger.json)
を参照。
