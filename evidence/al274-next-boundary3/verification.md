# 検証記録

対象は Windows x64 の docs/evidence-only slice（第 3 回
boundary analysis）。base は `af730105b3fd830e8a30a87c85a3815a91d19741`
（PR #449 merge 後の `origin/main`。fetch 後に HEAD と一致を確認）。

| 検証 | コマンド・方法 | exit | 結果 |
| --- | --- | ---: | --- |
| worktree setup | `mise run setup` | 0 | Pass。apm install、prek install、git lfs install/pull が完了。policy repository の read scope warning はあったが依存 install は成功。`apm.lock.yaml` に diff なし。[記録](./setup.log) |
| cost-smoke | `mise run measure-formal-cost-smoke` | 0 | Pass。print-plan のみ（Kani 非実行）、111 groups・228 members・errors 0。[記録](./cost-smoke.log) |
| matrix validation | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=247 / local=228 / legacy=19 / spike_excluded=12 / proptest=14 / deterministic=23 / properties=30（既存 count、変更なし）。[記録](./validate-matrix.log) |
| cost extrapolation | committed post-revert verdict.json を入力に sample-ratio 外挿を計算 | 0 | Pass。実測ではなく見積もり。[記録](./cost-estimate.txt) |
| 参照整合・JSON | ledger/actions/cost-smoke JSON parse、参照 evidence path の存在確認、Markdown 見出し構成確認 | 0 | Pass。[記録](./artifact-consistency.log) |
| 軽量衛生 | `git diff --cached --check`、`mise exec -- prek run --files`（ignore されない新規 evidence file） | 0 | Pass。`setup.log` は行末空白のみ正規化。[記録](./prek.log) |
| Markdown 自己点検 | 表構造・判定語・相互参照の目視 | 0 | Pass |

Runtime Verification: NotRun。Formal Verification: NotRun。
Rust build/test: NotRun。production/test/proof code・runner・
matrix・mise task を変更していないため、verify-workspace の
docs/evidence-only 基準により Rust lane 再実行は不要である。

cost/RSS 見積もりは PR #446（`wav-decode-shape-enum-wider`）
post-revert 実測（計 821644 ms・max RSS 1892828 KiB）からの
sample-ratio 外挿である。product 9..=10 fallback は max RSS
linear estimate 2756945 KiB（2.63 GiB）、10% nonlinear margin
込みで 3032640 KiB（2.89 GiB）、total elapsed scaled estimate
1196742 ms（約 19.9 分）と見積もった。wider float32 は
post-revert 270551 ms・canary 91982 ms で run-to-run spread が
大きいため、elapsed estimate は正確な予測として使わない。
判断は RSS ceiling・漸近 grid・production 分岐を増やさない
という限界効用に依存する。

PR #449 の measured-infeasible evidence（mono Ok-path K=12/10/9
timeout、RSS 約 22〜29 GiB、per-width storage でも width8 が
556886 ms 未完了・約 26 GiB、symbolic bounded len の slice
offset cost）と、MP4 len16 の 3944700 KiB、MP4 decode error
sweep の 4037336 KiB、AVI sampled 2-packet timeout を参照した。
これらは本 slice で再実行していない。新規 proof は未実装のため
Kani lane・`measure-formal-cost` 相当の重い対象は全て NotRun
（理由: 対象が存在しない）。

環境は [environment.txt](./environment.txt)、作業履歴は
[actions.jsonl](./actions.jsonl)、ledger は
[ledger.json](./ledger.json) を参照。
