# ruviform pin `36867def` 検証証拠（AL#127 pin 追従 slice）

## candidate tuple

- ruviform upstream main（開始時・最終再確認とも一致）: `36867defc8db395768ddf397bfe746466dcb8542`
- audio-lens base `origin/main`: `97c32cdbe338cf68a1d4fb22bbb6689d6351bc1b`
- lockfile resolved SHA: `36867defc8db395768ddf397bfe746466dcb8542`（25 個の ruviform package が単一 SHA）
- 旧 pin: `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11`（rf#1072 merge commit。base で採用済み）
- branch: `chore/127-ruviform-pin-36867def-new`

## 環境

- OS: Windows（MINGW64_NT-10.0-26300 x86_64）、headless worker
- rustc/cargo 1.99.1（`mise run verify-toolchain` exit 0）
- Node.js v26.12.1 / npm 11.20.0 / mise 2026.11.2

## target freeze 再確認（起稿メモとの差異の修正）

- 2026-11-30T04:01:16Z の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は `36867defc8db395768ddf397bfe746466dcb8542` を返した。最終化前の再確認でも同値で、upstream main drift はなかった。
- 起稿メモは「target は rf#1072 merge commit」「main は `697f7377` へ進行し `36867def..697f7377` が docs-only drift」としていたが、実測では逆である。`697f7377de1abdaa9e2586134d52625aaf9b70e5` は target の ancestor（`git merge-base --is-ancestor` 確認）で、rf#1072 merge commit は base pin `ef848f5c`。target `36867def` は rf#1084 系の head commit で、freeze 時点の upstream main と一致する。したがって docs-only drift 確認条項は不適用であり、ask は不要と判断した。
- base lockfile の pin は起稿前提の `eea9e209` ではなく `ef848f5c` だった（`eea9e209` は `ef848f5c` の ancestor）。指定どおり `eea9e209..36867def` 全量を再分類しつつ、新規 consumer 差分は `ef848f5c..36867def` として評価した。

## pin 更新手順（順序どおり実行）

