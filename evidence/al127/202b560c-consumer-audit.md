# AL#127: consumer 回帰監査記録（現行 main・pin `202b560c`）

## 目的と範囲

Issue #127（Ruviform 継続追従・consumer 回帰）の常設 tracker に対し、
ruviform pin が `b2526842` 系へ更新される流れ（PR #404 open）の中で、
現行 main の AL consumer 回帰状態を監査した。コード変更は行わず、
正規 lane の実測結果のみを記録する。修正 slice は不要と判断した
（後述の全 lane 結果を参照）。

## candidate tuple

| 項目 | 値 |
| --- | --- |
| AudioLens SHA | `ca21db1480f05a247dcf5ef37ae8962186e3464b`（main HEAD、作業開始時・終了時とも同一） |
| branch | `scarecrow173/al127-consumer-audit`（clean tree で開始） |
| ruviform pin（Cargo.lock resolved） | `202b560c4395dcee9e1cd8047fb43996074480e8`（25 packages 単一 SHA） |
| `ui/vendor/ruviform/REV` | `202b560c43`（`mise run sync-ui-deps` で再生成・一致確認） |
| upstream main 実測 | `b252684211675b7bcc1f5cfd0a0611f7858d9165`（`gh api repos/scarecrow173/ruviform/commits/main`） |
| upstream drift | `202b560c..b2526842` = 7 commits / 5 files。`ruviform-audio-plugin-bridge` の node.rs + test、rf#1226 docs/spec/evidence のみ。pin 更新は別 slice の PR #404（open）が担当 |

## 環境

Windows（worktree `G:\orca\workspaces\audio-lens\al127-consumer-audit`）、
mise 管理 toolchain、rustc/cargo 1.99.1（`mise run verify-toolchain` Pass）。
fresh worktree のため `mise run setup`（apm + prek + git lfs）、
`mise run sync-ui-deps`、`mise run setup-ui`（npm ci 10 packages）、
`cargo fetch --locked` を先行実行した。正規 lane はすべて `mise run` 経由。

## 実行結果（すべて実測・exit code 記録）

| lane | 結果 | 備考 |
| --- | --- | --- |
| `mise run verify-toolchain` | Pass | rustc/cargo 1.99.1、rustfmt+clippy 解決 |
| `mise run check-ruviform-lock` | Pass | 25 packages が `202b560c…` に収斂 |
| `mise run check-ruviform-rev` | Pass | lockfile-primary、REV match |
| `node tools/check-ruviform-rev.mjs --require-vendor` | Pass | vendor 実在 + REV 一致 |
| `mise exec -- cargo fetch --locked` | Pass | 補助（lockfile fetch 成立） |
| `mise run fmt` | Pass | `cargo fmt --all -- --check` 差分なし |
| `mise run check-full` | Pass | workspace 全 target 型検査（dev profile） |
| `mise run lint-full` | Pass | biome check + `cargo clippy --workspace --all-targets -D warnings` |
| `mise run test al-core` | Pass | 9 passed / 0 failed |
| `mise run test al-media` | Pass | 266 passed / 0 failed |
| `mise run test al-analysis` | Pass | 152 passed / 0 failed（rf628_oracle 7 を含む） |
| `mise run test al-service` | Pass | 11 passed / 0 failed |
| `mise run test al-locate` | Pass | 97 passed / 0 failed |
| `mise run test al-job` | Pass | 40 passed / 0 failed |
| `mise run test al-dataset` | Pass | 46 passed / 0 failed |
| `mise run test al-observability` | Pass | 15 passed / 0 failed |
| `mise run test al-cli` | Pass | 50 passed / 0 failed |
| `mise run test al-testkit` | Pass | 24 passed / 0 failed |
| `mise run test al-gui` | Pass | 100 passed / 0 failed（下記の一過性 fail を参照） |
| `mise run test al-cli --test obs_noninterference` | Pass | 2 passed / 0 failed |
| `mise run test al-cli --test observability` | Pass | 13 passed / 0 failed |
| `mise run test al-analysis --test rf628_oracle` | Pass | 7 passed / 0 failed（long scenario 78.5s 含む） |
| `mise run check-cli-headless` | Pass | 10 headless crates、GUI/GPU/WebView framework 依存なし |
| `mise run test-formal` | Pass | 22 passed / 0 failed（proptest。Kani 証明ではない） |
| `mise run check-ui` | Pass | vendor 同期照合 + tsc --noEmit |
| `mise run test-ui` | Pass | 113 passed / 36 suites / 0 fail |
| `mise run check-ui-gpui` | Pass | `gpui-test` feature 型検査 |
| `mise run lint-ui-gpui` | Pass | `gpui-test` feature clippy -D warnings |
| `mise run test-ui-gpui` | Pass | 118 passed / 0 failed |
| `mise run build-ui-gpui` | Pass | `al-desktop`（gpui feature）Native Build/Link。gpui fork `v0.2.2-rf2` |
| `mise run test-ui-gpui-real-headless` | Pass（形状のみ） | 9 cases すべて `not_run`/`environment_blocked`/`real_window_session=not_started`。実 Window Pass は主張しない。出力 `evidence/al219/gui-real-headless.jsonl` は観測後に元バイト復元 |
| `mise exec -- prek run --all-files` | Pass | 全 hook Passed（biome --write による差分なし） |

