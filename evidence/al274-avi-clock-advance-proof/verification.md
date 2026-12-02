# 検証結果: AVI packet clock advance

対象 branch は `feat/274-avi-clock-advance-kani`。
基点は `278927a53ce57fe7133dac7a709d2dc170912afb`(`origin/main`、作業開始時)。
[境界分析](boundary-analysis.md) に必要保証・入力分割・solver 戦術を、
[実行環境](environment.txt) に OS・ツール版を記録した。
ローカル検証は変更範囲に限り、統合検証は merge 後の対象 main SHA の
必須 CI 証拠で判定する。

## Runtime Verification

Windows x64 で次を実行した。境界の unit test は mutation 復元後に再実行した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run test al-media --lib tick_advance` | 0 | Pass、3 件(復元後) |

remainder carry の具体例、`i64::MAX` ちょうどの商の受理、その 1 超過の
拒否の 3 test は接続と境界例の証拠であり、全域証明の代替ではない。
lint・全量 test・test-formal・prek は PR 本文の Verification に記録する。

## Formal Verification

Ubuntu 24.04.4 x86_64 / WSL2、Kani 0.68.0 / CBMC 6.11.0。
sampled proof は harness 宣言の `#[kani::solver(bitwuzla)]` で bitwuzla 0.9.1、
unsampled proof は default cadical。`AL_KANI_TIMEOUT_MS=600000`、
`AL_KANI_LOG_DIR=<証跡ディレクトリ>`、
`AL_KANI_HARNESS_GROUP=<group>` で `mise run test-formal-kani` を実行した。

### solver 戦術の確定過程

| 試行 | solver | 結果 | evidence |
| --- | --- | --- | --- |
| initial canonical | cadical | sampled は 600 秒 timeout、unsampled 6.5 秒 Pass | [kani-initial](kani-initial/verdict.json) |
| oracle から primitive 整合性確認を除去 | cadical | 同じく 600 秒 timeout。原因は oracle 問題数でなく除算回路 | [kani-experiment1](kani-experiment1/verdict.json) |
| solver のみ変更 | bitwuzla / z3 | direct cbmc で全 query 完了(bitwuzla 9.3 秒、z3 47.4 秒)。`cargo kani --solver bitwuzla` では verification 1.8〜8.4 秒 SUCCESSFUL | 実験ログは WSL `/tmp` の一時物。判断と数値は decisions.tsv と boundary-analysis.md に転記 |
| canonical group(attribute 反映) | bitwuzla | 2/2 Pass | [kani-solver-check](kani-solver-check/verdict.json) |

停滞は常に solver 段で、symex(0.5 秒)や memory(ピーク RSS 約 157〜355 MiB)
ではない。入力領域・assume・oracle・境界は全試行で同一であり、縮小で
Pass にしていない。

### post-revert final lane

mutation の byte-for-byte 復元(sha256 一致、[pre-mutation.sha256](pre-mutation.sha256))を
確認したあと同じ tree で再実行した。

| group | 結果 | harness 経過時間 | ピーク RSS (KiB) |
| --- | --- | ---: | ---: |
| [`avi-clock-advance`](avi-clock-advance/verdict.json) | Required Pass | sampled 10.988 s / unsampled 8.387 s | 356252 / 355432 |
| [`avi-clock-start`](avi-clock-start/verdict.json) | 回帰 Pass | 14.005 s | 317116 |
| [`avi-strh-presence`](avi-strh-presence/verdict.json) | 回帰 Pass | 13.021 s | 480196 |
| [`avi-strh-declaration`](avi-strh-declaration/verdict.json) | 回帰 Pass | 5.977 s | 321936 |
| [`avi-stream-kind`](avi-stream-kind/verdict.json) | 回帰 Pass | 15.249 s | 500232 |

sampled proof は全 `u32` scale/sample-size/payload length と caller 事前条件を
満たす全 remainder を対象に、商・剰余 exactness、remainder carry、i64 受理/拒否
complement を検証した。assume は remainder の事前条件のみ、stub なし、
unwinding assertions を無効化していない。保証は 1 packet の算術に限る。
複数 packet の累積、stream 間分離、start tick との合成、PCM、parser 全体は
未証明領域に残る。

## 境界変異と復元

- **remainder carry の除去:** production の分子から `+ *remainder` を外した。
  [全 assertion の lane](mutation-lane.txt)は、production/oracle の式一致が
  崩れて非線形 modular 算術の UNSAT 推論が必要になるため 600 秒 timeout
  となった。一方、検出は反例(model)の探索で足り、反例空間が密なため
  remainder 等価 assertion(`assertion.5`)へ `--property` を限定した検査では
  cadical 4.5 秒・z3 4.8 秒・bitwuzla 4.3 秒で FAILURE を検出した
  ([mutation-detection](mutation-detection/) は raw jsonlog/time/exit)。
  これは検出能力の実験であり、canonical lane ではない。
  [Windows の boundary test](mutation-native.txt) も
  `tick_advance_carries_sample_remainder_across_packets` が exit 101 で失敗した。
- 復元は sha256 が pre-mutation と一致することで確認し、同じ tree の
  post-revert lane で Pass を再確認した。

## 未証明領域

複数 packet の累積 invariant、stream separation、start tick との合成、
parser integration、PCM、video、diagnostics、I/O、allocation、
公開 API 全体 no-panic はこの slice の証明に含まない。任意長 packet 列の
累積は Lean 候補のままで、Required assurance にはしない。
MP4 stream-copy への直接拡張も行わない。
