# AL #127: Ruviform `c7f9ed8d` rev-watch / Windows headless 検証

## 対象と環境

- 2026-12-13、Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`。mise 管理 toolchain、rustc/cargo `1.99.0`。
- AudioLens base: `414d071aef1a00162a601381f11b9768d8f92fe5`（`origin/main` HEAD、PR #442 merge、worktree branch `scarecrow173/al-rev-c7f9ed8d`、push 先 `wip/rev-c7f9ed8d`）。
- Ruviform: `a14dc135deed95d235e9c414f8fe54631c33cfa0` → `c7f9ed8d9820e6791f97321a69d60137c8edf1eb`。`Cargo.lock` resolved SHA も `c7f9ed8d9820e6791f97321a69d60137c8edf1eb`（25 packages 単一 SHA）。
- worktree: `G:\orca\workspaces\audio-lens\al-rev-c7f9ed8d`。`mise run setup` / `mise run setup-ui`（npm ci 10 packages）で生成資産を復元した。

## upstream drift

`git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は lane 完了時点で `c7f9ed8d9820e6791f97321a69d60137c8edf1eb` — target と一致、post-target drift なし。AudioLens `origin/main` は base `414d071a` のまま drift なし。

## 上流差分と AudioLens の利用範囲

`a14dc135..c7f9ed8d` は実測 1 merge commit（PR #1314、rf#1242 C3.3/C3.4 editor lifecycle slices）+ 1 test commit（`9e0fabcb` restore C3.3/C3.4 editor lifecycle slices、Refs #1242）の計 2 commits / **18 files、+1252/−60**。変更は `crates/ruviform-plugin-dock-test/`（test-only PoC crate）・`crates/ruviform-plugin-test-vst3/`（test fixture）と `evidence/rf1242/` のみ:

| file | 差分 | 分類 |
| --- | ---: | --- |
| `ruviform-plugin-dock-test/src/bin/plugin-dock-c3-lifecycle.rs` | +6/−6 | test-only: C3 lifecycle bin 更新 |
| `ruviform-plugin-dock-test/src/c2_poc/lifecycle.rs` | +984/−19 | test-only: C3.3/C3.4 editor lifecycle slice 追加 |
| `ruviform-plugin-test-vst3/src/editor_view.rs` | +68/−0 | test-only fixture: editor view 追加 |
| `evidence/rf1242/`（15 files） | — | upstream evidence（phase3-lifecycle-evidence-run1..run13.jsonl + 集約 jsonl/md） |

upstream `Cargo.toml`/`Cargo.lock`/`ui/` の差分は 0 files。production crate（AL が依存する ruviform-* 全 25 package を含む）のコード差分は 0 — test-only 分類を `git log`/`git diff` で再確認済み。`ruviform-plugin-dock-test` / `ruviform-plugin-test-vst3` は AL の依存木に存在しない（Cargo.lock 非収録）。AL `Cargo.toml` manifest は非変更、lockfile-primary 維持。`cargo update` は ruviform source fragment のみ更新し crates.io 依存・gpui rev は不変（"114 unchanged dependencies behind latest"）。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | lane 完了時 `c7f9ed8d`（target と一致、drift なし） |
| `node tools/update-ruviform-rev.mjs c7f9ed8d9820e6791f97321a69d60137c8edf1eb` | 0 | 25 packages を候補 SHA へ atomic 更新 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform` を `c7f9ed8d98` で再生成、`REV` 一致 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立（補助証拠） |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA `c7f9ed8d` |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match` |
| `node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor 実在 + REV 一致 |

`Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新のみ（50 行 = 25 削除 + 25 追加）。package 追加・削除、無関係 version/source bump、gpui source switch なし。`Cargo.toml` 差分なし。`mise run setup` が生成した `apm.lock.yaml` の cursor/plugins resolved_commit drift は本 slice と無関係のため revert し、commit 対象外とした。upstream `ui/` TS source 差分 0 のため vendor 内容は REV 以外不変。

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
| `mise run check-ui-gpui` | Pass | `gpui-test` feature 型検査 exit 0 |

`mise run test` per-package 合計（本 slice 対象 3 package）: al-core 9 / al-media 266 / al-service 11 = **286 passed / 0 failed**。

## NotRun / Unsupported / Deferred

- interactive Windows GUI-L2（実 Window・実入力・focus・描画・IME/DPI）: Deferred / NotRun。本 worker は headless lane のみ実施。`test-ui-gpui-real`（interactive opt-in）は未実行
- EXT-L3（本番 OS Audio/MIDI API・実 Plugin ABI、製品提供機能に限る）: Deferred / NotRun
- macOS/Linux OS-L1・3OS 統合 CI: Deferred / NotRun
- exact target `c7f9ed8d` の upstream `ci`/`daily-ci`/`consumer-verify` run: 未観測 NotRun/unknown
- cross-consumer tuple（ruviform/audio-lens/synvelis 同一 SHA 組合せ）・Synvelis independent result: Deferred / NotRun
- `lint-ui-gpui`・`test-ui-gpui`・`build-ui-gpui`・`check-full`・`lint-full`・`test-full`・`build-full`・`check-cli-headless`・`verify-toolchain`: NotRun（task 指定 lane は per-package check/lint/test + check-ui-gpui で網羅済み）
- al-core/al-media/al-service 以外の package（al-job/al-cli/al-dataset/al-locate/al-analysis/al-gui/al-testkit/al-observability）の check/lint/test: NotRun（upstream production diff 0 のため task 指定の代表 lane に比例。前回 slice は全 11 package 実施済み）
- `test-formal`（proptest）・`test-formal-kani`（Kani）: NotRun（本 slice の指定 lane 外）
- `bench-frozen` 性能回帰 gate: NotRun（手動 opt-in lane、今回は非対象）
- merge 後 main 統合 CI: 対象外（merge 判断は Coordinator）

## 採否と rollback

採用（この slice の Windows headless 範囲で全 lane Pass、API 破壊・consumer 回帰は検出されず。upstream 差分は test-only PoC lane + evidence のみで production 挙動変更なし）。rollback 条件: ruviform 起因の compile/test/oracle 失敗が AL 編集範囲で修正不能な場合、`node tools/update-ruviform-rev.mjs a14dc135deed95d235e9c414f8fe54631c33cfa0` → `mise run sync-ui-deps` → `mise exec -- cargo fetch --locked` → pin guard 再実行で旧 pin へ復帰。本 slice では rollback 未実施。

upstream drift は終了時点で `c7f9ed8d`（target と一致）。本 slice の検証済み target は `c7f9ed8d` に固定する。
