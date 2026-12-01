# 検証結果

対象は `968caa96d6f45a68dc26e0fb66dc1373147dc813` を基準とする設計差分である。実行環境は [environment.txt](environment.txt)、実行結果の機械可読記録は [actions.jsonl](actions.jsonl) を参照する。ローカルの結果は変更範囲の検証であり、統合受入には merge 後の対象 main SHA の CI 証拠が必要である。

## 正規検証

| コマンド | 環境 | Exit | 結果 |
| --- | --- | ---: | --- |
| `mise run fmt` | Windows x64 native | 0 | Pass。`cargo fmt --all -- --check` |
| `mise run test-formal` | Windows x64 native | 0 | Pass。`formal_containers` 7 件、`formal_wav` 7 件。合計 proptest 13 件、deterministic 1 件。失敗・ignore・filter なし |
| `mise exec -- node --check evidence/al274-kani-coverage-matrix/build-matrix.mjs` | Node v26.12.1 | 0 | Pass。構文検査 |
| `mise exec -- node --check evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | Node v26.12.1 | 0 | Pass。構文検査 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | Node v26.12.1 | 0 | Pass。JSON/Markdown/cost を生成 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | Node v26.12.1 | 0 | Pass。canonical=83、local=64、legacy=19、spike_excluded=12、proptest=13、deterministic=1、properties=30 |
| `mise exec -- prek run --all-files`（初回） | Windows x64、prek 0.5.7 | 1 | Biome による generator と生成 JSON の整形を検出。整形は lease 内のみ |
| `mise exec -- prek run --all-files`（再実行） | Windows x64、prek 0.5.7 | 0 | Pass。全適用 hook に失敗なし。該当ファイルのない Windows 名 hook のみ skip |

再生成時は `mise exec -- biome format --write evidence/al274-kani-coverage-matrix/coverage-matrix.json` で JSON を整形する。整形後にも validator を実行し、同じ件数で exit 0 を確認した。

## 補助証拠（canonical = mise/prek）

- `git diff --cached --name-only origin/main`、`git diff --name-only`、`git ls-files --others --exclude-standard`、`git diff --cached --check`：Windows x64、exit 0。変更 17 ファイルはすべて lease 内。docs index、実装、CI、runner、mise の差分なし。
- `git show origin/main:…/coverage-matrix.json` と現行 JSON の deep equality、および追加 Markdown リンクの存在確認：Windows x64 / Node v26.12.1、exit 0。proof rows（verdict、cost、Sync Commit 含む）、inventory、他 Property の値を保持した。

## 未実施と対象外

- Kani の再実走は `NotRun`。proof/runner を変更していないため、この slice では既存 [PR #327 証拠](../al274-mp4-pcm-float-conversion-proof/verification.md)を照合した。float 2/2、decode 5/5、extraction 5/5、mutation・復元後の verdict はその実行に限る。
- MP4-PCM-EXTRACT-007 全体は `Required` / `NotRun`。C1–C6 の未検証接続、4+ entries・任意長・multi-chunk・未検証 frame 形状は後続検証が必要である。今回の正規レーンを新規 `Bounded Exhaustive Pass` には数えない。
- Lean/TLA+ は設計候補であり採否・実行とも `NotRun`。cost matrix の Property/pack 集計の新規計測も `NotRun`。
- `mise run check al-media` / `mise run lint al-media` / `mise run test al-media` は Rust production/test code の変更がないため `NotApplicable`。Full レーンはローカルの必須対象外。統合 CI/Daily は `NotRun`。
- 技術的非対応 (`Unsupported`) と判定した項目はない。今回の非実行を環境非対応とはみなさない。
