# AVI-PCM-005 の検証結果

Sync Commit は `952ee405cee0de63f02abf3739b4df548a3aeaa6`。実装、harness、
native fixture、runner を含む。ベースは `8819c373ca167a83d776003cd0f3f49ed8ed1b9e`。
ローカル結果は変更範囲の検証に対応する。統合検証は merge 後の main SHA の
CI 証拠で判定する。

## Runtime Verification

Windows x64、mise 2026.11.2、rustc 1.99.1。空 wb mutation の復元後に実行した。
各コマンドの出力は [runtime.txt](runtime.txt) に記録した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass、unit 151 件と integration/doc suites |
| `mise run test-formal` | 0 | Pass、`formal_containers` 8 件と `formal_wav` 11 件 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass、[生成・照合ログ](matrix.txt) |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass、111 canonical／92 local／19 legacy／12 spike excluded |
| `mise exec -- prek run --all-files` | 0 | Pass、[最終ログ](prek.txt) |

prek が新規の実行ログを行末・JSON 書式について整形した。
最終 verdict と観測値は整形後に matrix と照合した。

## Formal Verification

Windows から Ubuntu WSL2 の Kani 0.68.0 / CBMC 6.11.0 を使用した。
各 group の実行は逐次で、`AL_KANI_TIMEOUT_MS=600000` と
`AL_KANI_LOG_DIR` を設定して `mise run test-formal-kani` を使う。
ピーク RSS は GNU time の per-harness 最大値、wall time は Windows 側の
probe と WSLへの転送を含む。unwinding assertions は有効。

初回は symbolic slice と診断の展開で symex の時間とメモリが伸びたため、
実行中の3 harness を個別に SIGTERM で終了した。runner の exit 1 と
`VERIFICATION:- FAILED` は中断を含む。製品反例として数えない。
[初回 verdict](kani-initial/verdict.json) には中断までの時間と RSS がある。
成功系は幅と stream 位置を別の制御分岐から呼び、proof 検査の
失敗メッセージを固定文字列にした。次の [試行](kani-candidate/verdict.json)
では整数と float が成功し、優先順位の結合された slice が symex で
長時間処理を続けたため中断した。優先順位も format 長と packet の有無を
個別の呼び出しに分け、5 × 3 × 2 の入力領域を維持した。
展開64の [試行](kani-precedence-candidate/verdict.json) と展開20の
[試行](kani-precedence-bounded/verdict.json) は symex 中に中断した。
優先順位を `strf` の長さで二分した [試行](kani-over-budget/verdict.json)
では、一方が4 GiB を超えた。非空の payload と短い宣言を含む
[固定ケース試行](kani-fixed-candidates/verdict.json) も中断した。
最終版は空の `wb` と不正な `strf` の競合、および stream がない
場合を proof に残した。非空 payload の異常は実パーサーの native oracle
へ移し、この領域の形式的検証は **NotRun** とした。
優先順位の4通りは同じ呼び出しで slice を切り替える方式を
[中断](kani-empty-check/verdict.json)し、各形状を直接呼び出した。
最終版の展開は整数と float が18、優先順位が5で、unwinding assertions
は全試行で有効。

復元後の `avi-pcm-integration` は exit 0。3 harness が予算内に完了し、
各 log の `VERIFICATION:- SUCCESSFUL` と runner の `pass` を照合した。
Wall は 96268 ms、elapsed 合計 93631 ms、ピーク RSS は 1057056 KiB。
[コマンド結果](kani-post-revert-command.txt) と [verdict](kani/verdict.json) を参照。

| Harness | Elapsed ms | 最大 RSS KiB |
| --- | ---: | ---: |
| 整数の接続 | 56388 | 1057056 |
| float の接続 | 27393 | 593468 |
| 空 `wb` と `strf` の優先 | 9850 | 541812 |

近傍 group の canonical 再実行はすべて Ubuntu WSL2 で exit 0。
[コマンド実行記録](kani-final-command.txt) の先頭行は予算超過 trial、
後続4行の実行単位が近傍回帰である。

| Group | Proof 数 | Wall ms | Elapsed ms | 最大 RSS KiB | 結果 |
| --- | ---: | ---: | ---: | ---: | --- |
| [avi-wb-concatenation](kani/avi-wb-concatenation/verdict.json) | 1 | 36343 | 33958 | 823228 | Pass |
| [avi-strf-audio-declaration](kani/avi-strf-audio-declaration/verdict.json) | 1 | 8445 | 6095 | 328016 | Pass |
| [avi-stream-kind](kani/avi-stream-kind/verdict.json) | 1 | 17865 | 15737 | 499732 | Pass |
| [wav-pcm-layout](kani/wav-pcm-layout/verdict.json) | 1 | 14697 | 12523 | 336288 | Pass |

## Mutation と復元

`decode_first_avi_audio` の空 `wb` の guard を一時的に無効化して
`mise run test-formal` を実行した。Windows で exit 101。
新規 deterministic oracle は「空 `wb` が先に失敗する」という期待に対し
`strf` の長さエラーを検出し、既存の AVI round-trip と partial ingest
proptest も失敗した。元の bytes を書き戻し、前後の SHA-256 が一致した。
変異による proptest seed の追記も復元した。
[差分](mutation-empty-wb.diff) と [結果](mutation-empty-wb.txt) を参照。
同じ mutation の Kani 試行は symex 中に中断した。

空 `wb` の `InputUnavailable` を `Malformed` へ変える独立 mutation は
Kani の2つの優先順位 assertion が検出した。Ubuntu WSL2 で exit 1、
8501 ms / 465100 KiB。元の bytes に復元して同じ harness を再実行し、
exit 0、8757 ms / 465296 KiB。前後の SHA-256 は一致した。
[変異差分](mutation-empty-kind.diff)、[失敗結果](mutation-empty-kind/verdict.json)、
[復元ログ](mutation-empty-kind-command.txt) を参照。

選択 stream の `strf` を常に stream 0 の `strf` に取り違える mutation
は、`mise run test al-media --lib only_first_auds_stream_is_decoded`
で exit 101。最初の `auds` が index 1 にある fixture で
`PCM decoded` の期待が失敗した。復元後は SHA-256 一致、同じテストは
exit 0。[差分](mutation-strf.diff) と [native 結果](mutation-strf-native.txt)
を参照。同じ mutation の Kani 試行は時間とメモリの使用を抑えるため
symex 中に終了し、検出実績には数えない。
[中断結果](mutation-strf-command.txt)。

## コストの比較範囲

先行する `avi-wb-concatenation` は3 stream・3 packet の連結を扱い、
過去の実測は 41666 ms / 822924 KiB。旧 `avi_writer_output_decodes` の
試行は1267秒時点で Timeout、symex 中 RSS の観測は3.9 GiBだった。
旧試行と現行選択 lane では保証境界・キャッシュ・RSS 計測方法が異なる。
証明完了時間の比率は算出しない。現行全92 member の controlled pack は
NotRunであり、選択実行の和から pack の wall time を補間しない。
[既存連結の証跡](../al274-avi-wb-concatenation-proof/verification.md)、
[旧 whole-call 試行](../al274/verification.md) を参照。
