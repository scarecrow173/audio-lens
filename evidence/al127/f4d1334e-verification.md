# ruviform pin `f4d1334e` 検証証拠（AL#127 pin 追従 slice）

## candidate tuple

- ruviform upstream main（開始時確認・最終再確認とも一致）: `f4d1334ef22af7b9781b27166c763512e8b1f44c`
- audio-lens base `origin/main`: `fadd09be1631114f476208099d7e1f2b6dd9990d`
- lockfile resolved SHA: `f4d1334ef22af7b9781b27166c763512e8b1f44c`（25 個の ruviform package が単一 SHA）
- 旧 pin: `36867defc8db395768ddf397bfe746466dcb8542`
- branch: `chore/127-ruviform-pin-f4d1334e`

## 環境

- OS: Windows（MINGW64_NT-10.0-26300 x86_64）、headless worker
- rustc/cargo 1.99.1（`mise run verify-toolchain` exit 0）
- Node.js v26.12.1 / npm 11.20.0 / mise 2026.11.2

## target freeze 再確認

- Worker 開始時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は `f4d1334ef22af7b9781b27166c763512e8b1f44c	refs/heads/main` を返し、target freeze と一致した。
- 時刻記録付き再確認（2026-11-30T13:17:57Z）も同じ stdout だった。audio-lens `origin/main` も `fadd09be1631114f476208099d7e1f2b6dd9990d` で、Coordinator 確定 base と一致した。
- 最終確認（2026-11-30T13:27:49Z）も ruviform main `f4d1334ef22af7b9781b27166c763512e8b1f44c`、audio-lens main `fadd09be1631114f476208099d7e1f2b6dd9990d` で drift はなかった。
- open PR #1057 は 2026-11-30 調査時点で OPEN・未 merge で target に含まれない。target exact の upstream `ci`/`consumer-verify` run は 13:26:14Z と 13:27:49Z の再クエリでともに `[]` だった。

## pin 更新手順（指定順序どおり実行）