Rust test 合計: 810 passed / 0 failed（workspace 全 11 package + al-gui）。
OBS oracle 別 lane を含めても失敗・ignore は 0。

## OBS emitter（PR #391）の consumer-verify 形状確認

ruviform `consumer-verify` workflow と同じ env 契約で OBS 2 lane を再実行:

- `RUVIFORM_OBS_CASE_RESULTS_OUT` + identity env（consumer=audiolens、
  lane_case_id、oracle、run id/attempt、`ruviformRev=202b560c…`、
  `consumerResolvedSha=ca21db14…`、`contract=consumer-verify-tuple/v2`）
- `observability`: 13 rows すべて `result=pass`、tuple 全 field 一致
- `obs_noninterference`: 2 rows すべて `result=pass`、tuple 全 field 一致
- schemaVersion 1 / `kind=consumer-obs-case-result` の JSONL を確認。
  emitter は env 未設定時 no-op（既存 lane でも artifact 未生成を確認済みの
  仕様で、今回の env あり実行で 15 rows が正しく emit された）

## 一過性の観測（回帰ではない記録）

初回の package 連続実行で `mise run test al-gui` が `--test receipt` で
1 度だけ fail した（対象 binary の timing 依存テスト:
`resume_receipt_moves_the_run_button_from_pending_to_applied` 等は
`thread::sleep(2ms)` polling loop 構成）。直後の単独再実行で al-gui 全体
100/100 Pass、`--test receipt` 単独 3 連続 Pass を確認。製品コード・
ruviform pin 起因の回帰ではなく、負荷下の timing flake と判断する。
恒久対応は本監査の範囲外（再発するようであれば別 Issue 候補）。

## NotRun / Unsupported / Deferred

- interactive Windows GUI-L2（実 Window・実入力・focus・描画・IME/DPI）: Deferred / NotRun。本監査環境は headless
- EXT-L3（本番 OS Audio/MIDI API・実 Plugin ABI 等、製品提供機能に限る）: Deferred / NotRun
- macOS/Linux OS-L1・3OS 統合: Deferred / NotRun
- ruviform `consumer-verify` workflow の target exact `202b560c` run: 未観測 NotRun/unknown（dispatch 情報 lane でありローカル実測の代替ではない）
- upstream `ci`/`daily-ci` の `202b560c` exact 証拠: 未確認（本監査は AL consumer 側のローカル正規 lane）
- cross-consumer tuple（ruviform/audio-lens/synvelis 同一 SHA 組合せ）: Deferred / NotRun
- merge 後 main 統合 CI: 対象外（本監査は PR を作らない）
- Kani / `test-formal-kani`: 本 lane では NotRun（環境ゲート。`test-formal` proptest 22 pass は実施済み）
- `bench-frozen` 性能回帰 gate: NotRun（手動 opt-in lane。今回は非対象）
- rf#1171 oracle の AL 側消費移行: 後続 slice（#127 tracker 既知）

## 判定

現行 main（`ca21db14` / pin `202b560c`）の consumer 回帰 lane は
全項目 Pass。回帰・gap は検出されなかったため、監査のみで終了し
修正 slice・PR は作成しない。`b2526842` への pin 追従は open の
PR #404 が別 slice として担当しており、本監査の対象外。
