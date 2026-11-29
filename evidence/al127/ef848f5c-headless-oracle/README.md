# AL#127 ruviform `ef848f5c` headless oracle 証跡

このディレクトリは、Issue #127 の evidence-only slice `ef848f5c-headless-oracle` の証跡である。production code、test、fixture、設定、docs は変更していない。

- 主証跡: [headless-oracle.md](headless-oracle.md)
- lane 実走ログと抽出 summary: [lane-output/](lane-output/)
- lane 実走補助 script: [run-headless-lanes.sh](run-headless-lanes.sh)
- frozen benchmark process の補助観測 script: [watch-frozen-process.ps1](watch-frozen-process.ps1)

`lane-output/*.log.txt` は実行出力の写しである。`bench-frozen.stdout.log.txt` は harness が出力した JSONL、`bench-frozen-summary.json` はその JSONL から抽出した読み出し用 summary である。`bench-frozen` は gate fail を隠さず、そのまま exit 1 として記録した。
