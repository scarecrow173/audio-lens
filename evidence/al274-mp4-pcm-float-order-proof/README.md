# MP4 PCM float stream ordering の証跡

対象は `audio-lens#274` の MP4-PCM-EXTRACT-007 C4/C5 のうち、固定 stereo/two-frame の Float32 / Float64 stream ordering。Property 全体は NotRun のまま。

- [検証境界](boundary-analysis.md) は入力域、独立 oracle、既存 scalar proof との接続、採用予算と保証外を定義する。
- [検証結果](verification.md) と [ledger](ledger.json) は実測値、コマンド、verdict を記録する。
- `kani-canonical/` は mutation 前、`kani-mutation/` は意図的な失敗、`kani-post-revert/` は採用 verdict の raw log を保持する。
- `kani-regression-float-conversion/` と `kani-regression-extraction/` は近傍、`native/` は Windows の hygiene/runtime、`mutation-revert/` は一時変更と復元照合の証跡。
- [環境](environment.txt) と [実行記録](actions.jsonl) は対象 base、ツール版、実行時刻を記録する。
- `pre-hook-captures.tar.xz` は hook が末尾空白・改行または JSON の書式を整えた 31 ファイルの整形前の bytes を保持する。展開せずに `tar -tJf pre-hook-captures.tar.xz` で一覧を確認できる。
