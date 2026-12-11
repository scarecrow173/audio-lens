# AL #127: Ruviform `1b68a197` rev-watch / Windows headless 検証

## 対象と環境

- 2026-12-12、Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`。mise 管理 toolchain、rustc/cargo `1.99.1`（`mise run verify-toolchain` Pass）。
- AudioLens base: `4283aa75cf672ee84c0f90cbd759ec753781a0e4`（`origin/main` HEAD、branch `chore/127-ruviform-pin-1b68a197`）。
- Ruviform: `41b54eccc860dd2b91ed1620d6b8272464b9391b` → `1b68a19772a3a8a335111254d37f2aae129ef95c`。`Cargo.lock` resolved SHA も `1b68a19772a3a8a335111254d37f2aae129ef95c`（25 packages 単一 SHA）。
- worktree: `G:\orca\workspaces\audio-lens\al127-next-slice`。生成資産は `sync-ui-deps` / `setup-ui`（npm ci 10 packages）/ `cargo fetch --locked` で復元した。

## upstream drift

作業開始時・lane 完了後・証跡記録時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` はすべて候補 `1b68a19772a3a8a335111254d37f2aae129ef95c` で drift なし。AudioLens `origin/main` も base `4283aa75` のまま。

## 上流差分と AudioLens の利用範囲

`41b54ecc..1b68a197` は実測 83 commits / 112 files（+27,740/−1,645）。crates 配下 62 files、docs 18、evidence 28、その他は upstream `Cargo.lock`・`POLICIES.md`・`AGENTS.md`・`mise.toml`。upstream `ui/` TypeScript source の差分は 0 files（vendor 内容は不変、`REV` のみ同期）。

commit を issue 領域で分類すると rf#1242（17、docked-attach / wire v15 PoC）、rf#318（13、audio-rate control delivery PoC/bench）、rf#316（13、graph feedback contract + `ruviform-audio` typed graph）、rf#315（10、multi-device clock-sync contract + derived-stream provenance）、rf#281（9、OBS acceptance docs/evidence）、rf#317（6、MIDI design docs）、rf#465/rf#1263/rf#1261/rf#867 系（残り）に分かれる。

AL lock 内で source diff を持つ crate と分類:

| crate | files | 分類 |
| --- | ---: | --- |
| `ruviform-media-core` | 2 | `clock_sync.rs` 新規 module（`ClockRelation`/`ClockRateModel`/`ClockSyncCapability`/`evaluate_sync` 等、additive）+ `lib.rs` re-export。既存型・変換契約に差分なし |
| `ruviform-media-io` | 2 | `derived.rs` 新規 module（`DerivedStreamProvenance` 等、native/derived 境界語彙、additive）+ `lib.rs` re-export |
| `ruviform-audio-core` | 1 | `device.rs` の `InputStream`/`OutputStream` に `clock_sync_capability()` default 実装付きメソッド追加（additive、既存実装を壊さない） |
| `ruviform-audio-test` | 5 | `clock_fit.rs`/`clock_sync.rs` 新規 module + `lib.rs` export + dev-dep `ruviform-numeric`（dev-only、comment 明記）。`oracle`/`pcm` module は差分 0 で rf628 surface 不変 |
| `ruviform-audio` | 6 | `src/typed/{compile,feedback,mod,runtime}.rs` + tests（rf#316 feedback/loop assessment）。`ruviform-audio-test` 経由の transitive compile surface のみ、AL direct use 0 件 |
| `ruviform-graph` | 7 | feedback contract 骨格（rf#316）。同上 transitive のみ |
| `ruviform-plugin-core` | 5 | `control_delivery.rs`/`param_write.rs`/`wire.rs`（rf#318 delivery contract、wire 更新）。transitive のみ |
| `ruviform-plugin-host` | 8 | `command.rs`/`composite.rs`/`editor_session.rs`/`l1` + tests（rf#1242 docked-attach Phase 1）。transitive のみ |
| `ruviform-audio-plugin-bridge` | 6 | `control_delivery*.rs` + bench + `Cargo.toml`（criterion dev-dep + bench target、dev-only）。transitive のみ |

