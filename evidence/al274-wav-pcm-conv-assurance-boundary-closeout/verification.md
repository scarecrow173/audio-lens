# 検証記録

対象は Windows x64 の docs/matrix/evidence closeout slice
`wav-pcm-conv-assurance-boundary-closeout`。base は
`4a1261dd21b77c55e5ee49bdd43edfc1afb98527`（PR #450 merge 後の
`origin/main`。fetch 後に HEAD と一致を確認）。この slice は proof を
追加せず、runtime assurance を増やさない。

| 検証 | コマンド・方法 | exit | 結果 |
| --- | --- | ---: | --- |
| format | `mise run fmt` | 0 | Pass。`cargo fmt --all -- --check` Pass。[記録](./fmt.log) |
| cost-smoke | `mise run measure-formal-cost-smoke` | 0 | Pass。print-plan のみ（Kani 非実行）、111 groups・228 members・errors 0。変更前 baseline と byte-identical。[記録](./cost-smoke.log) |
| matrix validation | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=247 / local=228 / legacy=19 / spike_excluded=12 / proptest=14 / deterministic=23 / properties=30。[記録](./validate-matrix.log) |
| script syntax | `mise exec -- node --check evidence/al274-kani-coverage-matrix/build-matrix.mjs` / `validate-matrix.mjs` | 0 | Pass。変更した両 script が exit 0。[記録](./node-check.log) |
| matrix regeneration | `node evidence/al274-kani-coverage-matrix/build-matrix.mjs` 前後の SHA-256 比較 | 0 | Pass。coverage-matrix.json/md が再生成前後で一致し、generator との drift がない。[記録](./build-matrix-determinism.log) |
| overclaim sweep | 変更 file の追加行と closeout.md を broad-assurance 語彙で照合 | 0 | Pass。追加行 542、pattern hit 20、overclaim 0。hit は bounded scope 明示または measured-infeasible/Deferred/NotRun の否定文脈。[記録](./overclaim-sweep.log) |
| 参照整合・JSON | matrix counts、closeout key、evidence path、actions/ledger JSON parse、cost-smoke count、temp file 不在を確認 | 0 | Pass。[記録](./artifact-consistency.log) |
| final audit | 変更範囲、harness object 不変、count 不変、NaN 用語、baseline/cost-smoke 一致、禁止 file 非変更を確認 | 0 | Pass。[記録](./final-audit.log) |
| 軽量衛生 | `git diff --check`、`mise exec -- prek run --files`（ignore されない新規 evidence file） | 0 | Pass。初回 biome の format 反映後、最終 run は全 hook Pass。[記録](./prek.log) |
| Markdown 自己点検 | 表構造・判定語・相互参照・NaN residual 文言の目視 | 0 | Pass |

Runtime Verification: NotRun。production runtime behavior を変更していないため。
Rust build/test lane: NotRun。production/test code を変更していないため。
Kani lane: NotRun。新規 proof harness を追加せず、runner も変更していないため。
controlled 228-member assurance pack 再測定: NotRun。closeout は再測定せず、selective lane の実測を合算しない。

matrix の harness object は HEAD baseline と全件一致し、cost-smoke print-plan は
変更前 baseline と byte-identical である。したがって今回の matrix 変更は
runner/cost grouping semantics に影響しない。coverage matrix の count は
re-baseline していない。

NaN residual は「bit 同一性」ではなく precision conversion における
sign/payload/quiet bit の変化として統一した。この修正は WAV closeout と矛盾しない
汎用 PCM/MP4 文言にも及ぶが、MP4-PCM-EXTRACT-007 の verdict、proof scope、
runtime assurance は変更していない。transparent same-format transfer には
この residual を適用しない。

環境は [environment.txt](./environment.txt)、作業履歴は
[actions.jsonl](./actions.jsonl)、ledger は [ledger.json](./ledger.json) を参照。
