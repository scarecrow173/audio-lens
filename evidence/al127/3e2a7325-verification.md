# AL #127: Ruviform `3e2a7325` rev-watch / Windows headless 検証

## 対象と環境

- 2026-12-13、Windows 11 Pro `10.0.26300.10248`、`x86_64-pc-windows-msvc`。mise 管理 toolchain、rustc/cargo `1.99.0`。
- AudioLens base: `d05342e1d28ede55b5dbdfeff76f59c05a6b5458`（`origin/main` HEAD、branch `wip/rev-3e2a7325`）。
- Ruviform: `bc7bde6b0dd8fce5c73102051d3bb689133ca963` → `3e2a732566bf95c00474449c76eee1a95ac6dab0`。`Cargo.lock` resolved SHA も `3e2a732566bf95c00474449c76eee1a95ac6dab0`（25 packages 単一 SHA）。
- worktree: `G:\orca\workspaces\audio-lens\al-rev-3e2a7325`。`mise run setup` / `mise run setup-ui`（npm ci 10 packages）/ `cargo fetch --locked` で生成資産を復元した。

## upstream drift

作業開始時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は候補 `3e2a732566bf95c00474449c76eee1a95ac6dab0` で一致。lane 完了時には `4c27c3e2773d803cc4ab8ffe5b9b68af34526847`（PR #1312、rf#1242 plugin-dock C3 lifecycle PoC lane、test-only 系）へ post-target drift が発生。追い直しは行わず、本 slice の検証済み target は `3e2a7325` に固定する（`4c27c3e` は次回 rev-watch slice の対象）。AudioLens `origin/main` は base `d05342e1` のまま drift なし。

## 上流差分と AudioLens の利用範囲

`bc7bde6b..3e2a7325` は実測 1 merge commit（PR #1311、rf#1296 slice A）+ 1 test commit（`7567b56`）の計 2 commits / **2 files、+204/−11**。変更は `crates/ruviform-audio-plugin-bridge/` のみ:

| file | 差分 | 分類 |
| --- | ---: | --- |
| `src/control.rs` | 2 hunks、doc comment のみ | rustdoc link 修飾（`crate::MAX_MERGE_SOURCES` → `ruviform_plugin_core::MAX_MERGE_SOURCES`、`ControlDeliveryClass` 同様）。production code 差分 0 |
| `tests/control_chunk_delivery.rs` | +204 | test-only: `assert_no_alloc::AllocDisabler` global allocator + `RtPlugin` fixture + installed chunk-plan merge の RT no-alloc test 追加。dev-dep は既存（`Cargo.toml` 差分なし） |

upstream `Cargo.toml`/`Cargo.lock`/`ui/`/docs/evidence/workflow の差分は 0 files。AL `Cargo.toml` manifest は非変更、lockfile-primary 維持。`cargo update` は ruviform source fragment のみ更新し crates.io 依存・gpui rev は不変（"114 unchanged dependencies behind latest"）。

AL 依存木での位置: `ruviform-audio-plugin-bridge` は `ruviform-audio-test` 経由の transitive compile surface のみ（AL 直接依存・直接 use とも 0 件、前回 slice と同じ）。lib 差分が doc comment のみのため compile 影響なし。変更 crate を含む全 lane（check/lint/test × 11 package + gpui feature lane）で実証済み。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | 開始時 `3e2a7325`、完了時 `4c27c3e`（post-target drift、上記参照） |
| `node tools/update-ruviform-rev.mjs 3e2a732566bf95c00474449c76eee1a95ac6dab0` | 0 | 25 packages を候補 SHA へ atomic 更新 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform` を `3e2a732566` で再生成、`REV` 一致 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立（補助証拠） |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA `3e2a7325` |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match` |
| `node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor 実在 + REV 一致 |

`Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新のみ（50 行 = 25 削除 + 25 追加）。package 追加・削除、無関係 version/source bump、gpui source switch なし。`Cargo.toml` 差分なし。`mise run setup` が生成した `apm.lock.yaml` の cursor/plugins resolved_commit drift は本 slice と無関係のため revert し、commit 対象外とした。upstream `ui/` TS source 差分 0 のため vendor 内容は REV 以外不変。