AL 依存木外（直接依存も推移的 compile surface にも入らない）: `ruviform-plugin-{clap,vst3,test-clap,test-vst3,dock-test,export}`、upstream `ui/`、docs/evidence、workflow 非変更。

AL direct use の確認: `crates/`・`ui/` で `ruviform_audio_test` の import は `crates/al-analysis/tests/rf628_oracle.rs` の `oracle::{PcmCompare, pcm_assert_eq, pcm_reference_block}` と `pcm::{PcmFixture, PcmPattern, PcmScenario, PcmSegment}` のみ（差分 0 の module）。`ruviform_audio`/`ruviform_graph`/`ruviform_plugin_*` の direct use は 0 件。`ruviform-media-core`/`media-io`/`audio-core` の利用型（`Fact`/`StreamId`/`StreamKind`/`MediaTime`/`TimeBase`/`TimestampProvenance`/`SampleRate`/`SampleFormat`/`NonFinite*`/`AudioBuffer`/`BufferSpec`/`ChannelLayout`/`CodecId`/`Decoder`/`Demuxer`/`Error`/`ErrorKind`/`Frame`/`Packet`/`CodecDescriptor`/`CodecFormat`）はいずれも差分なし。新 API（clock-sync/derived/control-delivery/typed-graph/docked-attach）の AL 側採用は見送り — opt-in・別ドメイン・製品需要未定義のため。

upstream `Cargo.lock` の差分は package 追加・削除・version 変更なし（`criterion` は upstream dev-dep で consumer graph に伝播しない）。AL `Cargo.toml` manifest は非変更、lockfile-primary 維持。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | 開始時・lane 完了時・記録時すべて `1b68a197`。drift なし |
| `node tools/update-ruviform-rev.mjs 1b68a19772a3a8a335111254d37f2aae129ef95c` | 0 | 25 packages を候補 SHA へ更新 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform` を `1b68a197` で再生成、`REV` 一致 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立（補助証拠） |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA `1b68a197` |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match` |
| `node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor 実在 + REV 一致 |

`Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新のみ（50 行 = 25 削除 + 25 追加）。package 追加・削除、無関係 version/source bump、gpui source switch なし。`Cargo.toml` 差分なし。

## Windows headless の実行結果（すべて `mise run` 経由・実測 exit code）

