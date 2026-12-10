# AL#127: consumer 回帰監査記録（現行 main・pin `41b54ecc`）

## 目的と範囲

Issue #127（Ruviform 継続追従・consumer 回帰）の常設 tracker に対し、
ruviform pin が `b2526842` → `41b54ecc` へ更新された流れ（PR #404 /
PR #409 merge 済み）の中で、現行 main の AL consumer 回帰状態を監査した。
コード変更は行わず、正規 lane の実測結果のみを記録する。修正 slice は
不要と判断した（後述の全 lane 結果を参照）。

## candidate tuple

| 項目 | 値 |
| --- | --- |
| AudioLens SHA | `5fc29ab2e3d68efcde0dd5bd5e44f0d274658b7d`（main HEAD、作業開始時・終了時とも同一） |
| branch | `scarecrow173/al127-regression-audit2`（clean tree で開始） |
| ruviform pin（Cargo.lock resolved） | `41b54eccc860dd2b91ed1620d6b8272464b9391b`（25 packages 単一 SHA） |
| `ui/vendor/ruviform/REV` | `41b54eccc860dd2b91ed1620d6b8272464b9391b`（`mise run sync-ui-deps` で再生成・一致確認） |
| upstream main 実測 | 開始時 = `41b54ecc`（pin と一致・drift なし）、終了時 = `a06f0c0c026c3be08275b460540e0a5898f0426d`（post-target drift。`41b54ecc..a06f0c0c` = 12 commits（non-merge 11 + merge 1、全件 rf#1242 docked-attach / wire v15 関連）/ 23 files。`ruviform-plugin-*` crate と docs/evidence が対象で、rf#1242 名義以外の path として rf630 既存 `docs/designs/issue-630-editor-verbs.md`・`evidence/rf630/editor-verbs-impl/verification.md` も含む（commit `8dad2bce` の wire-v8 記述 supersede 注記で rf#1242 是正の一部）。pin 更新は別 slice の rev-watch が担当） |
| 前回 full audit からの upstream 差分 | `202b560c..41b54ecc` = 18 commits / 50 files。crate source は `crates/ruviform-audio-plugin-bridge/src/node.rs` の `mod tests` 内 test 追加（+46）と `tests/frame_indexed_pcm.rs`（+181）のみで test-only・additive。`b2526842..41b54ecc` は全 45 files が `docs/`+`evidence/`（内訳: `docs/designs/issue-281-obs-consumer-oracle-lanes.md` 更新、`evidence/rf275/obs-acceptance-ledger.md` 更新、`evidence/rf281/` 43 file — `checkout-sha-*-run-48497165341.txt` 22・`ci-summary-report-run-48497165341.json`・`final-head-validation/` 15・`obs06-acceptance-handoff-2cd871a5.{json,md}`・`obs06-case-ledger-2cd871a5.md` 更新・`snapshot-contract-validation-run-48384770194.txt`・`verify-provenance.mjs`。全 11 commits が rf#281 OBS acceptance/provenance 系で、rf#1226 spec/evidence は `b2526842` 時点の既存であり本 range には含まれない）。AL 直接依存 crate（media-core/audio-core/video-core/media-io/math/dsp/audio-analysis/exec/numeric/io-*/observability/ui*/viz/audio-test）に production 差分なし。`ruviform-audio-plugin-bridge` は AL lock 内では `ruviform-audio-test`（dev-dependency）経由の transitive のみで direct use 0 件 |

## 環境

Windows 11 Pro 10.0.26300 / x86_64（worktree
`G:\orca\workspaces\audio-lens\al127-regression-audit2`）、mise 管理
toolchain、rustc/cargo 1.99.1（`mise run verify-toolchain` Pass）。
worktree の生成資産がなかったため `mise exec -- cargo fetch --locked`、
`mise run sync-ui-deps`、`mise run setup-ui`（npm ci 10 packages）、
`mise exec -- prek install` を先行実行した。正規 lane はすべて
`mise run` 経由。ローカルビルドは mbx cache 環境（canonical task の
実行入口は変更していない）。

## 実行結果（すべて実測・exit code 記録）

