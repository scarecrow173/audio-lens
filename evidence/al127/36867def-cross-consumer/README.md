# AL#127 fixed tuple cross-consumer evidence 証跡

このディレクトリは、Issue #127 の aligned tuple cross-consumer evidence slice の証跡である。production code、test harness code、CI workflow、`Cargo.toml`、`Cargo.lock`、`mise.toml`、ruviform/synvelis リポジトリは変更していない。

- 主証跡: [cross-consumer-evidence.md](cross-consumer-evidence.md)
- consumer-verify artifact: [artifacts/](artifacts/)
- workflow/run metadata、foreground watch capture、lane outcome 集約、local lane log: [lane-output/](lane-output/)
- artifact 集約 script: [summarize-consumer-evidence.mjs](summarize-consumer-evidence.mjs)
- local lane 実行 script: [run-local-lanes.sh](run-local-lanes.sh)
