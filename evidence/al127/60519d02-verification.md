# AL #127: Ruviform `60519d02` rev-watch / Windows headless 検証

## 対象と環境

- 2026-12-13、Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`。mise 管理 toolchain、rustc/cargo `1.99.0`。
- AudioLens base: `56fe400190eed80976a3adea4454295637b8fd3e`（`origin/main` HEAD、PR #445 merge、worktree branch `scarecrow173/al-rev-60519d02`、push 先 `wip/rev-60519d02`）。
- Ruviform: `050e469b6dcd38d72aa3f98116e8dcae9933dc6b` → `60519d022002566c737d53eb7994baef61b3cd4f`。`Cargo.lock` resolved SHA も `60519d022002566c737d53eb7994baef61b3cd4f`（25 packages 単一 SHA）。
- worktree: `G:\orca\workspaces\audio-lens\al-rev-60519d02`。`mise run setup` / `mise run setup-ui`（npm ci 10 packages）で生成資産を復元した。

## upstream drift

`git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は lane 完了時点で `60519d022002566c737d53eb7994baef61b3cd4f` — target と一致、post-target drift なし。AudioLens `origin/main` は base `56fe4001` のまま drift なし。

## 上流差分と AudioLens の利用範囲

`050e469b..60519d02` は実測 1 merge commit（PR #1317、rf#1296 vault retention slice B）+ 2 fix commits（`c5e80012` rejected/evicted plan Arc を RT thread 外で retire、`bcb604ed` ChunkPlanVault が lone entry を evict しない）の計 3 commits / **8 files、+656/−68**。変更は `crates/ruviform-audio-plugin-bridge/`（src 6 files + tests 1 file）と `evidence/rf1296/` のみ:

| file | 差分 | 分類 |
| --- | ---: | --- |
| `ruviform-audio-plugin-bridge/src/vault.rs` | +164/−27 | production: PlanVault/ChunkPlanVault の bounded retirement channel 化、eviction fail-closed 化 |
| `ruviform-audio-plugin-bridge/src/node.rs` | +40/−8 | production: node 側の retire drain 統合 |
| `ruviform-audio-plugin-bridge/src/attach.rs` | +21/−5 | production: attach 経路の vault 連携 |
| `ruviform-audio-plugin-bridge/src/control.rs` | +23/−5 | production: control 経路の vault 連携 |
| `ruviform-audio-plugin-bridge/src/status.rs` | +23/−0 | production: `plan_retire_overflows`/`chunk_plan_retire_overflows` counter 追加（additive） |
| `ruviform-audio-plugin-bridge/src/lib.rs` | +1/−1 | production: `CHUNK_PLAN_RETIRE_CAPACITY`/`PLAN_RETIRE_CAPACITY` re-export 追加（additive） |
| `ruviform-audio-plugin-bridge/tests/control_chunk_delivery.rs` | +339/−22 | test-only: retirement/eviction の回帰 test 追加 |
| `evidence/rf1296/vault-retention.md` | +45/−0 | upstream evidence 追加 |

upstream `Cargo.toml`/`Cargo.lock`/`ui/` の差分は 0 files。production 差分は `ruviform-audio-plugin-bridge` crate 内に閉じる。AL の依存木では同 crate は `ruviform-audio-test` 経由の推移的依存のみで、AL の全 crate manifest・`*.rs` に直接の参照は 0（`rg "ruviform.audio.plugin.bridge" crates/` で確認）。AL が `ruviform-audio-test` を使うのは `al-analysis/tests/rf628_oracle.rs` の PCM fixture/oracle API（`PcmFixture`/`PcmCompare`/`pcm_assert_eq`/`pcm_reference_block`）のみで、upstream は同 crate を非変更 — bridge API は AL コードから到達不能。bridge の public API 差分は additive（新規 export・snapshot field・counter variant）のみで、破壊的変更なし。consumer code 変更は不要と分類。`cargo update` は ruviform source fragment のみ更新し crates.io 依存・gpui rev は不変（"114 unchanged dependencies behind latest"）。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | lane 完了時 `60519d02`（target と一致、drift なし） |
| `node tools/update-ruviform-rev.mjs 60519d022002566c737d53eb7994baef61b3cd4f` | 0 | 25 packages を候補 SHA へ atomic 更新 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform` を `60519d0220` で再生成、`REV` 一致 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立（補助証拠） |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA `60519d02` |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match` |
| `node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor 実在 + REV 一致 |

`Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新のみ（50 行 = 25 削除 + 25 追加）。package 追加・削除、無関係 version/source bump、gpui source switch なし。`Cargo.toml` 差分なし。`mise run setup` が生成した `apm.lock.yaml` の resolved_commit drift は本 slice と無関係のため revert し、commit 対象外とした。upstream `ui/` TS source 差分 0 のため vendor 内容は REV 以外不変。