| 手順 | コマンド | exit | 結果 |
| --- | --- | ---: | --- |
| upstream 再解決 | `git ls-remote … refs/heads/main` | 0 | `f4d1334e…`（target freeze と一致） |
| pin bump | `node tools/update-ruviform-rev.mjs f4d1334ef22af7b9781b27166c763512e8b1f44c` | 0 | before `36867def` → after `f4d1334e`、25 packages。13:08:13Z–13:08:19Z |
| vendor 同期 | `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform` が `f4d1334e` で再生成（gitignore 済み生成物、commit しない）。wall 10s |
| UI 依存 setup | `mise run setup-ui` | 0 | fresh worktree で `ui/node_modules` が無かったため `npm ci` 実施。10 packages added。pin bump 前の環境準備として実行 |
| fetch | `mise exec -- cargo fetch --locked` | 0 | locked dependency を取得。wall 6s |
| lock guard | `mise run check-ruviform-lock` | 0 | 25 lockfile sources、単一 SHA。wall 2s |
| rev guard | `mise run check-ruviform-rev` | 0 | lockfile-primary mode、REV 一致。wall 2s |
| vendor 必須照合 | `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor REV が lockfile と一致。wall 1s |

## `Cargo.lock` 差分

- 25 insertions / 25 deletions。全て ruviform package の git source fragment の `36867def…` → `f4d1334e…` 置換。
- `[[package]]` の追加・削除なし、ruviform 以外の source/version/checksum/dependencies 行に差分なし。manifest（`Cargo.toml`）非変更を維持。
- package count は 25 のままで、全 ruviform package version は 0.1.0。upstream dependency shape の変化や無関係 dependency の移動は観測されなかった。

## 差分実測（read-only clone `G:/repositry/audio-products/ruviform`）

| 範囲 | commits | files | +/- | 内訳 |
| --- | ---: | ---: | --- | --- |
| `36867def..f4d1334e` | 13 | 150 | +27,059/−1,927 | crates 37（+6,152/−416）、docs 22（+1,544/−70）、evidence 88（+18,671/−1,429）、driver/tooling 3（+692/−12） |
| AL lock 内 production `src/` | — | 13 | +2,306/−78 | `ruviform-audio-plugin-bridge` 2、`ruviform-plugin-core` 8、`ruviform-plugin-host` 3 |
| AL lock 外 adapter/fixture production `src/` | — | 12 | +437/−95 | `ruviform-plugin-clap` 1、`ruviform-plugin-vst3` 1、`ruviform-plugin-export` 1、test fixture 9 |

commit 系列は `7cc2f843` rf#1071 digest runtime、`c6cee58f` rf#1072 expiry、`836c9add` rf#1072 echo-mismatch、`8fcaa773` rf#1009 xrun diagnostics、`d8b0d334` rf#1071 host provenance、`456ff18f` rf#1090 contract docs、`b2c88e29` docs index、`9931eb79` rf#1089 read-only fixture、`85a53977` docs index、`cd2c0011` rf#1009 non-notification capture xrun contract、`15c48c81` rf#1072 Created boundary、`121b4f7c` docs index、`f4d1334e` rf#1090 ParameterSnapshot vocabulary。

## トピック分類と採否

| トピック | 分類 | AL 影響 | 採否 |
| --- | --- | --- | --- |
| rf#1071 digest runtime / host provenance / wire v12 | AL lock 内 `ruviform-plugin-core`/`ruviform-plugin-host`/`ruviform-audio-plugin-bridge` production diff。`PluginProvenance`、instance/artifact identity、`QueryProvenance`/`Provenance`/`WIRE_CAPABILITY_PROVENANCE`、wire v12 | direct use 0 件。AL は offline attestation/plugin boundary を採用しない | 採用（transitive compile surface として。AL 側消費は見送り） |
| rf#1072 expiry / echo-mismatch / Created boundary | expiry と echo-mismatch は negative/fail-closed evidence。`Created` positive cell は現行 VST3/CLAP real ABI scope で `NotApplicable`、positive scope は `Initialized`/`Activated` | direct use 0 件。AL capability Pass ではない | 採用（pin 追随。意味昇格なし） |
| rf#1009 xrun diagnostics / non-notification capture contract | virtual audio driver/tools/docs/evidence。driver diagnostics は cause-isolation evidence であり Pass/Fail oracle ではない | AL lock 外。AL は driver/device provisioning を提供しない | NotApplicable（AL 製品範囲外。分類のみ） |
| rf#1089 read-only parameter fixture | VST3/CLAP `test_gain` fixture evidence。typed reject、plan/ledger 非搭乗、writable positive control、rogue event 不変 oracle、instance isolation | `ruviform-plugin-test-*` は AL lock 外。AL parameter API 採用ではない | NotApplicable（dependency tree 外 fixture evidence） |
| rf#1090 post-attach contract / ParameterSnapshot vocabulary | contract docs + `ruviform-plugin-core` vocabulary。`CapabilityGeneration`、owned `ParameterSnapshot`、enumeration status、bounded validation、fingerprint、tombstone、`ParamRemoved`、`CapabilityGenerationMismatch` | direct use 0 件。wire/host/bridge/adapter/RT path 未接続の語彙追加 | 採用（transitive compile surface として。AL 側消費は見送り） |
| docs index/evidence 残余 | upstream docs index と evidence artifact | AL production compile surface 外 | NotApplicable |

## AL direct use / transitive compile surface

- focused grep（`crates/`・`ui/src`・`tools`）: `OfflineRenderScope`、`HostProvenance`、`CoordinatedCapture`、`ParamWriteRejection`、`CapabilityGeneration`、`ParameterSnapshot`、`PluginNode`、`PluginHost`、`save_state`、`restore_state`、`BeginStateCapture`、`CaptureState`、`attach_with_offline_attestation` はすべて 0 件。
- direct use は `crates/al-media/src/ruviform_backend.rs` の `ruviform_audio_core::SampleFormat` map、rf628 oracle の `ruviform_audio_core::SampleRate` と `ruviform_audio_test::{oracle,pcm}` のみ。
- 補助確認（canonical = mise ではない cargo 単独実行）: `cargo tree --locked -p al-analysis -e normal` に `ruviform-audio`/plugin bridge/core/host は出ず、`-e normal,dev` で `ruviform-audio-test` 経由に出る。plugin/offline/state capture/parameter vocabulary は test dependency 経由の transitive compile surface であり、AL capability 採用ではない。

## canonical 回帰 lane（すべて Windows x86_64 headless、canonical = mise task）

| lane | コマンド | exit | wall | 結果 |
| --- | --- | ---: | ---: | --- |
| toolchain | `mise run verify-toolchain` | 0 | — | Pass。rustc/cargo 1.99.1、rustfmt/clippy 解決 |
| fmt | `mise run fmt` | 0 | 2s | Pass |
| analysis check | `mise run check al-analysis` | 0 | 31s | Pass |
| analysis test | `mise run test al-analysis` | 0 | 217s | Pass。151 passed/0 failed（lib 96、avsync 7、expensive 8、golden 19、reference 12、rf628 oracle 7・長尺 116.53s、ruviform_deps 2）。f64/長尺/PTS/gap/Validity の standing oracle 非回帰 |
| service check | `mise run check al-service` | 0 | 160s | Pass |
| service test | `mise run test al-service` | 0 | 19s | Pass。11 passed/0 failed |
| cli check | `mise run check al-cli` | 0 | 12s | Pass |
| cli test | `mise run test al-cli` | 0 | 50s | Pass。50 passed/0 failed（al_ctl 20、cli 15、obs_noninterference 2・18.88s、observability 13） |
| OBS oracle | `mise run test al-cli --test obs_noninterference` | 0 | 19s | Pass。2 passed/0 failed、test binary 16.98s。candidate `f4d1334e`・AL 本 branch に紐づく AL consumer oracle 証拠。upstream OBS diff 検証・exact consumer-verify・rf#281 Pass・Synvelis 結果ではない |
| headless 分離 | `mise run check-cli-headless` | 0 | 7s | Pass。10 headless crates に GUI/GPU/WebView framework crate なし |
| formal | `mise run test-formal` | 0 | 9s | Pass。formal_containers 7/7、formal_wav 7/7。AL 固有 property suite であり upstream formal/proof evidence の代用ではない |
| gui check | `mise run check al-gui` | 0 | 14s | Pass |
| gui lint | `mise run lint al-gui` | 0 | 10s | Pass（warnings denied） |
| gui test | `mise run test al-gui` | 0 | 37s | Pass。100 passed/0 failed。実 window/pixel Pass ではない |
| ui typecheck | `mise run check-ui` | 0 | 8s | Pass。`tsc --noEmit` |
| ui test | `mise run test-ui` | 0 | 4s | Pass。113 passed/0 failed（36 suites） |
| gpui check | `mise run check-ui-gpui` | 0 | 96s | Pass（gpui-test feature 型チェック） |
| gpui lint | `mise run lint-ui-gpui` | 0 | 12s | Pass（`-D warnings`） |
| gpui test | `mise run test-ui-gpui` | 0 | 131s | Pass。118 passed/0 failed。gpui_parity 12、scenario_gpui 5 を含む Fake/GPUI semantic parity。`gpui_and_fake_run_the_same_scenarios_with_equal_evidence` pass。DrawPlan/pixel/OS input Pass ではない |
| gpui native build | `mise run build-ui-gpui` | 0 | 55s | Pass。gpui fork `v0.2.2-rf2`（`b3144f28`）経由の `al-desktop` Native Build/Link、`Finished dev profile`。アプリ起動・実 GUI 受入ではない |
| real-headless probe | `mise run test-ui-gpui-real-headless` | 0 | 35s | Pass。blocked-probe が 9 case すべて `not_run`+`environment_blocked`・`environment_kind=deterministic-backend`・`real_window_session=not_started` の fail-closed 形状を維持。real-window Pass ではない。probe は `evidence/al219/gui-real-headless.jsonl` を現在 sha で再生成したが lease 外のため commit せず HEAD へ復帰した |

補助観測: `proc-macro-error2 v2.0.1` の future-incompat warning は依存側の既存警告で、本 slice の差分に起因しない。mbx cache mapping warning（git checkout 配下の絶対パス）はキャッシュ効率の警告であり、lane の成败に影響しない。

## upstream covering evidence（再クエリ実測）

- target `f4d1334e` exact の upstream `ci` run は 2026-11-30T13:26:14Z と 13:27:49Z の `gh run list --commit … --workflow ci.yml` で未観測（`[]`）で **NotRun/unknown**。
- target exact の upstream `consumer-verify` run も同時刻のクエリで未観測（`[]`）で **NotRun/unknown**。
- ancestor、scratch pin、旧 pin `36867def` exact の証拠を target exact や実 lock 収斂の Pass に昇格しない。

## 採否と rollback

- 採否: **採用**。pin guard・fetch・全 canonical 回帰 lane が exit 0 で、AL 側コード適合は不要だった。
- rollback 実施: なし。
- rollback 条件: ruviform 起因の Fail が確定した場合、`node tools/update-ruviform-rev.mjs 36867defc8db395768ddf397bfe746466dcb8542` を実行し、`mise run sync-ui-deps`・`check-ruviform-lock`・`check-ruviform-rev`・vendor 必須照合を再実行して直前 pin `36867def` へ復帰する（lockfile-primary、manifest 変更なし）。

## Requirement × Result

| 受入条件（本 slice） | Result | 根拠 |
| --- | --- | --- |
| target/base 再確認と pin bump 一連作業 | Pass | upstream/base drift なし。pin 更新手順全 exit 0。25 packages 単一 SHA、manifest 非変更、vendor REV 一致、無関係 diff なし |
| `36867def..f4d1334e` 実測評価 | Pass | 差分実測表とトピック分類どおり。AL lock 内外と direct/transitive surface を分離 |
| canonical 回帰 lane 実走 | Pass | 上表のとおり全 lane exit 0。rf628 oracle 非回帰、CLI 依存木に GUI 系なし、`al-desktop` Native Build/Link 合格、blocked-probe fail-closed 維持 |
| OBS noninterference oracle の candidate 証拠化 | Pass（partial progress） | candidate SHA・exit 0・2 passed・wall 19s/binary 16.98s を記録。cross-consumer tuple や exact consumer-verify ではない |
| rev-watch 文書と evidence 作成 | Pass | `docs/specs`・`docs/designs`・`docs/test-specs` の 3 点と本文件、`docs/evidence/ruviform-verification.md` 追記 |
| Issue/PR 記録 | Pass | Issue #127 コメントと PR 本文に記載（`Refs #127`、close keyword なし） |