| 手順 | コマンド | exit | 結果 |
| --- | --- | ---: | --- |
| upstream 再解決 | `git ls-remote … refs/heads/main` | 0 | `36867def…`（target freeze と一致） |
| pin bump | `node tools/update-ruviform-rev.mjs 36867defc8db395768ddf397bfe746466dcb8542` | 0 | before `ef848f5c` → after `36867def`、25 packages |
| vendor 同期 | `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform` が `36867def` で再生成（gitignore 済み生成物、commit しない） |
| UI 依存 setup | `mise run setup-ui` | 0 | fresh worktree で `ui/node_modules` が無かったため `npm ci` 実施 |
| fetch | `mise exec -- cargo fetch --locked` | 0 | locked dependency を取得 |
| lock guard | `mise run check-ruviform-lock` | 0 | 25 lockfile sources、単一 SHA |
| rev guard | `mise run check-ruviform-rev` | 0 | lockfile-primary mode、REV 一致 |
| vendor 必須照合 | `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor REV が lockfile と一致 |

## `Cargo.lock` 差分

- 25 insertions / 25 deletions。全て ruviform package の git source fragment の `ef848f5c…` → `36867def…` 置換。
- `[[package]]` の追加・削除なし、ruviform 以外の source/version/checksum/dependencies 行に差分なし。manifest（`Cargo.toml`）非変更を維持。
- upstream 側では `ruviform-plugin-test-clap`/`ruviform-plugin-test-vst3` の dev-dependency edge が増えたが、AL lock 25 package 外の fixture crate であり、AL dependency shape には影響しない。

## 差分実測（read-only clone `G:/repositry/audio-products/ruviform`）

| 範囲 | commits | files | +/- | 内訳 |
| --- | ---: | ---: | --- | --- |
| `eea9e209..36867def`（指定全量） | 25 | 275 | +120,855/−1,647 | crates 48（+11,989/−464、うち production src 32・+5,382/−386）、docs 25、evidence 196、その他 6 |
| `eea9e209..ef848f5c`（base 採用済み） | 9 | 120 | +12,361/−1,545 | rf#1015/rf#1070/rf#1071/rf#1017/rf#1072 |
| `ef848f5c..36867def`（本 slice 新規導入） | 16 | 179 | +108,666/−274 | 大半は upstream evidence。crates 21（+7,789/−113、うち production src 10・+2,057/−70）、docs 23、evidence 130、その他 5 |

- 新規導入層で AL lock 内 production `src/` diff を持つのは `ruviform-audio-plugin-bridge`（`attach.rs`/`cap.rs`/`lib.rs`）のみ。`ruviform-plugin-host` は test file のみ、他 23 package は production src 無差分。
- 全量層ではこれに加え `ruviform-audio`、`ruviform-audio-core`、`ruviform-plugin-core`、`ruviform-plugin-host` の production src diff があるが、base で採用済みの差分。

## トピック分類と採否

| トピック | 分類 | AL 影響 | 採否 |
| --- | --- | --- | --- |
| rf#1015 `SampleFormat::ALL`/io-wav formal | base 採用済み（再確認） | direct use なし。`al-media` の `SampleFormat` map は `_ => Other` arm で非破壊 | 採用（base 由来） |
| rf#1070 `HostError::PermissionDenied`/wire v10 | base 採用済み（再確認） | direct use 0 件、transitive compile のみ | 採用（base 由来） |
| rf#1071 scoped offline render attestation | base 採用済み（再確認） | direct use 0 件 | 採用（base 由来） |
| rf#1017 formal verification 仕様書再構成 | base 採用済み（再確認） | AL production compile surface 外 | NotApplicable |
| rf#1072 coordinated state capture foundation/wire v11 | base 採用済み（再確認。merge commit = `ef848f5c`） | direct use 0 件、AL は採用しない | 採用（base 由来） |
| rf#1080 production runner capture pass-through | 新規導入層。`ruviform-plugin-export` は AL lock 外 | transitive 影響なし | NotApplicable（lock 外） |
| rf#1079/#1082/#1086 capture provenance 付き offline attestation | 新規導入層。AL lock 内 `ruviform-audio-plugin-bridge` production diff | `OfflineRenderScope::capture`/`OfflineRenderEvidenceRef::capture` 追加。direct struct literal use は 0 件で compile 非退行 | 採用（transitive compile surface として。AL 側消費は見送り） |
| rf#1083 real ABI capture seam（VST3/CLAP scoped Verified） | 新規導入層。adapter/fixture は AL lock 外、bridge capability matrix は lock 内 | AL capability Pass ではない。fixture-private opt-in seam の scoped 証拠 | 採用（pin 追随。意味昇格なし） |
| rf#1081 OBS consumer oracle lane wiring | 新規導入層。upstream `consumer-verify.yml` | AL repo の CI/mise 契約は不変。本 slice の `obs_noninterference` 実走は AL consumer oracle であり upstream verify ではない | NotApplicable（upstream workflow） |
| rf#1085 exact tuple oracle evidence | 新規導入層。upstream evidence | fixed tuple は ruviform `ef848f5c` であり target exact ではない | NotApplicable（参考証拠） |
| rf#1084/rf#1009 xrun/underrun evidence・tooling | 新規導入層。docs/evidence/tool | AL production compile surface 外 | NotApplicable |

## AL direct use / transitive compile surface

- focused grep（`crates/`・`ui`・`tools`）: `ruviform_plugin_core`、`ruviform_plugin_host`、`ruviform_audio_plugin_bridge`、`AdapterCapability`、`OfflineRender`、`BeginStateCapture`、`CaptureState`、`StateCapture`、`PermissionDenied`、`attach_with_offline_attestation`、`SampleFormat::ALL` はすべて 0 件。
- direct use は `crates/al-media/src/ruviform_backend.rs` の `ruviform_audio_core::SampleFormat` map、rf628 oracle の `ruviform_audio_core::SampleRate` と `ruviform_audio_test::{oracle,pcm}` のみ（補助証拠、cargo 単独実行ではなく grep 実測）。
- 補助確認（canonical = mise ではない cargo 単独実行）: `cargo tree --locked -p al-analysis -e normal` に `ruviform-audio`/plugin bridge/core/host は出ず、`-e normal,dev` で `ruviform-audio-test` 経由に出る。plugin/offline/state capture API は test dependency 経由の transitive compile surface であり、AL capability 採用ではない。

## canonical 回帰 lane（すべて Windows x86_64 headless、canonical = mise task）

| lane | コマンド | exit | wall | 結果 |
| --- | --- | ---: | ---: | --- |
| toolchain | `mise run verify-toolchain` | 0 | — | Pass。rustc/cargo 1.99.1、rustfmt/clippy 解決 |
| fmt | `mise run fmt` | 0 | 2s | Pass |
| analysis check | `mise run check al-analysis` | 0 | 24s | Pass |
| analysis test | `mise run test al-analysis` | 0 | 142s | Pass。151 passed/0 failed（lib 96、avsync 7、expensive 8、golden 19、reference 12、rf628 oracle 7・長尺 86.52s、ruviform_deps 2）。f64/長尺/PTS/gap/Validity の standing oracle 非回帰 |
| service check | `mise run check al-service` | 0 | 30s | Pass |
| service test | `mise run test al-service` | 0 | 17s | Pass。11 passed/0 failed |
| cli check | `mise run check al-cli` | 0 | 18s | Pass |
| cli test | `mise run test al-cli` | 0 | 69s | Pass。50 passed/0 failed（al_ctl 20、cli 15、obs_noninterference 2・21.17s、observability 13） |
| OBS oracle | `mise run test al-cli --test obs_noninterference` | 0 | 35s | Pass。2 passed/0 failed、test binary 32.95s。candidate `36867def`・AL 本 branch に紐づく AL consumer oracle 証拠。upstream OBS diff 検証・exact consumer-verify・rf#281 Pass・Synvelis 結果ではない |
| headless 分離 | `mise run check-cli-headless` | 0 | 25s | Pass。10 headless crates に GUI/GPU/WebView framework crate なし |
| formal | `mise run test-formal` | 0 | 69s | Pass。formal_containers 7/7、formal_wav 7/7。AL 固有 property suite であり upstream rf#1015 proof の代用ではない |
| gui check | `mise run check al-gui` | 0 | 165s | Pass |
| gui lint | `mise run lint al-gui` | 0 | 94s | Pass（warnings denied） |
| gui test | `mise run test al-gui` | 0 | 102s | Pass。100 passed/0 failed（desktop 22、screen 12、desktop_screen 9、analysis_screen 5、scenario 5、receipt 4、lib 2 他）。実 window/pixel Pass ではない |
| ui typecheck | `mise run check-ui` | 0 | 3s | Pass。`tsc --noEmit` |
| ui test | `mise run test-ui` | 0 | 3s | Pass。113 passed/0 failed（36 suites） |
| gpui check | `mise run check-ui-gpui` | 0 | 95s | Pass（gpui-test feature 型チェック） |
| gpui lint | `mise run lint-ui-gpui` | 0 | 17s | Pass（`-D warnings`） |
| gpui test | `mise run test-ui-gpui` | 0 | 208s | Pass。118 passed/0 failed。gpui_parity 12、scenario_gpui 5 を含む Fake/GPUI semantic parity。`gpui_and_fake_run_the_same_scenarios_with_equal_evidence` 等が pass。DrawPlan/pixel/OS input Pass ではない |
| gpui native build | `mise run build-ui-gpui` | 0 | 68s | Pass。gpui fork `v0.2.2-rf2`（`b3144f28`）経由の `al-desktop` Native Build/Link、`Finished dev profile`。アプリ起動・実 GUI 受入ではない |
| real-headless probe | `mise run test-ui-gpui-real-headless` | 0 | 35s | Pass。blocked-probe が catalog 全件 `not_run`+`environment_blocked`・`environment_kind=deterministic-backend`・`real_window_session=not_started` の fail-closed 形状を維持。real-window Pass ではない。probe は `evidence/al219/gui-real-headless.jsonl` を現在 sha で再生成するが lease 外のため commit せず HEAD へ復帰した |
| hooks | `mise exec -- prek run --all-files` | 0 | 6s | Pass。全 hook pass（最終 tree で文書追加後に再実行した結果を末尾に記録） |

補助観測: `proc-macro-error2 v2.0.1` の future-incompat warning は依存側の既存警告で、本 slice の差分に起因しない。mbx cache mapping warning（git checkout 配下の絶対パス）はキャッシュ効率の警告であり、lane の成败に影響しない。

## upstream covering evidence（再クエリ実測）

- target `36867def` exact: upstream `ci` run 46342654418（workflow_dispatch、2026-11-30T02:43:39Z）completed/success、23/23 jobs success（`ci-summary` 含む）。`daily-ci` run 46342615776（schedule）も success だが job は decide 系のみ。これらは upstream covering evidence であり、AL local/headless や統合受入の代用にしない。
- target exact の upstream `consumer-verify` run は未観測で **NotRun/unknown**。直近 success run 46298936199 は head `2cd67b18`・fixed ruviform candidate `ef848f5c` の evidence であり、target exact や本 PR の cross-consumer tuple へ昇格しない。

## 採否と rollback

- 採否: **採用**。pin guard・fetch・全 canonical 回帰 lane が exit 0 で、AL 側コード適合は不要だった。
- rollback 実施: なし。
- rollback 条件: ruviform 起因の Fail が確定した場合、`node tools/update-ruviform-rev.mjs ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` を実行し、`mise run sync-ui-deps`・`check-ruviform-lock`・`check-ruviform-rev`・vendor 必須照合を再実行して直前 pin `ef848f5c` へ復帰する（lockfile-primary、manifest 変更なし）。なお `eea9e209` は本 branch の起点ではなく、rollback 先は直前 pin `ef848f5c` が正しい。

## Requirement × Result

| 受入条件（本 slice） | Result | 根拠 |
| --- | --- | --- |
| target/base 再確認と pin bump 一連作業 | Pass | 上表「pin 更新手順」全 exit 0。25 packages 単一 SHA、manifest 非変更、vendor REV 一致、無関係 diff なし |
| `eea9e209..36867def` 実測評価 | Pass | 差分実測表とトピック分類どおり。base 取り込み済み層と新規導入層を分離 |
| canonical 回帰 lane 実走 | Pass | 上表のとおり全 lane exit 0。rf628 oracle 非回帰、CLI 依存木に GUI 系なし、`al-desktop` Native Build/Link 合格、blocked-probe fail-closed 維持 |
| OBS noninterference oracle の candidate 証拠化 | Pass（partial progress） | candidate SHA・exit 0・2 passed・wall 35s/binary 32.95s を記録。cross-consumer tuple や exact consumer-verify ではない |
| rev-watch 文書と evidence 作成 | Pass | `docs/specs`・`docs/designs`・`docs/test-specs` の 3 点と本文件、`docs/evidence/ruviform-verification.md` 追記 |
| Issue/PR 記録 | Pass | Issue #127 コメントと PR 本文に記載（`Refs #127`、close keyword なし） |

