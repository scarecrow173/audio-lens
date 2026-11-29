# ruviform pin `ef848f5c` 追従検証記録（AL#127 pin 追従 slice）

- 実施日: 2026-11-29
- 対象: `eea9e2090a23e24dd5cd7a0799b25175c91cad9c` →
  `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11`（Coordinator freeze candidate。
  upstream main は docs/evidence-only descendant `697f7377…` まで進行）
- candidate tuple: ruviform `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` /
  AL pin bump commit `7ba93586d62f7e60a26659efb03bcc75dfdc4dea` /
  lockfile resolved `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11`
- 判定: **採用**（rollback 不要 — pin 一貫性 lane と canonical 回帰 lane が
  全て exit 0）
- 環境: Windows（MINGW64_NT-10.0-26300 x86_64）、rustc/cargo 1.99.1、
  Node.js v26.12.1、npm 11.20.0、mise 2026.11.2 windows-x64
- AL 基点: `origin/main` `52ffd8dd22f852b531312bc50e609e55c361db91`。
  最終確認時も同 SHA で、取り込み差分はなかった。

## target freeze の再確認

- 2026-11-29T09:56:51Z の `git ls-remote
  https://github.com/scarecrow173/ruviform.git refs/heads/main` は
  `697f7377de1abdaa9e2586134d52625aaf9b70e5`。
- 2026-11-29T10:32:35Z の最終確認も同じ `697f7377…`。
- read-only clone で実測した `ef848f5c..697f7377` は 1 commit・4 files
  （+380/−7）で、変更は `docs/designs/README.md`、rf#1009 design 2 件、
  `evidence/rf1009/output-render-underrun-investigation.md` のみ。
  `crates/`、upstream manifest、依存 edge、behavior diff はない。
- したがって Coordinator 決定どおり target freeze `ef848f5c` を継続した。
  この docs/evidence-only drift 以外の upstream drift は観測されなかった。

## pin 一貫性

