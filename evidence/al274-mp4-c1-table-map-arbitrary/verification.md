# MP4 C1 table→map の任意長境界の検証記録

## 対象

Production Sync Commit は `0d17586af8a05f9ae01471ae83dfff11b7e071a0`。同 SHA と検証時の `crates/al-media/src/mp4.rs` は Git blob `57db62e03831ccc8b2490a9b6313e32e794616a9` で一致する。Ruviform の解決済み SHA は `15a2d0ca618cfb6d5f28aea81c753982590a8a1d`。Sync Commit はモデルの照合先と既存 Kani 回帰の対象を指す。C1 の production Rust 任意長接続は Required / NotRun のままである。

## C1 の補助モデル

WSL2 Ubuntu x86_64（kernel 6.6.87.2-microsoft-standard-WSL2）の既存 Z3 5.3.3 を使用した補助証拠である。canonical lane は後述の mise タスクであり、Z3 は恒久依存や CI lane に追加していない。リポジトリルートから実行する。

```sh
wsl sh -lc '/usr/bin/time -f "elapsed_s=%e max_rss_kib=%M exit=%x" sh evidence/al274-mp4-c1-table-map-arbitrary/check-c1-table-map.sh'
```

Z3 の timeout は照会ごとに 5,000 ms。checker は 22 件の labelled query の行名と結果を照合し、domain witness 6 件は `sat`、proof obligation 16 件は `unsat` を要求する。タイムアウトによる `unknown`、構文エラー、出力欠損、unexpected `sat` は失敗となる。

成功時の zero-size sample でも sample offset を進めるように mutation し、`append-success-progress-cursor-and-offset` と `append-zero-size-progress` が unexpected `sat` となった。反例 witness は `chunk-base=0`、`consumed=0`、`sample-offset=0`、`current-size=0` に対して `next-sample-offset=1`、`next-consumed=0`、`idx=0`、`next-idx=1` であり、cursor は進むが offset は進まない契約違反を示す。SMT artifact を復元して byte 列と SHA-256 の一致を確認し、checker を再実行した。[反例](c1-counterexample.txt)・[復元記録](revert.txt)

| 実行 | exit | 結果 | wall / max RSS |
| --- | ---: | --- | --- |
| [baseline](c1-baseline.txt) | 0 | Required / Pass（Model） | 0.02 s / 33,280 KiB |
| [mutation](c1-mutation.txt) | 1 | 反例を検出 | 0.02 s / 33,664 KiB |
| [post-revert](c1-post-revert.txt) | 0 | Required / Pass（Model） | 0.02 s / 33,536 KiB |

各条件 1 回の checker 実測。wall は checker 全体、RSS は GNU time の最大値。Kani は Rust の有限形状、SMT は数学的整数と位置関数の独立モデルを検査する。保証範囲と費用の単位が異なるため、速度比は評価していない。

## 正規回帰と matrix

Windows 11 Pro x64（10.0.26300）、Rust 1.99.1、Node.js v26.12.1。Kani の選択実行は Windows から WSL2 Ubuntu を使い、Kani 0.68.0 / CBMC 6.11.0、`AL_KANI_TIMEOUT_MS=600000`（各 harness）で実行した。環境詳細は [environment](environment.txt)。

| 環境 | コマンド | exit | 判定 |
| --- | --- | ---: | --- |
| Windows | `mise run fmt`、`mise run check al-media`、`mise run lint al-media` | 各 0 | Pass |
| Windows | `mise run test al-media`、`mise run test-formal` | 各 0 | Pass。264 件 / 22 件 |
| Windows → WSL2 | `mise run test-formal-kani`、`AL_KANI_HARNESS_GROUP=mp4-pcm-connection` | 0 | 4/4 Pass |
| Windows → WSL2 | `mise run test-formal-kani`、`AL_KANI_HARNESS_GROUP=mp4-table-chunk-map` | 0 | 14/14 Pass |
| Windows | `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs`、同 `validate-matrix.mjs` | 各 0 | build と validator Pass |
| Windows | `mise run measure-formal-cost-smoke` | 0 | Pass。計測計画の検証 |
| Windows | `mise exec -- prek run` | 0 | Pass。staged files |

Windows コマンドの wall は [native summary](native-summary.txt)を参照。Windows process tree の RSS は欠測。Kani の outer lane wall は wrapper で計測しなかったため欠測とし、harness timestamps の span と proof 時間の和・最大 RSS を記録した。[Kani summary](kani-summary.txt)

| Kani group | harness span | proof 時間の和 | harness 最大 RSS |
| --- | ---: | ---: | ---: |
| [mp4-pcm-connection](mp4-pcm-connection/verdict.json) | 214.118 s | 214.114 s | 3,072,396 KiB |
| [mp4-table-chunk-map](mp4-table-chunk-map/verdict.json) | 136.126 s | 136.106 s | 2,597,648 KiB |

C1 の Rust `chunk_samples`/`build_chunk_map`/`append_chunk_samples`、Vec、usize/u32 変換、invalid run の任意長 exact complement、最初の error での停止への接続は Required / NotRun。C2/C5 の production 任意長接続も Required / NotRun。4+ entries や multi-chunk の production Kani 網羅、parser whole-call、I/O、allocation、公開 API 全体 no-panic はモデルの範囲外または従来の Deferred。残る義務は [境界分析](boundary-analysis.md)を参照。Property overall は NotRun。ローカル検証は変更範囲の証拠であり、統合検証には merge 後の main SHA の CI 証拠を用いる。