## NotRun / Unsupported / Deferred

| 項目 | 状態 | 理由・後続 |
| --- | --- | --- |
| `mise run test-formal-kani` | NotRun | manual/env-detect lane。本 pin slice の必須ゲートではなく Coordinator 未要求 |
| ruviform 側 formal/Kani lane の再実行 | NotRun | upstream evidence/CI を参照・分類し、AL 側で責務を二重化しない |
| interactive `mise run test-ui-gpui-real` | NotRun | headless worker に interactive desktop なし。blocked-probe で Pass を偽装しない。real GUI-L2 は Coordinator/後続 gate |
| exact target の consumer-verify workflow_dispatch | NotRun | Coordinator が必要と判断した場合のみ。本 slice では未実行で exact run も未観測 |
| cross-consumer tuple（ruviform+AL+synvelis） | Deferred | Coordinator/後続 slice。片 Consumer Pass を両方 Pass に昇格しない |
| interactive Windows real GUI/pixel/OS input/IME | Deferred | GUI-L2 最終受入は後続 |
| 外部実機/EXT-L3、仮想 endpoint provisioning | Unsupported/NotRun | headless worker に実機・driver なし |
| macOS/Linux OS-L1・3OS 統合 CI | Deferred | Daily/branch CI と Coordinator 統合受入。本 slice は Windows local/headless lane のみ |
| rf#1071/rf#1072/rf#1090 系新 API の AL 側消費 | Deferred | 本 slice は pin 追従と transitive compile 非退行まで |
| docs index（`docs/**/README.md`） | NotRun（意図的） | 生成物。Coordinator が統合時に整備する |

