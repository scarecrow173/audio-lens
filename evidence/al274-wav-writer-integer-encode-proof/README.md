# WAV writer integer encode scalar proof

Issue #274 のうち、WAV-PCM-CONV-007 の S16/S24/S32 writer scalar だけを対象とする。
全 `f64` bit pattern に対する変換後の wire byte exactness は 3/3 Pass。
WAV-PCM-CONV-007 Property 全体は NotRun のままとする。

- [境界・oracle](boundary-analysis.md)
- [検証・コスト・未証明範囲](verification.md)
- [機械可読 ledger](ledger.json) と [実行記録](actions.jsonl)
- [実行環境](environment.txt)、[候補試行](spike-solver-cost/)、
  [正規 post-revert](kani-canonical/)、[mutation](kani-mutation/)、
  [バイト単位の復帰記録](mutation-revert/)
