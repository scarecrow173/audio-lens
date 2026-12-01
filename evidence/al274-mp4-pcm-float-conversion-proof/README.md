# MP4 PCM float scalar conversion の検証証跡

MP4-PCM-EXTRACT-007 の float scalar conversion に限定する。`decode_pcm_bytes` から呼ばれる production helper の局所 proof 2 件は Pass、Property 全体と統合検証は NotRun。

- [境界設計](boundary-analysis.md)：入力領域、独立 oracle、採用条件、未証明領域。
- [検証結果](verification.md)：正規コマンド、測定値、mutation、復元、限定コスト比較。
- [台帳](ledger.json)・[実行履歴](actions.jsonl)・[環境](environment.txt)。
- `spike-solver-cost/` と `*-candidate/`：正式登録前の試行。`kani-canonical/` と `kani-mutation/`：正式 group。`kani-neighbor-*/`：近傍。各ディレクトリに lane verdict、コマンド結果、harness ログを格納。
- `mutation-revert/`：変更前、mutation 中、復元後の SHA-256。`native/`：Windows の正規検証。
- `recheck-main-45f5c1d/`：`origin/main` 更新取り込み後の最終検証。台帳と coverage matrix はこの実行を指す。
