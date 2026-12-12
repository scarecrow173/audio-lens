# AL #127: Ruviform `bc7bde6b` rev-watch / Windows headless 検証

## 対象と環境

- 2026-12-13、Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`。mise 管理 toolchain、rustc/cargo `1.99.0`（`mise run verify-toolchain` Pass）。
- AudioLens base: `61ea883b310a8af7ad951a2cdf5af81594e40b4b`（`origin/main` HEAD、branch `wip/rev-bc7bde6b`）。
- Ruviform: `1b68a19772a3a8a335111254d37f2aae129ef95c` → `bc7bde6b0dd8fce5c73102051d3bb689133ca963`。`Cargo.lock` resolved SHA も `bc7bde6b0dd8fce5c73102051d3bb689133ca963`（25 packages 単一 SHA）。
- worktree: `G:\orca\workspaces\audio-lens\al-rev-bc7bde6b`。`mise run setup` / `mise run setup-ui`（npm ci 10 packages）/ `cargo fetch --locked` で生成資産を復元した。

## upstream drift

作業開始時・lane 完了時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` はいずれも候補 `bc7bde6b0dd8fce5c73102051d3bb689133ca963` で drift なし。AudioLens `origin/main` も base `61ea883b` のまま。

## 上流差分と AudioLens の利用範囲

`1b68a197..bc7bde6b` は実測 106 commits / 192 files（+51,090/−2,291）。crates 配下 115 files、docs 29、evidence 37、その他は upstream `Cargo.lock`・`POLICIES.md`・`AGENTS.md`・`mise.toml`/`mise.ci.toml`/lock・`.github`。upstream `ui/` TypeScript source の差分は 0 files（vendor 内容は不変、`REV` のみ同期）。

commit を issue 領域で分類すると rf#1242（19、docked-attach / wire v15 PoC Phase 2-3）、rf#318（18、audio-rate control delivery / Event Chunks wire / ControlChunkPlan）、rf#316（18、graph feedback contract / loop assessment / typed graph）、rf#315（13、clock-sync contract + `ResamplePlan` streaming/overlap + derived-stream provenance）、rf#317（10、MIDI 2.0 UMP/MPE vocabulary・decoder・conversion boundary）、rf#281（9）、rf#465（4）、rf#1263/rf#1261（各 2）、rf#867・rf#1283（各 1）、残りは chore/docs 系に分かれる。

AL lock 内で source diff を持つ crate と分類:

| crate | files | 分類 |
| --- | ---: | --- |
| `ruviform-media-core` | 4 | `clock_sync.rs`（Issue #315 clock-domain 語彙、additive）と `midi2.rs`（MIDI 2.0 UMP 語彙、additive）の新規 module + `midi.rs` の per-note controller/expression/`NoteIdentity` 語彙拡張 + `lib.rs` re-export。`LedgerKey` の root re-export は外れたが型自体は `NoteLedger` 内部で存続。AL は midi 型を未使用 |
| `ruviform-media-io` | 2 | `derived.rs` 新規 module（derived-stream provenance、additive）+ `lib.rs` re-export |
| `ruviform-numeric` | 2 | `resample.rs` +611: `ResamplePlan::streaming()` / `StreamingResampler` の追加（rf#315、additive）。one-shot `resample`/`resample_into`/`ResampleParams::ALGORITHM_ID` は不変。`lib.rs` は rt_tests 追記のみ |
| `ruviform-audio-core` | 2 | `device.rs` +39: `InputStream`/`OutputStream` に default 実装付き `clock_sync_capability()` 追加（additive）。`midi_input.rs` 新規 module |
| `ruviform-audio-test` | 6 | `clock_fit.rs`/`clock_intervals.rs`/`clock_sync.rs` 新規 module + `lib.rs` export + dev-dep `ruviform-numeric`（dev-only）+ `tests/resample_compare.rs`。`oracle`/`pcm` module は差分 0 で rf628 surface 不変 |
| `ruviform-audio` | 11 | rf#316 typed graph / feedback（`src/typed/*` 等）。transitive compile surface のみ、AL direct use 0 件 |
| `ruviform-graph` | 7 | rf#316 feedback contract / loop assessment。transitive のみ |
| `ruviform-plugin-core` | 11 | rf#318 control delivery / wire / param write。transitive のみ |
| `ruviform-plugin-host` | 11 | rf#1242 docked-attach Phase 2-3 / editor session / l1。transitive のみ |
| `ruviform-audio-plugin-bridge` | 19 | rf#318 delivery contract / chunk call composition。transitive のみ |

AL 依存木外（直接依存も推移的 compile surface にも入らない）: `ruviform-plugin-{clap,vst3,test-clap,test-vst3,dock-test,export}`、`ruviform-ui-webview`、upstream `ui/`、docs/evidence、workflow 非変更。

AL direct use の確認: `ruviform_numeric` は `al-analysis`（`bands`/`vec`/`corr`/`conv`、bench 含む）と `al-locate/src/normalize.rs`（`resample::{ResampleParams, ResamplePlan}`）が使用。resample の既存 API は差分なしで additive のみ。`ruviform_audio_test` の import は `crates/al-analysis/tests/rf628_oracle.rs` の `oracle::{PcmCompare, pcm_assert_eq, pcm_reference_block}` と `pcm::{PcmFixture, PcmPattern, PcmScenario, PcmSegment}` のみ（差分 0 の module）。`ruviform_audio`/`ruviform_graph`/`ruviform_plugin_*` の direct use は 0 件。`ruviform-media-core`/`media-io`/`audio-core` の利用型はいずれも差分なし（compile + 全 test lane で実証）。新 API（clock-sync/derived/streaming-resampler/MIDI 2.0/typed-graph/control-delivery/docked-attach）の AL 側採用は見送り — opt-in・別ドメイン・製品需要未定義のため。