| lane | 結果 | 備考 |
| --- | --- | --- |
| `mise run verify-toolchain` | Pass | rustc/cargo 1.99.1、rustfmt+clippy 解決 |
| `mise exec -- cargo fetch --locked` | Pass | 補助（lockfile fetch 成立） |
| `mise run sync-ui-deps` | Pass | `ui/vendor/ruviform` を `41b54ecc` で再生成 |
| `mise run setup-ui` | Pass | npm ci 10 packages |
| `mise run check-ruviform-lock` | Pass | 25 packages が `41b54ecc…` に収斂 |
| `mise run check-ruviform-rev` | Pass | lockfile-primary、REV match |
| `node tools/check-ruviform-rev.mjs --require-vendor` | Pass | vendor 実在 + REV 一致 |
| `mise run fmt` | Pass | `cargo fmt --all -- --check` 差分なし |
| `mise run check-full` | Pass | workspace 全 target 型検査（dev profile） |
| `mise run lint-full` | Pass | biome check + `cargo clippy --workspace --all-targets -D warnings` |
| `mise run test al-core` | Pass | 9 passed / 0 failed |
| `mise run test al-media` | Pass | 266 passed / 0 failed |
| `mise run test al-analysis` | Pass | 152 passed / 0 failed |
| `mise run test al-service` | Pass | 11 passed / 0 failed |
| `mise run test al-locate` | Pass | 97 passed / 0 failed |
| `mise run test al-job` | Pass | 40 passed / 0 failed |
| `mise run test al-dataset` | Pass | 46 passed / 0 failed |
| `mise run test al-observability` | Pass | 15 passed / 0 failed |
| `mise run test al-cli` | Pass | 50 passed / 0 failed |
| `mise run test al-testkit` | Pass | 24 passed / 0 failed |
| `mise run test al-gui` | Pass | 100 passed / 0 failed |
| `mise run test al-cli --test obs_noninterference` | Pass | 2 passed / 0 failed |
| `mise run test al-cli --test observability` | Pass | 13 passed / 0 failed |
| `mise run test al-analysis --test rf628_oracle` | Pass | 7 passed / 0 failed |
| `mise run check-cli-headless` | Pass | 10 headless crates、GUI/GPU/WebView framework 依存なし |
| `mise run test-formal` | Pass | 22 passed / 0 failed（proptest。Kani 証明ではない） |
| `mise run check-ui` | Pass | vendor 同期照合 + tsc --noEmit |
| `mise run test-ui` | Pass | 113 passed / 36 suites / 0 fail |
| `mise run check-ui-gpui` | Pass | `gpui-test` feature 型検査 |
| `mise run lint-ui-gpui` | Pass | `gpui-test` feature clippy -D warnings |
| `mise run test-ui-gpui` | Pass | 118 passed / 0 failed |
| `mise run build-ui-gpui` | Pass | `al-desktop`（gpui feature）Native Build/Link |
| `mise run test-ui-gpui-real-headless` | Pass（形状のみ） | 9 cases すべて `not_run`/`environment_blocked`/`real_window_session=not_started`。実 Window Pass は主張しない。出力 `evidence/al219/gui-real-headless.jsonl` は観測後に元バイト復元 |
| `mise exec -- prek run --all-files` | Pass | 全 hook Passed（biome --write による差分なし） |

Rust test 合計: 810 passed / 0 failed（workspace 全 11 package + al-gui）。
OBS oracle 別 lane を含めても失敗・ignore は 0。

## OBS emitter（PR #391）の consumer-verify 形状確認

ruviform `consumer-verify` workflow と同じ env 契約で OBS 2 lane を再実行:

- `RUVIFORM_OBS_CASE_RESULTS_OUT` + identity env（consumer=audiolens、
  lane_case_id、oracle、run id/attempt、`ruviformRev=41b54ecc…`、
  `consumerResolvedSha=5fc29ab2…`、`contract=consumer-verify-tuple/v2`）
- `observability`: 13 rows すべて `result=pass`、tuple 全 field 一致
- `obs_noninterference`: 2 rows すべて `result=pass`、tuple 全 field 一致
- schemaVersion 1 / `kind=consumer-obs-case-result` の JSONL を確認。
  emitter は env 未設定時 no-op（既存 lane でも artifact 未生成を確認済みの
  仕様で、今回の env あり実行で 15 rows が正しく emit された）

## NotRun / Unsupported / Deferred

- interactive Windows GUI-L2（実 Window・実入力・focus・描画・IME/DPI）: Deferred / NotRun。本監査環境は headless
- EXT-L3（本番 OS Audio/MIDI API・実 Plugin ABI 等、製品提供機能に限る）: Deferred / NotRun
- macOS/Linux OS-L1・3OS 統合: Deferred / NotRun
- ruviform `consumer-verify` workflow の target exact `41b54ecc` run: 未観測 NotRun/unknown（dispatch 情報 lane でありローカル実測の代替ではない）
- upstream `ci`/`daily-ci` の `41b54ecc` exact 証拠: 未確認（本監査は AL consumer 側のローカル正規 lane）
- cross-consumer tuple（ruviform/audio-lens/synvelis 同一 SHA 組合せ）: Deferred / NotRun
- merge 後 main 統合 CI: 対象外（本 PR は evidence 記録のみ。merge 判断は Coordinator）
- Kani / `test-formal-kani`: 本 lane では NotRun（環境ゲート。`test-formal` proptest 22 pass は実施済み）
- `bench-frozen` 性能回帰 gate: NotRun（手動 opt-in lane。今回は非対象）
- rf#1171 oracle の AL 側消費移行: 後続 slice（#127 tracker 既知）
- upstream drift `41b54ecc..a06f0c0c`（12 commits = non-merge 11 + merge 1 `a06f0c0c` / 23 files、全件 rf#1242 docked-attach・wire v15 関連）: crates 15 files（src 変更は `ruviform-plugin-{core,export,host}` の 7 file、残り 8 file は `plugin-{host,clap,vst3,test-clap,test-vst3}` の test）、docs 5 files（rf#1242 新規 `docs/adr/issue-1242-native-dock-architecture.md`・`docs/designs/rf1242-{docked-attach-boundary,native-dock-poc}.md`、index `docs/adr/README.md`、rf630 既存 `docs/designs/issue-630-editor-verbs.md`）、evidence 3 files（`evidence/rf1242/` 更新 1・新規 1、rf630 既存 `evidence/rf630/editor-verbs-impl/verification.md`）。rf630 ラベルの 2 file は rf#1242 名義の path ではないが、同 range の commit `8dad2bce` が wire-v8 時点の capability 記述へ v15 契約の supersede 注記を加えたもので rf#1242 是正の一部。post-target drift として記録のみ。採用判断は次回 rev-watch slice

## 判定

現行 main（`5fc29ab2` / pin `41b54ecc`）の consumer 回帰 lane は
全項目 Pass。回帰・gap は検出されなかったため、監査のみで終了し
修正 slice は作成しない。本ファイルの evidence 記録のみを PR 化する。
