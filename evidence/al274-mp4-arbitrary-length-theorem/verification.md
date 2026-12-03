# MP4 C5 の独立整数モデルの検証記録

## 対象と再実行

production Sync Commit は `44c2805baae9c2ccd19832a0bcc0cecf9e41b8a0`。この SHA の `mp4.rs` を照合し、同一ソースで既存 Kani group を実行した。補助モデルの同一性は [SHA-256 と revert の記録](revert.txt)を参照。production 対応の Required / NotRun を検証済みへ更新していない。

WSL2 Ubuntu x86_64 の既存 Z3 5.3.3 を使用した。リポジトリルートから次を実行する。SMT-LIB の query ごとの timeout は 5000 ms。2 件の domain witness が `sat`、6 件の反例照会が `unsat` のときにのみ補助モデルを Pass とする。unexpected `sat`、`unknown`、構文エラー、結果欠損は失敗する。

```sh
wsl sh -lc '/usr/bin/time -f "elapsed_s=%e max_rss_kib=%M exit=%x" sh evidence/al274-mp4-arbitrary-length-theorem/check-c5-index.sh'
```

`start = i·W` を `(i+1)·W` に変異させると、bounds/progress と wire-window に `sat` が出た。3 byte 幅、2 frame、2 channel の座標 (1,1) では、index 3 の独立モデルの offset は 9、変異したモデルは 12 となり、長さ 12 の入力の外まで読む。元のファイルの byte 列を戻し、byte 単位の比較と SHA-256 一致を確認した後に同じ checker を実行した。変異したのは補助 SMT モデルだけであり、production の mutation 実績は既存 Kani 証跡にある。

| WSL2 補助実験 | exit | 判定 | wall / max RSS |
| --- | ---: | --- | --- |
| [baseline](c5-baseline.txt) | 0 | Pass | 0.03 s / 38016 KiB |
| [mutation](c5-mutation.txt) | 1 | 反例検出 | 0.23 s / 39424 KiB |
| [具体例](c5-counterexample.txt) | 0 | `wire-window` に `sat`、座標と offset を取得 | 欠測。反例取得の追加照会では time を付けていない |
| [post-revert](c5-post-revert.txt) | 0 | Pass | 0.03 s / 38272 KiB |

## 正規 lane と費用

| 実行環境 | コマンド | exit | 判定 |
| --- | --- | ---: | --- |
| Windows | `mise run fmt`、`mise run check al-media`、`mise run lint al-media` | 各 0 | Pass |
| Windows | `mise run test al-media`、`mise run test-formal` | 各 0 | Pass。264 件 / 22 件 |
| Windows → WSL2 Ubuntu | `mise run test-formal-kani`、`AL_KANI_HARNESS_GROUP=mp4-pcm-connection`、`AL_KANI_TIMEOUT_MS=600000` | 0 | 既存の有限 shape 4/4 Pass。Kani 0.68.0 / CBMC 6.11.0 |
| Windows | `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs`、`mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 各 0 | Pass |
| Windows | `mise run measure-formal-cost-smoke` | 0 | Pass。計測計画の検証 |
| Windows | `mise exec -- prek run` | 0 | Pass。staged files |

Windows mise コマンドの wall は [実測ログ](native-summary.txt)を参照。Windows process tree の RSS は計測していない。
Kani の proof time の和は 229.533 s、harness 最大 RSS は 3076472 KiB。[runner verdict](kani/verdict.json)には各 harness の内訳を含む。lane 全体の同時 process tree RSS は欠測。Z3 は独立算術モデル、Kani は Rust helper の有界検査であり、測定対象と保証が異なる。

C1/C2 の任意長合成、Rust caller の事前条件充足と C5 の任意長 prefix への機械検査済み接続は Required / NotRun。Property overall は NotRun。ローカルの結果は変更範囲の検証であり、統合検証は merge 後の main SHA の CI 証跡で判定する。