| lane | 結果 |
| --- | --- |
| `node tools/update-ruviform-rev.mjs ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` | exit 0（25 package を単一 SHA に原子解決） |
| `mise run setup-ui` | exit 0（fresh worktree で ui/node_modules が欠落していたため復元） |
| `mise run sync-ui-deps` | exit 0（vendor REV = `ef848f5c…`、生成物は commit 対象外） |
| `mise exec -- cargo fetch --locked` | exit 0 |
| `mise run check-ruviform-lock` | exit 0 — `ef848f5c…`、25 packages |
| `mise run check-ruviform-rev` | exit 0 — resolved `ef848f5c…`、lockfile-primary、REV match |
| `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | exit 0 — 同上 |
| `Cargo.lock` 差分 | 25 個の ruviform source fragment のみ。`[[package]]` 追加/削除 0、無関係 version bump なし。`git diff -U0` の変更行は ruviform source fragment 以外 0 行 |
| manifest 非変更 | ルート/各 crate の `Cargo.toml` に `rev`/`branch`/`tag` を追加せず |

`gpui` 0.2.2 は現行 lock で既に `scarecrow173/gpui` tag `v0.2.2-rf2`
（peeled commit `b3144f286b942fbb5f478da73db13a826cef054a`）を使っており、
本 slice の新規 source switch ではない。

## 差分影響（`eea9e209..ef848f5c`、local clone read-only 実測）

- 全体: 9 commits・120 files（+12,361/−1,545）。`crates/` は 37 files
  （+4,258/−409）、うち production `src/` は 29 files（+3,359/−350）。
  docs 13 files、evidence 68 files、その他は `.agents` skill と upstream
  `mise.toml` の 2 files。upstream crate manifest と `Cargo.lock` に差分はない。
- rf#1015: `ruviform-io-wav` の WAV declaration decision boundary/formal
  proof 整理、`ruviform-audio-core` の `SampleFormat::ALL` additive
  inventory/private exhaustive-match probe。`ruviform-io-wav` は AL lock 外、
  `ruviform-audio-core` は AL lock 内。upstream formal proof は AL formal
  proof の代用にしない。
- rf#1070: `ruviform-plugin-core` に plugin-originated
  `HostError::PermissionDenied` を additive 追加し、wire version 9→10。
  byte-only save/restore default `Unsupported` は維持。
- rf#1071: `ruviform-audio` の offline capability preflight 抽出、
  `OfflineRenderSupport::Verified` scoped 意味論、
  `ruviform-audio-plugin-bridge` の scoped `OfflineRenderAttestation`/
  `attach_with_offline_attestation`、`AdapterCapability::offline_render`。
  upstream evidence でも real ABI positive harness 等は residual NotRun で、
  capability matrix は全 backend `offline_render=Unknown`。
- rf#1017: upstream formal verification 仕様書再構成。docs/evidence 差分で
 あり、AL production compile surface ではない。
- rf#1072: merge commit `ef848f5c`。`ruviform-plugin-core` に state capture
  scope/token/context/mode/capability/outcome/provenance/issuer、wire v11
  `BeginStateCapture`/`CaptureState` vocabulary を追加。`ruviform-plugin-host`
  command/host/composite/L1 fixture propagation、
  `ruviform-audio-plugin-bridge` capability matrix に
  `coordinated_state_capture` を追加。upstream 分類は L0 fake-plugin
  foundation Verified、L1 fixture propagation Declared、CLAP/VST3 adapter
  negotiation surface Unavailable。production runner positive pass-through と
  real ABI positive coordinated capture evidence は foundation slice の範囲外。
- production `src/` diff なし: `ruviform-audio-analysis`、
  `ruviform-audio-test`、`ruviform-dsp`、`ruviform-exec`、`ruviform-graph`、
  `ruviform-io-avi`、`ruviform-io-file`、`ruviform-io-symphonia`、
  `ruviform-math`、`ruviform-media-core`、`ruviform-media-io`、
  `ruviform-numeric`、`ruviform-observability`、`ruviform-rt`、`ruviform-ui`、
  `ruviform-ui-gpui`、`ruviform-ui-test`、`ruviform-ui-theme`、
  `ruviform-video-core`、`ruviform-viz`。
- 依存木外: `ruviform-io-wav`、`ruviform-plugin-clap`、
  `ruviform-plugin-vst3`、`ruviform-plugin-test-clap`、
  `ruviform-plugin-test-vst3`。fixture/adapter evidence として分類し、AL の
  capability 判定へ昇格しない。

### AL 利用面の確認

- `ruviform_audio_core::SampleFormat` の direct use は
  `crates/al-media/src/ruviform_backend.rs` の map 1 件。既存 map は未知
  variant を `_ => Other` へ落とす。`SampleFormat::ALL` use は 0 件。
- `ruviform_audio_test` の direct use は
  `crates/al-analysis/tests/rf628_oracle.rs` の `oracle`/`pcm` surface のみ。
- `crates/`/`ui`/`tools` で `ruviform_plugin_core`、`ruviform_plugin_host`、
  `ruviform_audio_plugin_bridge`、`AdapterCapability`、
  `OfflineRenderAttestation`、`OfflineRenderScope`、`BeginStateCapture`、
  `CaptureState`、`StateCapture`、`PermissionDenied`、`HostError` の direct
  use は 0 件。
- 補助確認（canonical lane ではない）: `cargo tree --locked -p al-analysis
  -e normal` では `ruviform-audio`/plugin chain が現れず、`-e normal,dev`
  では `ruviform-audio-test` 経由で `ruviform-audio`、
  `ruviform-audio-plugin-bridge`、`ruviform-plugin-core`、
  `ruviform-plugin-host` が現れる。したがって plugin/offline/state capture
  API は test dependency 経由の transitive compile surface である。
- したがって本 slice で AL `crates/` の API 適合変更は不要だった。

## canonical 回帰 lane（Windows local/headless、全て mise 経由）

| コマンド | exit | wall time | 結果 |
| --- | ---: | ---: | --- |
| `mise run verify-toolchain` | 0 | 7s | rustc/cargo 1.99.1、rustfmt+clippy present |
| `mise run fmt` | 0 | 4s | pass |
| `mise run check al-analysis` | 0 | 90s | pass。`ruviform-audio-test` 経由の transitive compile surface を含む |
| `mise run test al-analysis` | 0 | 204s | 151 passed / 0 failed（lib 96、avsync 7、expensive 8、golden 19、reference 12、rf628_oracle 7、ruviform_deps 2。doc-tests 0）。rf628 oracle 7 pass、長尺 non-regression を含む rf628 suite は 119.00s |
| `mise run check al-service` | 0 | 17s | pass |
| `mise run test al-service` | 0 | 19s | 11 passed / 0 failed |
| `mise run check al-cli` | 0 | 13s | pass |
| `mise run test al-cli` | 0 | 55s | 50 passed / 0 failed（al_ctl 20、cli 15、obs_noninterference 2、logging 13） |
| `mise run test al-cli --test obs_noninterference` | 0 | 21s | 2 passed / 0 failed、test binary 19.43s。candidate resolved SHA `ef848f5c…`・AL pin commit `7ba93586…` に結び付く AL consumer oracle。upstream observability 差分検証、exact consumer-verify、rf#281 Pass、Synvelis independent result ではない |
| `mise run check-cli-headless` | 0 | 9s | `no GUI framework deps in 10 headless crates` |
| `mise run test-formal` | 0 | 11s | formal_containers 7 passed + formal_wav 7 passed / 0 failed。AL 固有 property suites であり upstream rf#1015 proof の代用ではない |
| `mise run check al-gui` | 0 | 18s | pass |
| `mise run lint al-gui` | 0 | 131s | pass（`-D warnings`） |
| `mise run test al-gui` | 0 | 42s | 100 passed / 0 failed |
| `mise run check-ui` | 0 | 4s | vendor sync check + TypeScript typecheck pass |
| `mise run test-ui` | 0 | 4s | 36 suites、113 pass / 0 fail |
| `mise run check-ui-gpui` | 0 | 398s | pass |
| `mise run lint-ui-gpui` | 0 | 124s | pass（`-D warnings`） |
| `mise run test-ui-gpui` | 0 | 451s | 118 passed / 0 failed |
| `mise run build-ui-gpui` | 0 | 70s | `al-desktop` Native Build/Link pass（gpui fork `v0.2.2-rf2` 経由） |
| `mise run test-ui-gpui-real-headless` | 0 | 45s | catalog 9 件すべて `not_run` + `environment_blocked`、`environment_kind=deterministic-backend`、`real_window_session=not_started` の fail-closed blocked-probe。実 window/pixel/OS input を主張しない |
| `mise exec -- prek run --all-files` | 0 | 12s | pass。document 追加後にも再実行して pass |

`test-ui-gpui-real-headless` は tracked `evidence/al219/gui-real-headless.jsonl`
を実行時 SHA で更新したが、当該ファイルは本 slice の lease 外であるため、
blocked-probe 形状を確認した後に HEAD へ復帰し、PR 差分には含めない。

非 fatal warning として、mbx の ruviform/gpui git checkout に対する
`absolute path has no stable cache mapping`、一部 build script の non-UTF-8
stdout による cache bypass、および `proc-macro-error2 v2.0.1` の
future-incompatibility warning を観測した。いずれも lane の exit code には
影響しなかった。警告を抑制していない。

Issue 転記にあった `mise run check-ci`/`lint-ci`/`test-ci` は現行 `mise.toml`
に存在しない task 名であり、実行済みとは報告しない。本 slice は CI/workflow
を変更せず、検証計画表の lane を正本として実行した。

## upstream covering CI / consumer-verify

- target `ef848f5c` exact の upstream `ci` run:
  `gh run list --repo scarecrow173/ruviform --commit ef848f5c…` は空。
  NotRun/unknown。ancestor/scratch pin の成功を target exact Pass に昇格しない。
- ancestor `0cd61a31` exact の upstream `ci` run 46240110193:
  <https://github.com/scarecrow173/ruviform/actions/runs/46240110193>
  — workflow_dispatch、success、23/23 jobs success。target exact ではない
  参考証拠。
- target exact の consumer-verify run も未観測。最新 success 参照は
  `e3f65016` head の run 46175125070（preflight/verify-audiolens/
  verify-synvelis/summary 全 success）だが、target exact ではない。
  cross-consumer tuple の証拠にはしない。
- AL 側の統合検証は merge 後の対象 SHA に対する branch/Daily CI 証拠とし、
  本 slice の local/headless lane と混同しない。

## Requirement × Result

| 項目 | Result | 証拠/理由 |
| --- | --- | --- |
| pin bump 一連作業 | Pass | 25 package が単一 SHA、manifest 非変更、vendor REV 一致。pin lane 全 exit 0 |
| target freeze/docs-only drift 再確認 | Pass | upstream main `697f7377…`、`ef848f5c..697f7377` は 1 commit/4 files の docs/evidence-only |
| 現行差分の実測評価 | Pass | `eea9e209..ef848f5c` を read-only clone で分類。採用/見送り/NotApplicable を rev-watch 文書へ記録 |
| f64/長尺/PTS/gap/Validity oracle 非回帰 | Pass（Windows local/headless） | `test al-analysis` 151 pass。rf628 oracle 7 pass、長尺 non-regression pass |
| OBS noninterference oracle | Pass（AL consumer oracle） | `test al-cli --test obs_noninterference` 2 pass、exit 0、wall 21s/test binary 19.43s |
| CLI headless 依存境界 | Pass | `check-cli-headless` exit 0、10 headless crates に GUI framework deps なし |
| AL 固有 WAV+MP4/AVI formal property suites | Pass | `test-formal` 14 pass |
| GUI semantic/headless contract | Pass | `test al-gui` 100 pass、`test-ui` 113 pass、`test-ui-gpui` 118 pass |
| `al-desktop` Native Build/Link | Pass（Windows） | `build-ui-gpui` exit 0 |
| real-window fail-closed blocked probe | Pass | 9 件すべて not_run/environment_blocked。real window 未実測を正直に記録 |
| upstream exact target covering CI | NotRun/unknown | target exact `ci`/`consumer-verify` run 未観測。ancestor 0cd61a31 success は参考証拠 |
| consumer-verify cross-consumer tuple | NotRun/Deferred（slice 対象外） | exact target run なし。ruviform/audio-lens/synvelis tuple は後続 |
| interactive real GUI/pixel/OS input/IME | NotRun/Deferred | headless worker 環境では実 window/pixel/OS input を開かない。blocked-probe は Pass を主張しない |
| macOS/Linux OS-L1 | NotRun/Deferred（本 slice） | local lane は Windows。3OS 統合 CI 証拠は branch/Daily CI と Coordinator 統合受入 |
| 外部実機/physical device/virtual endpoint provisioning/EXT-L3 | Unsupported/Deferred | AL が提供しない機能または provisioning を持たない。本 slice の gate に繰り上げない |
| `test-formal-kani` / ruviform formal-Kani 再実行 | NotRun | manual/env-detect lane で Coordinator 未要求。upstream evidence は分類参照に留める |

## rollback 条件

ruviform 起因の Fail が後続検証で確定した場合は、

```sh
node tools/update-ruviform-rev.mjs eea9e2090a23e24dd5cd7a0799b25175c91cad9c
```

で旧 pin へ復帰する。lockfile-primary のため manifest 変更は不要。rollback
した場合は、対象 lane・失敗理由・復帰後結果を evidence に記録する。本 slice
では rollback は実行しなかった。

## 残件

- cross-consumer tuple（ruviform/audio-lens/synvelis の同 candidate 横断
  判定）、rf#281/#294 系集約、Synvelis 実 pin `511e1a79` からの収斂 —
  Coordinator/後続 slice。
- exact target candidate の consumer-verify workflow_dispatch — Coordinator
  が必要と判断した場合のみ。
- interactive Windows desktop real GUI、実 pixel Golden、実 OS input、
  IME/DPI、GUI-L2 最終受入 — 後続 slice。
- 外部 Windows runner、実機/physical device、仮想 audio/MIDI endpoint
  provisioning、driver install、EXT-L3 実機 gate — 後続/別 slice。
- macOS/Linux を含む 3OS 統合 CI 証拠の最終判定 — branch/Daily CI と
  Coordinator 統合受入。
- rf#1072 coordinated state capture、rf#1071 offline attestation、plugin
  host/device boundary、virtual endpoint provisioning 等新 API の AL 側消費 —
  利用要件ができた時点で別途評価。
- docs index（`docs/**/README.md`）更新 — 本 slice では未実施。
  Coordinator が統合時に整備する。