## Windows headless の実行結果（すべて `mise run` 経由・実測 exit code）

| lane | 結果 | 観測結果 |
| --- | --- | --- |
| `mise run setup` | Pass | apm install + prek install + git-lfs 復元 |
| `mise run setup-ui` | Pass | npm ci 10 packages |
| `mise run fmt` | Pass | `cargo fmt --all -- --check` 差分なし |
| `mise run check <pkg>` × 11 | Pass | al-core/al-job/al-cli/al-media/al-dataset/al-locate/al-analysis/al-service/al-gui/al-testkit/al-observability 全て exit 0 |
| `mise run lint <pkg>` × 11 | Pass | 同上、clippy `-D warnings` 全て exit 0 |
| `mise run test <pkg>` × 11 | Pass | 下表参照、全て exit 0 |
| `mise run check-ui` | Pass | vendor 同期照合 + `tsc --noEmit` |
| `mise run test-ui` | Pass | 113 passed / 36 suites / 0 fail |
| `mise run check-ui-gpui` | Pass | `gpui-test` feature 型検査 |
| `mise run lint-ui-gpui` | Pass | `gpui-test` feature clippy `-D warnings` |
| `mise run test-ui-gpui` | Pass | 118 passed / 0 failed（Fake/GPUI parity・scenario 含む） |

`mise run test` per-package 合計: al-core 9 / al-job 40 / al-cli 50 / al-media 266 / al-dataset 46 / al-locate 97 / al-analysis 152 / al-service 11 / al-gui 100 / al-testkit 24 / al-observability 15 = **810 passed / 0 failed**（workspace 全 11 package、前回 pin `bc7bde6b` と全 package で件数一致）。

## NotRun / Unsupported / Deferred

- interactive Windows GUI-L2（実 Window・実入力・focus・描画・IME/DPI）: Deferred / NotRun。本 worker は headless lane のみ実施。`test-ui-gpui-real`（interactive opt-in）は未実行
- EXT-L3（本番 OS Audio/MIDI API・実 Plugin ABI、製品提供機能に限る）: Deferred / NotRun
- macOS/Linux OS-L1・3OS 統合 CI: Deferred / NotRun
- exact target `3e2a7325` の upstream `ci`/`daily-ci`/`consumer-verify` run: 未観測 NotRun/unknown
- cross-consumer tuple（ruviform/audio-lens/synvelis 同一 SHA 組合せ）・Synvelis independent result: Deferred / NotRun
- `lint-full`（biome check + workspace clippy）・`test-full`・`build-full`・`build-ui-gpui`・`check-full`・`check-cli-headless`・`verify-toolchain`: NotRun（task 指定 lane は per-package check/lint/test で網羅済み）
- `test-formal`（proptest）・`test-formal-kani`（Kani）: NotRun（本 slice の指定 lane 外。前回 slice の Pass を本 rev へ転用しない）
- `bench-frozen` 性能回帰 gate: NotRun（手動 opt-in lane、今回は非対象）
- merge 後 main 統合 CI: 対象外（merge 判断は Coordinator）
- post-target drift `4c27c3e`（rf#1242 plugin-dock C3 lane）の採用評価: 次回 rev-watch slice

## 採否と rollback

採用（この slice の Windows headless 範囲で全 lane Pass、API 破壊・consumer 回帰は検出されず。upstream 差分は rustdoc 修正と test 追加のみで production 挙動変更なし）。rollback 条件: ruviform 起因の compile/test/oracle 失敗が AL 編集範囲で修正不能な場合、`node tools/update-ruviform-rev.mjs bc7bde6b0dd8fce5c73102051d3bb689133ca963` → `mise run sync-ui-deps` → `mise exec -- cargo fetch --locked` → pin guard 再実行で旧 pin へ復帰。本 slice では rollback 未実施。

upstream drift は終了時点で `4c27c3e` へ進行（post-target）。本 slice の検証済み target は `3e2a7325` に固定し、`4c27c3e` 以降は次回 rev-watch slice の対象とする。