upstream `Cargo.lock` の差分は `ruviform-audio-test` の dev-dep 追加（path 依存、consumer graph に伝播しない）のみ。AL `Cargo.toml` manifest は非変更、lockfile-primary 維持。`cargo update` は ruviform source fragment のみ更新し crates.io 依存・gpui rev は不変（"114 unchanged dependencies behind latest"）。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | 開始時・完了時とも `bc7bde6b`。drift なし |
| `node tools/update-ruviform-rev.mjs bc7bde6b0dd8fce5c73102051d3bb689133ca963` | 0 | 25 packages を候補 SHA へ atomic 更新 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform` を `bc7bde6b0d` で再生成、`REV` 一致 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立（補助証拠） |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA `bc7bde6b` |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match` |
| `node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor 実在 + REV 一致 |

`Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新のみ（50 行 = 25 削除 + 25 追加）。package 追加・削除、無関係 version/source bump、gpui source switch なし。`Cargo.toml` 差分なし。`mise run setup` が生成した `apm.lock.yaml` の cursor/plugins resolved_commit drift は本 slice と無関係のため revert し、commit 対象外とした。

## Windows headless の実行結果（すべて `mise run` 経由・実測 exit code）

| lane | 結果 | 観測結果 |
| --- | --- | --- |
| `mise run setup` | Pass | apm install + prek install + git-lfs 復元 |
| `mise run verify-toolchain` | Pass | rustc/cargo 1.99.0、rustfmt+clippy 解決 |
| `mise run fmt` | Pass | `cargo fmt --all -- --check` 差分なし |
| `mise run check-full` | Pass | workspace 全 target 型検査（dev profile）、exit 0 |
| `mise run check-cli-headless` | Pass | 10 headless crates、GUI/GPU/WebView framework 依存なし |
| `mise run check <pkg>` × 11 | Pass | al-core/al-job/al-cli/al-media/al-dataset/al-locate/al-analysis/al-service/al-gui/al-testkit/al-observability 全て exit 0 |
| `mise run lint <pkg>` × 11 | Pass | 同上、clippy `-D warnings` 全て exit 0 |
| `mise run test <pkg>` × 11 | Pass | 下表参照、全て exit 0 |
| `mise run setup-ui` | Pass | npm ci 10 packages |
| `mise run check-ui` | Pass | vendor 同期照合 + `tsc --noEmit` |
| `mise run test-ui` | Pass | 113 passed / 36 suites / 0 fail |
| `mise run check-ui-gpui` | Pass | `gpui-test` feature 型検査（dev profile 2m34s） |
| `mise run lint-ui-gpui` | Pass | `gpui-test` feature clippy `-D warnings` |
| `mise run test-ui-gpui` | Pass | 118 passed / 0 failed（17 test binaries、Fake/GPUI parity・scenario 含む） |

`mise run test` per-package 合計: al-core 9 / al-job 40 / al-cli 50 / al-media 266 / al-dataset 46 / al-locate 97 / al-analysis 152 / al-service 11 / al-gui 100 / al-testkit 24 / al-observability 15 = **810 passed / 0 failed**（workspace 全 11 package、前回 pin `1b68a197` と全 package で件数一致）。

## NotRun / Unsupported / Deferred

- interactive Windows GUI-L2（実 Window・実入力・focus・描画・IME/DPI）: Deferred / NotRun。本 worker は headless lane のみ実施。`test-ui-gpui-real`（interactive opt-in）は未実行
- EXT-L3（本番 OS Audio/MIDI API・実 Plugin ABI、製品提供機能に限る）: Deferred / NotRun
- macOS/Linux OS-L1・3OS 統合 CI: Deferred / NotRun
- exact target `bc7bde6b` の upstream `ci`/`daily-ci`/`consumer-verify` run: 未観測 NotRun/unknown
- cross-consumer tuple（ruviform/audio-lens/synvelis 同一 SHA 組合せ）・Synvelis independent result: Deferred / NotRun
- `lint-full`（biome check + workspace clippy）・`test-full`・`build-full`・`build-ui-gpui`: NotRun（task 指定 lane は per-package check/lint/test で網羅済み。`check-full` は実施済み）
- `test-formal`（proptest）・`test-formal-kani`（Kani）: NotRun（本 slice の指定 lane 外。前回 slice の Pass を本 rev へ転用しない）
- `bench-frozen` 性能回帰 gate: NotRun（手動 opt-in lane、今回は非対象）
- merge 後 main 統合 CI: 対象外（merge 判断は Coordinator）
- 新規 upstream API（clock-sync/derived/streaming-resampler/MIDI 2.0/typed-graph/control-delivery/docked-attach）の AL 採用: 後続 slice（採用 gate 未定義）

## 採否と rollback

採用（この slice の Windows headless 範囲で全 lane Pass、API 破壊・consumer 回帰は検出されず）。rollback 条件: ruviform 起因の compile/test/oracle 失敗が AL 編集範囲で修正不能な場合、`node tools/update-ruviform-rev.mjs 1b68a19772a3a8a335111254d37f2aae129ef95c` → `mise run sync-ui-deps` → `mise exec -- cargo fetch --locked` → pin guard 再実行で旧 pin へ復帰。本 slice では rollback 未実施。

upstream drift は終了時点でなし。post-target drift が発生した場合は次回 rev-watch slice の対象とし、本 slice の検証済み target は `bc7bde6b` に固定する。
