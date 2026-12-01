# MP4-PCM-EXTRACT-007 境界設計の証跡

Issue `#274` の部分対応。基準は取得後の `origin/main` `968caa96d6f45a68dc26e0fb66dc1373147dc813` で、PR #327 の MP4 float scalar proof を含む。本変更の成果は Required な接続条件の定義であり、新規 proof や Property 全体の Pass ではない。

- [境界と契約判定](boundary-analysis.md)：C1–C6、検証手法の分担、f32 NaN の Accepted residual。
- [完全 cost matrix の設計](../al274-kani-coverage-matrix/cost-matrix-design.md) と [現行集計](../al274-kani-coverage-matrix/cost-comparison.md)：観測・未計測・比較不能の区別。
- [実行結果](verification.md)、[実行・判断ログ](actions.jsonl)、[台帳](ledger.json)、[実行環境](environment.txt)。

AVI residual、MP4-TABLE-005、WAV-WRITER-009、4+ entries・任意長 Vec・multi-chunk・parser integration の直接 proof 実装、runner/Daily の戦術設計、Required 検証の実走完遂、Issue close は後続とする。docs index は範囲外のため統合時に Coordinator が整備する。
