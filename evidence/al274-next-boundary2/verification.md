# 検証記録

対象は Windows x64 の docs/evidence-only slice（第 2 回
boundary analysis）。base は `cb618eadbac79079a7017c35d0765a5e41cd4606`
（PR #446 merge commit。`git fetch origin main` 済みで
origin/main と一致を確認）。

| 検証 | コマンド・方法 | exit | 結果 |
| --- | --- | ---: | --- |
| worktree setup | `mise run setup` | 0 | Pass。`apm install` が `apm.lock.yaml` を更新したため `git checkout` で復元（task 範囲外のため非コミット） |
| cost-smoke | `mise run measure-formal-cost-smoke` | 0 | Pass。print-plan のみ（Kani 非実行）、110 groups・227 members・errors:[]。[記録](./cost-smoke.log) |
| matrix validation | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=246 / local=227 / legacy=19 / spike_excluded=12 / proptest=14 / deterministic=23 / properties=30（PR #446 反映後の既存 count、変更なし）。[記録](./validate-matrix.log) |
| 参照整合・JSON | boundary-analysis.md が参照する evidence/tools path の存在確認、cost-smoke.log の JSON parse | 0 | Pass |
| 軽量衛生 | `git diff --check`、`mise exec -- prek run --files`（新規 evidence file） | 0 | Pass |
| Markdown 自己点検 | 表構造・判定語・相互参照の目視 | 0 | Pass |

Runtime Verification: NotRun。Formal Verification: NotRun。
Rust build/test: NotRun。production/test/proof code・runner・
matrix・mise task を変更していないため、verify-workspace の
docs/evidence-only 基準により Rust lane 再実行は不要である。

cost/RSS 見積もりは PR #446（`wav-decode-shape-enum-wider`）
post-revert 実測（計 821644 ms・max RSS 1892828 KiB）と
PR #442（wide）・slice19 の記録、および MP4 C6
bounded-length symbolic-length 実測（len16: 246519ms /
3944700KiB）からの外挿・類推であり、実測ではない。
採用候補の bounded symbolic data length は本 repo で未実測
pattern のため feasibility は canary でしか確定できず、
実装 slice が踏襲する canary-first・縮小 ladder 計画を
[boundary-analysis.md](./boundary-analysis.md) §4.3・§5
に固定した。新規 proof は未実装のため Kani lane・
`measure-formal-cost` 相当の重い対象は全て NotRun
（理由: 対象が存在しない）。

環境は [environment.txt](./environment.txt)、作業履歴は
[actions.jsonl](./actions.jsonl)、ledger は
[ledger.json](./ledger.json) を参照。
