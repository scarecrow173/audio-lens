# MP4 C1/C2 の任意長境界の検証記録

## 対象

Production Sync Commit は `f28e261c3115eb0c57b6f207af85f62cf57a212e`。同 SHA と検証時の `crates/al-media/src/mp4.rs` は Git blob `57db62e03831ccc8b2490a9b6313e32e794616a9` で一致する。Ruviform の解決済み SHA は `15a2d0ca618cfb6d5f28aea81c753982590a8a1d`。Sync Commit はモデルの照合先と既存 Kani 回帰の対象を指す。任意長の Rust 接続は Required / NotRun。

## C2 の補助モデル

WSL2 Ubuntu x86_64（kernel 6.6.87.2-microsoft-standard-WSL2）の既存 Z3 5.3.3 を使用した。リポジトリルートから実行する。

```sh
wsl sh -lc '/usr/bin/time -f "elapsed_s=%e max_rss_kib=%M exit=%x" sh evidence/al274-mp4-c1-c2-arbitrary-theorem/check-c2-selected-copy.sh'
```

Z3 の timeout は照会ごとに 5,000 ms。checker は witness 5 件の `sat` と反例照会 10 件の `unsat` を行名まで照合する。タイムアウトによる `unknown`、構文エラー、出力の欠損、unexpected `sat` は失敗となる。

モデル上の追加 suffix の参照位置を `offset + (p - out_len)` から `offset + 1 + (p - out_len)` に変異させた。oracle は独立した終端基準の位置を使うため、`selected-suffix-order-and-byte` が `sat` になった。5 件目の step で `out[3]` が `data[1] = 254` から `data[2] = 1` に変わる反例を取得した。SMT artifact を復元して byte 列と SHA-256 の一致を確認し、checker を再実行した。[反例](c2-counterexample.txt)・[復元記録](revert.txt)

| 実行 | exit | 結果 | wall / max RSS |
| --- | ---: | --- | --- |
| [baseline](c2-baseline.txt) | 0 | Required / Pass（Model） | 0.02 s / 33,536 KiB |
| [mutation](c2-mutation.txt) | 1 | 反例を検出 | 0.01 s / 34,048 KiB |
| [post-revert](c2-post-revert.txt) | 0 | Required / Pass（Model） | 0.02 s / 34,048 KiB |

各条件 1 回の checker 実測。wall は checker 全体、RSS は GNU time の最大値。Kani は Rust の有限形状、SMT は数学的整数と位置関数の独立モデルを検査する。保証範囲と費用の単位が異なるため、速度比は評価していない。

## 正規回帰と matrix

Windows 11 Pro x64（10.0.26300）、Rust 1.99.1、Node.js v26.12.1。Kani の選択実行は Windows から WSL2 Ubuntu を使い、Kani 0.68.0 / CBMC 6.11.0、`AL_KANI_TIMEOUT_MS=600000`（各 harness）で実行した。

| 環境 | コマンド | exit | 判定 |
| --- | --- | ---: | --- |
| Windows | `mise run fmt`、`mise run check al-media`、`mise run lint al-media` | 各 0 | Pass |
| Windows | `mise run test al-media`、`mise run test-formal` | 各 0 | Pass。264 件 / 22 件 |
| Windows → WSL2 | `mise run test-formal-kani`、`AL_KANI_HARNESS_GROUP=mp4-pcm-connection` | 0 | 4/4 Pass |
| Windows → WSL2 | `mise run test-formal-kani`、`AL_KANI_HARNESS_GROUP=mp4-table-chunk-map` | 0 | 14/14 Pass |
| Windows | `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs`、同 `validate-matrix.mjs` | 各 0 | build と validator Pass |
| Windows | `mise run measure-formal-cost-smoke` | 0 | Pass。計測計画の検証 |
| Windows | `mise exec -- prek run` | 0 | Pass。staged files |

Windows コマンドの wall は [native summary](native-summary.txt)を参照。Windows process tree の RSS は欠測。Kani は lane の wall と、harness 単位で測定した proof 時間の和・最大 RSS を記録した。lane 全体の process tree の RSS は欠測。[Kani wall](kani-summary.txt)

| Kani group | proof 時間の和 | harness 最大 RSS |
| --- | ---: | ---: |
| [mp4-pcm-connection](mp4-pcm-connection/verdict.json) | 207.514 s | 3,070,556 KiB |
| [mp4-table-chunk-map](mp4-table-chunk-map/verdict.json) | 227.350 s | 2,601,812 KiB |

C1 の任意長 table→map、C2 の production 任意長接続、C5 production refinement は Required / NotRun。残る義務と parser whole-call の境界は [境界分析](boundary-analysis.md)を参照。Property overall は NotRun。ローカル検証は変更範囲の証拠であり、統合検証には merge 後の main SHA の CI 証拠を用いる。
