# WAV writer float encode の局所証明

WAV-PCM-CONV-007 の Float32 / Float64 スカラー変換だけを扱う。
要件・入力領域・oracle は [境界分析](boundary-analysis.md)、
実行条件・verdict・比較は [検証記録](verification.md) を参照する。
この proof は WAV-PCM-CONV-007 全体や WAV-WRITER-009 の Pass ではない。

- `spike-solver-cost/` と `kani-post-revert-candidate/` は canonical 登録前の候補試行。`run-candidate.mjs` は未登録の runner に対してのみ候補を追加し、ディスク上の runner は変更しない。
- `kani-mutation/` は意図的な失敗。適用した patch、SHA-256、完全復元の照合は `mutation-revert/` に記録する。
- `kani-canonical/` は完全復元後の正規実行。`kani-neighbor-*` は近傍回帰、`native/` は Windows 側の実行ログと exit code。
- `ledger.json` と `actions.jsonl` は結果と実行手順の機械可読記録。
