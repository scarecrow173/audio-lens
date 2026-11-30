# AL#127 ruviform `36867def` frozen baseline review 証跡

このディレクトリは、Issue #127 の frozen benchmark baseline review slice の証跡である。production code、test harness code、CI workflow、`Cargo.lock`、ruviform リポジトリは変更していない。

- 主証跡: [baseline-review.md](baseline-review.md)
- promotion に採用した未昇格 candidate: [baseline-candidate.json](baseline-candidate.json)
- 初回生成した採用しなかった candidate: [baseline-candidate-first.json](baseline-candidate-first.json)
- lane 実走ログ、抽出 summary、artifact fingerprint attribution: [lane-output/](lane-output/)

`baseline-candidate.json` と `baseline-candidate-first.json` は runbook どおり `approval: null` のまま残してある。pinned baseline 正本は `crates/al-service/benches/frozen/baseline.al257.json` であり、review 後に approval を記入して repin した。
