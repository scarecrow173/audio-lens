# AL #127: Ruviform `bc7bde6b` rev-watch / Windows headless 検証

## 対象と環境

- 2026-12-13、Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`。mise 管理 toolchain、rustc/cargo `1.99.0`（`mise run verify-toolchain` Pass）。
- AudioLens base: `61ea883b310a8af7ad951a2cdf5af81594e40b4b`（`origin/main` HEAD、branch `wip/rev-bc7bde6b`）。
- Ruviform: `1b68a19772a3a8a335111254d37f2aae129ef95c` → `bc7bde6b0dd8fce5c73102051d3bb689133ca963`。`Cargo.lock` resolved SHA も `bc7bde6b0dd8fce5c73102051d3bb689133ca963`（25 packages 単一 SHA）。
- worktree: `G:\orca\workspaces\audio-lens\al-rev-bc7bde6b`。`mise run setup` / `mise run setup-ui`（npm ci 10 packages）/ `cargo fetch --locked` で生成資産を復元した。

## upstream drift

作業開始時・lane 完了時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` はいずれも候補 `bc7bde6b0dd8fce5c73102051d3bb689133ca963` で drift なし。AudioLens `origin/main` も base `61ea883b` のまま。

## 上流差分と AudioLens の利用範囲

`1b68a197..bc7bde6b` は実測 23 commits / 131 files（+23,714/−1,010）。crates 配下 85 files、docs 23、evidence 12、その他は upstream `Cargo.lock`・`POLICIES.md`・`AGENTS.md`・`README.md`・`apm.lock.yaml`・`mise.toml`/`mise.ci.toml`/lock・`.github`。upstream `ui/` TypeScript source の差分は 0 files（vendor 内容は不変、`REV` のみ同期）。

commit を issue 領域で分類すると rf#316（5、graph feedback contract / LoopAssessor / condensation-DAG schedule / bounded scheduling mode）、rf#318（5、chunk delivery class certification / param quantization / ControlChunkPlan install・composition / held-value priming）、rf#315（3、ResamplePlan streaming overlap / online weighted LSQ / clock-gap interval splitting）、rf#317（4、NoteIdentity note tracking / canonical→CLAP UMP Midi2 encode / CLAP UMP decode / MIDI 2.0 UMP・MPE vocabulary）、rf#1242（2、SendGuiPointer wire verb + Phase 3 pointer lane / Phase 2 observation lane test）、rf#465（1、WebView 台帳再監査 doc）、残りは chore（apm/mise pin）と fix（audio-test clippy doc）に分かれる。

AL lock 内で source diff を持つ crate と分類:

| crate | files | 分類 |
| --- | ---: | --- |
| `ruviform-media-core` | 3 | `midi2.rs` 新規 module（MIDI 2.0 UMP/MPE 語彙・decoder・conversion boundary、rf#317 additive）+ `midi.rs` per-note controller/expression/`NoteIdentity` 語彙拡張 + `lib.rs` re-export。`LedgerKey` の root re-export は外れたが型自体は `NoteLedger` 内部で存続。AL は midi 型を未使用。`clock_sync` module は前 pin 時点で導入済みで本 range 差分なし |
| `ruviform-numeric` | 2 | `resample.rs` +611: `ResamplePlan::streaming()` / `StreamingResampler` の追加と内部実装の `fir_output` 抽出（rf#315、公開 API は additive のみ・削除 `pub` item 0）。one-shot `resample`/`resample_into`/`ResampleParams::ALGORITHM_ID` は不変。`lib.rs` は rt_tests 追記のみ |
| `ruviform-audio-core` | 1 | `midi_input.rs` 新規 module（rf#317）。`device.rs` の `clock_sync_capability()` は前 pin 時点の変更で本 range 差分なし |
| `ruviform-audio-test` | 4 | `clock_intervals.rs` 新規 + `clock_fit.rs`/`clock_sync.rs` 拡張 + `lib.rs` export 1 行（rf#315 clock-sync fixture 系）。`oracle`/`pcm` module は差分 0 で rf628 surface 不変 |
| `ruviform-audio` | 10 | `src/typed/{compile,feedback,feedback_cost_poc,mod,runtime}.rs` + bench + `Cargo.toml` + tests（rf#316 feedback/loop assessment、rf#315 cost PoC）。transitive compile surface のみ、AL direct use 0 件 |
| `ruviform-graph` | 4 | `lib.rs`/`mapping.rs`/`validate.rs` + `tests/feedback_ex.rs`（rf#316 feedback contract）。transitive のみ |
| `ruviform-plugin-core` | 11 | `boundary.rs`/`control_delivery.rs`/`event.rs`/`lib.rs`/`param_snapshot.rs`/`param_write.rs`/`plugin.rs`/`transport_bridge.rs`/`wire.rs` + tests（rf#318 delivery contract）。transitive のみ |
| `ruviform-plugin-host` | 6 | `command.rs`/`composite.rs`/`host.rs`/`l1/mod.rs`/`lib.rs` + `bin/l1-test-worker.rs`（rf#1242 docked-attach Phase 2-3）。transitive のみ |
| `ruviform-audio-plugin-bridge` | 15 | `attach.rs`/`cap.rs`/`control*.rs`/`dispatch.rs`/`lib.rs`/`node.rs`/`status.rs`/`target.rs`/`vault.rs` + 5 tests（rf#318 chunk/control delivery + rf#317 MIDI delivery）。transitive のみ |

AL 依存木外（直接依存も推移的 compile surface にも入らない）: `ruviform-plugin-{clap,vst3,test-clap,test-vst3,dock-test,export}`、upstream `ui/`、docs/evidence、workflow 非変更。`ruviform-media-io` は本 range 差分なし（`derived.rs` は前 pin `1b68a197` の導入分）。

AL direct use の確認: `ruviform_numeric` は `al-analysis`（`bands`/`vec`/`corr`/`conv`、bench 含む）と `al-locate/src/normalize.rs`（`resample::{ResampleParams, ResamplePlan}`）が使用。resample の既存 API は差分なしで additive のみ（公開 item 削除 0、全 test lane で実証）。`ruviform_audio_test` の import は `crates/al-analysis/tests/rf628_oracle.rs` の `oracle::{PcmCompare, pcm_assert_eq, pcm_reference_block}` と `pcm::{PcmFixture, PcmPattern, PcmScenario, PcmSegment}` のみ（差分 0 の module）。`ruviform_audio`/`ruviform_graph`/`ruviform_plugin_*` の direct use は 0 件。`ruviform-media-core`/`audio-core` の利用型はいずれも差分なし（compile + 全 test lane で実証）。新 API（MIDI 2.0 UMP / streaming resampler / typed-graph feedback / control delivery / docked-attach Phase 2-3）の AL 側採用は見送り — opt-in・別ドメイン・製品需要未定義のため。

upstream `Cargo.lock` の差分は `ruviform-audio` の dev-dep `criterion` edge 追加のみ（bench 用、consumer graph に伝播しない）。AL `Cargo.toml` manifest は非変更、lockfile-primary 維持。`cargo update` は ruviform source fragment のみ更新し crates.io 依存・gpui rev は不変（"114 unchanged dependencies behind latest"）。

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