## NotRun / Unsupported / Deferred

| 項目 | 状態 | 理由・後続 |
| --- | --- | --- |
| `mise run test-formal-kani` | NotRun | manual/env-detect lane。本 pin slice の必須ゲートではなく Coordinator 未要求 |
| ruviform 側 formal/Kani lane の再実行 | NotRun | upstream evidence/CI を参照・分類し、AL 側で責務を二重化しない |
| interactive `mise run test-ui-gpui-real` | NotRun | headless worker に interactive desktop なし。blocked-probe で Pass を偽装しない。real GUI-L2 は Coordinator/後続 gate |
| exact target の consumer-verify workflow_dispatch | NotRun | Coordinator が必要と判断した場合のみ。本 slice では未実行 |
| cross-consumer tuple（ruviform+AL+synvelis） | Deferred | Coordinator/後続 slice。片 Consumer Pass を両方 Pass に昇格しない |
| interactive Windows real GUI/pixel/OS input/IME | Deferred | GUI-L2 最終受入は後続 |
| 外部実機/EXT-L3、仮想 endpoint provisioning | Unsupported/NotRun | headless worker に実機・driver なし |
| macOS/Linux OS-L1・3OS 統合 CI | Deferred | Daily/branch CI と Coordinator 統合受入。本 slice は Windows local/headless lane のみ |
| rf#1071/rf#1072 系新 API の AL 側消費 | Deferred | 本 slice は pin 追従と transitive compile 非退行まで |
| docs index（`docs/**/README.md`） | NotRun（意図的） | 生成物。Coordinator が統合時に整備する |

## 最終 tree での再検証

文書追加後の最終 tree（rev-watch 3 文書・本 evidence・`docs/evidence/ruviform-verification.md` 追記を含む）に対し再実行した。

- `mise run fmt`: exit 0
- `mise exec -- prek run --all-files`: exit 0、全 hook pass（biome check --write を含む。文書の整形差分は発生しなかった）

なお lane 表中の `prek` 6s は文書作成前の中間 tree に対する実行で、最終 tree に対する証拠は本節の再実行を正本とする。最終 tree で `test-ui-gpui-real-headless` を再実行すると `evidence/al219/gui-real-headless.jsonl` が現在 sha で再生成されるが、lease 外のため commit 対象にしていない（形状は上表どおり確認済み）。
