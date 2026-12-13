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
| final audit（初回 closeout） | 変更範囲、harness object 不変、count 不変、NaN 用語、baseline/cost-smoke 一致、禁止 file 非変更を確認 | 0 | Pass。初回 closeout 時点の監査。review correction 後の harness object 差分は下記 review audit を参照。[記録](./final-audit.log) |
| 軽量衛生 | `git diff --check`、`mise exec -- prek run --files`（ignore されない新規 evidence file） | 0 | Pass。初回 biome の format 反映後、最終 run は全 hook Pass。[記録](./prek.log) |
| Markdown 自己点検 | 表構造・判定語・相互参照・NaN residual 文言の目視 | 0 | Pass |


## Judge review correction lanes

PR #451 review で指摘された 4 件は、proof/production code に触れずに
docs/matrix/evidence の記述訂正で修正した。width8 の 556886 ms 未完了は
`kani-canary-k9w` の K=9 per-width storage lane、shape enum groups は
channels×frames≤8 grid のうち (2,2) を除く 19 shape、invalid-layout
variant matrix の decode_samples formal/exact 接続は Deferred、
WAV-ROUNDTRIP-010 required assurance は `Property Tested primary +
selective Bounded Exhaustive` を canonical とする。

| 検証 | コマンド・方法 | exit | 結果 |
| --- | --- | ---: | --- |
| matrix regeneration | `node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical=247 / local=228 / legacy=19 / spike=12 / proptest=14。[記録](./build-matrix.review-fix.log) |
| matrix regeneration determinism | 再生成前後 SHA-256 比較 | 0 | Pass。JSON `95711373dddfd4ba2301e1b986e9c4c24dfcb7ade01443612822a9b500489507`、Markdown `6649fd9067c0788611633be1aeb97396e95d5a11bc959f65ad3f69d6a8362d50` で再生成前後一致。[記録](./build-matrix-determinism.review-fix.log) |
| matrix validation | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=247 / local=228 / legacy=19 / spike_excluded=12 / proptest=14 / deterministic=23 / properties=30。[記録](./validate-matrix.review-fix.log) |
| script syntax | `mise exec -- node --check evidence/al274-kani-coverage-matrix/build-matrix.mjs` / `validate-matrix.mjs` | 0 | Pass。両 script exit 0。[記録](./node-check.review-fix.log) |
| cost-smoke | `mise run measure-formal-cost-smoke` | 0 | Pass。print-plan のみ（Kani 非実行）、111 groups・228 members・errors 0。[記録](./cost-smoke.review-fix.log) |
| format | `mise run fmt` | 0 | Pass。`cargo fmt --all -- --check` Pass。[記録](./fmt.review-fix.log) |
| factual propagation / consistency sweep | evidence/spec/skill tree で width8 K=12 誤帰属と shape enum all-20 誤帰属を検索し、matrix/spec/boundary/closeout の assurance 語彙と invalid-layout 分類を照合 | 0 | Pass。424 file scan、誤帰属 hit 0、required assurance/method/invalid-layout/shape ownership 一致。[記録](./fact-sweep.review-fix.log) |
| overclaim sweep | review correction diff 追加行を broad-assurance 語彙で照合 | 0 | Pass。追加行 78、pattern hit 13、overclaim 0。hit は bounded ownership、measured-infeasible、Deferred、Required/NotRun の限定文脈。[記録](./overclaim-sweep.review-fix.log) |
| final audit | 変更 path、禁止 file、matrix count、4 件の修正内容、overall NotRun を照合 | 0 | Pass。production/proof/runner/mise/Cargo/workflow 変更なし。[記録](./final-audit.review-fix.log) |
| 軽量衛生 | `git diff --check`、`mise exec -- prek run --files` | 0 | Pass。初回 biome/mixed-line-ending の format 反映後、最終 run は全 hook Pass。[記録](./prek.review-fix.log) |

Runtime Verification: NotRun。production runtime behavior を変更していないため。
Rust build/test lane: NotRun。production/test code を変更していないため。
Kani lane: NotRun。新規 proof harness を追加せず、runner も変更していないため。
controlled 228-member assurance pack 再測定: NotRun。closeout は再測定せず、selective lane の実測を合算しない。

matrix の harness identity と cost-smoke print-plan は HEAD baseline と一致し、
review correction での harness object 差分は
`wav_decode_samples_len_reject_bounded_exact` の unproven_scope における
width8 K=9 attribution 訂正だけである。したがって今回の matrix 変更は
runner/cost grouping semantics に影響しない。coverage matrix の count は
re-baseline していない。

NaN residual は「bit 同一性」ではなく precision conversion における
sign/payload/quiet bit の変化として統一した。この修正は WAV closeout と矛盾しない
汎用 PCM/MP4 文言にも及ぶが、MP4-PCM-EXTRACT-007 の verdict、proof scope、
runtime assurance は変更していない。transparent same-format transfer には
この residual を適用しない。

環境は [environment.txt](./environment.txt)、作業履歴は
[actions.jsonl](./actions.jsonl)、ledger は [ledger.json](./ledger.json) を参照。