## Windows headless の実行結果（すべて `mise run` 経由・実測 exit code）

| lane | 結果 | 観測結果 |
| --- | --- | --- |
| `mise run setup` | Pass | apm install + prek install + git-lfs 復元 |
| `mise run setup-ui` | Pass | npm ci 10 packages |
| `mise run fmt` | Pass | `cargo fmt --all -- --check` 差分なし |
| `mise run check al-core` | Pass | exit 0 |
| `mise run check al-media` | Pass | exit 0 |
| `mise run check al-service` | Pass | exit 0 |
| `mise run lint al-core` | Pass | clippy `-D warnings` exit 0 |
| `mise run lint al-media` | Pass | 同上 exit 0 |
| `mise run lint al-service` | Pass | 同上 exit 0 |
| `mise run test al-core` | Pass | 9 passed / 0 failed |
| `mise run test al-media` | Pass | 266 passed / 0 failed（前回 pin と件数一致） |
| `mise run test al-service` | Pass | 11 passed / 0 failed |
| `mise run check-ui` | Pass | vendor 同期照合 + `tsc --noEmit` |
| `mise run test-ui` | Pass | 113 passed / 36 suites / 0 fail（前回 pin と件数一致） |
| `mise run check-ui-gpui` | Pass | `gpui-test` feature 型検査 exit 0（cold build 3m03s） |

`mise run test` per-package 合計（本 slice 対象 3 package）: al-core 9 / al-media 266 / al-service 11 = **286 passed / 0 failed**。

## NotRun / Unsupported / Deferred

- interactive Windows GUI-L2（実 Window・実入力・focus・描画・IME/DPI）: Deferred / NotRun。本 worker は headless lane のみ実施。`test-ui-gpui-real`（interactive opt-in）は未実行
- EXT-L3（本番 OS Audio/MIDI API・実 Plugin ABI、製品提供機能に限る）: Deferred / NotRun
- macOS/Linux OS-L1・3OS 統合 CI: Deferred / NotRun
- exact target `60519d02` の upstream `ci`/`daily-ci`/`consumer-verify` run: 未観測 NotRun/unknown
- cross-consumer tuple（ruviform/audio-lens/synvelis 同一 SHA 組合せ）・Synvelis independent result: Deferred / NotRun
- `lint-ui-gpui`・`test-ui-gpui`・`build-ui-gpui`・`check-full`・`lint-full`・`test-full`・`build-full`・`check-cli-headless`・`verify-toolchain`: NotRun（task 指定 lane は per-package check/lint/test + check-ui-gpui で網羅済み）
- al-core/al-media/al-service 以外の package（al-job/al-cli/al-dataset/al-locate/al-analysis/al-gui/al-testkit/al-observability）の check/lint/test: NotRun（upstream production diff は bridge crate のみで AL から未到達、task 指定の代表 lane に比例。前回 slice は全 11 package 実施済み）
- `test-formal`（proptest）・`test-formal-kani`（Kani）: NotRun（本 slice の指定 lane 外）
- `bench-frozen` 性能回帰 gate: NotRun（手動 opt-in lane、今回は非対象）
- merge 後 main 統合 CI: 対象外（merge 判断は Coordinator）

## 採否と rollback

採用（この slice の Windows headless 範囲で全 lane Pass、API 破壊・consumer 回帰は検出されず。upstream 差分は `ruviform-audio-plugin-bridge` の vault retention 修正 + test/evidence で、AL から到達不能な crate に閉じる）。rollback 条件: ruviform 起因の compile/test/oracle 失敗が AL 編集範囲で修正不能な場合、`node tools/update-ruviform-rev.mjs 050e469b6dcd38d72aa3f98116e8dcae9933dc6b` → `mise run sync-ui-deps` → `mise exec -- cargo fetch --locked` → pin guard 再実行で旧 pin へ復帰。本 slice では rollback 未実施。

upstream drift は終了時点で `60519d02`（target と一致）。本 slice の検証済み target は `60519d02` に固定する。