| lane | 結果 | 観測結果 |
| --- | --- | --- |
| `mise run verify-toolchain` | Pass | rustc/cargo 1.99.1、rustfmt+clippy 解決 |
| `mise run fmt` | Pass | `cargo fmt --all -- --check` 差分なし |
| `mise run check-full` | Pass | workspace 全 target 型検査（dev profile）、exit 0 |
| `mise run lint-full` | Pass | biome check + `cargo clippy --workspace --all-targets -D warnings` |
| `mise run test al-core` | Pass | 9 passed / 0 failed |
| `mise run test al-media` | Pass | 266 passed / 0 failed |
| `mise run test al-analysis` | Pass | 152 passed / 0 failed（rf628 oracle 含む） |
| `mise run test al-service` | Pass | 11 passed / 0 failed |
| `mise run test al-locate` | Pass | 97 passed / 0 failed |
| `mise run test al-job` | Pass | 40 passed / 0 failed |
| `mise run test al-dataset` | Pass | 46 passed / 0 failed |
| `mise run test al-observability` | Pass | 15 passed / 0 failed |
| `mise run test al-cli` | Pass | 50 passed / 0 failed |
| `mise run test al-testkit` | Pass | 24 passed / 0 failed |
| `mise run test al-gui` | Pass | 100 passed / 0 failed |
| `mise run test al-cli --test obs_noninterference` | Pass | 2 passed / 0 failed（wall 45.73s） |
| `mise run test al-cli --test observability` | Pass | 13 passed / 0 failed |
| `mise run test al-analysis --test rf628_oracle` | Pass | 7 passed / 0 failed（長尺 scenario 実走 110.58s） |
| `mise run check-cli-headless` | Pass | 10 headless crates、GUI/GPU/WebView framework 依存なし |
| `mise run test-formal` | Pass | 22 passed / 0 failed（proptest。Kani 証明ではない） |
| `mise run setup-ui` | Pass | npm ci 10 packages |
| `mise run check-ui` | Pass | vendor 同期照合 + `tsc --noEmit` |
| `mise run test-ui` | Pass | 113 passed / 36 suites / 0 fail |
| `mise run check-ui-gpui` | Pass | `gpui-test` feature 型検査 |
| `mise run lint-ui-gpui` | Pass | `gpui-test` feature clippy -D warnings |
| `mise run test-ui-gpui` | Pass | 118 passed / 0 failed（Fake/GPUI parity・scenario 含む） |
| `mise run build-ui-gpui` | Pass | `al-desktop`（gpui feature）Native Build/Link、dev profile 1m54s |
| `mise run test-ui-gpui-real-headless` | Pass（形状のみ） | 9 cases すべて `not_run`/`environment_blocked`/`real_window_session=not_started` の fail-closed blocked-probe。実 Window Pass は主張しない。観測後に `evidence/al219/gui-real-headless.jsonl` を元バイト復元 |
| `mise exec -- prek run --all-files` | Pass | 全 hook Passed（biome --write 差分なし） |

Rust test 合計: 810 passed / 0 failed（workspace 全 11 package）。OBS oracle 別 lane・rf628 oracle 別 lane を含めても失敗・ignore は 0。test 件数は前回 full audit（pin `41b54ecc`、PR #411）と全 package で一致。

## NotRun / Unsupported / Deferred

- interactive Windows GUI-L2（実 Window・実入力・focus・描画・IME/DPI）: Deferred / NotRun。本 worker は headless lane のみ実施。`test-ui-gpui-real`（interactive opt-in）は未実行
- EXT-L3（本番 OS Audio/MIDI API・実 Plugin ABI、製品提供機能に限る）: Deferred / NotRun
- macOS/Linux OS-L1・3OS 統合 CI: Deferred / NotRun
- exact target `1b68a197` の upstream `ci`/`daily-ci`/`consumer-verify` run: 未観測 NotRun/unknown（dispatch 情報 lane でありローカル実測の代替ではない）
- cross-consumer tuple（ruviform/audio-lens/synvelis 同一 SHA 組合せ）・Synvelis independent result: Deferred / NotRun
- Kani / `test-formal-kani`: NotRun（環境ゲート。`test-formal` proptest 22 pass は実施済み）
- `bench-frozen` 性能回帰 gate: NotRun（手動 opt-in lane、今回は非対象）
- merge 後 main 統合 CI: 対象外（merge 判断は Coordinator）
- rf#1171 oracle の AL 側消費移行・新規 upstream API（clock-sync/derived/control-delivery/typed-graph/docked-attach）の AL 採用: 後続 slice（採用 gate 未定義）

## 採否と rollback

採用（この slice の Windows headless 範囲で全 lane Pass、API 破壊・consumer 回帰は検出されず）。rollback 条件: ruviform 起因の compile/test/oracle 失敗が AL 編集範囲で修正不能な場合、`node tools/update-ruviform-rev.mjs 41b54eccc860dd2b91ed1620d6b8272464b9391b` → `mise run sync-ui-deps` → `mise exec -- cargo fetch --locked` → pin guard 再実行で旧 pin へ復帰。本 slice では rollback 未実施。

upstream drift は終了時点でなし。post-target drift が発生した場合は次回 rev-watch slice の対象とし、本 slice の検証済み target は `1b68a197` に固定する。