## 最終 tree での再検証

文書追加後の tree（rev-watch 3 文書・本 evidence・`docs/evidence/ruviform-verification.md` 追記を含む）に対して実施。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass（`cargo fmt --all -- --check`） |
| `mise exec -- prek run --all-files` | 0 | Pass。trim trailing whitespace、end of files、mixed line ending、UTF-8 BOM、YAML/TOML、private key、biome、actionlint、CI workflow contract hooks すべて pass。illegal Windows names は対象ファイルなしで skipped。文書追記後にも再実行し exit 0 を確認した |

## 共有ファイル / 未対応の作業

- 共有・生成ファイル: `Cargo.lock` は `node tools/update-ruviform-rev.mjs` が生成した 25 件の ruviform source fragment 差分のみ。手編集なし。
- 生成物: `ui/vendor/ruviform` と `ui/vendor/ruviform/REV` は `mise run sync-ui-deps` で再生成したが gitignore 済み生成物なので commit しない。real-headless probe が更新した lease 外 `evidence/al219/gui-real-headless.jsonl` は HEAD へ復帰した。
- docs index（`docs/**/README.md`）は編集・再生成しない。Coordinator が統合時に整備する。
- `crates/`、`Cargo.toml`、`mise.toml`、`.github/**`、`tools/` は非変更。
