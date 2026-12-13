# AL#127 Ruviform pin `3fcdc3ed` 検証記録

## 採否

**採用**。固定候補 `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d` について、pin guard、range 実測分類、Windows headless canonical lane、rollback 条件の記録を完了した。upstream `crates/`、upstream lock/manifest、AudioLens が vendor する 4 個の UI package に差分がなく、AudioLens 側 production code・manifest・test oracle の適合変更は不要だった。

この判定は Windows headless の変更範囲検証である。merge 後 AudioLens main SHA の統合 CI、interactive Windows GUI-L2、EXT-L3、macOS/Linux、cross-consumer tuple、exact upstream `consumer-verify` の成功を意味しない。

## candidate tuple

| 項目 | 値 |
| --- | --- |
| AudioLens base / 最終 `origin/main` | `9fcde51f98f463e61c2fc340f2ae9479aa1ce502`（最終確認でも 0 commit drift） |
| AudioLens branch | `chore/127-ruviform-pin-3fcdc3ed` |
| AudioLens pin commit | `4a0ec1778401ba02ff6f3014f56e2961e5077daa` |
| before pin | `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677` |
| target pin | `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d` |
| `Cargo.lock` resolved SHA | `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d`（25 packages、単一 SHA） |
| `ui/vendor/ruviform/REV` | `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d` |
| upstream main 開始時 | `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d` |
| upstream main 終了時 | `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d`（post-target drift なし） |
| rollback target | `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677` |

補助記録: [`3fcdc3ed-lane/candidate-tuple.txt`](3fcdc3ed-lane/candidate-tuple.txt)、[`3fcdc3ed-range/drift-final.txt`](3fcdc3ed-range/drift-final.txt)。canonical lane は pin 差分を worktree へ適用した後に開始した。lane 起動直後の `environment.txt` は pin commit 作成前の base HEAD を記録しているが、commit 作成で tracked source は変わらず、lane 実行中の検証対象 tree は pin commit と同じ `Cargo.lock` 内容である。

## 環境

Windows 11 Pro `10.0.26300.9974`、`x86_64-pc-windows-msvc`。詳細な mise/rustc/cargo/Node/npm/prek version は [`3fcdc3ed-lane/environment.txt`](3fcdc3ed-lane/environment.txt) に記録した。検証の canonical interface は mise task とし、`cargo fetch` / `cargo tree` / `git` / `node` の直接実行は補助証拠として扱う。

## upstream range 実測分類

対象 range は `8ed7cd7d..3fcdc3ed`。実測は線形 8 commits、merge commit 0、94 files、`+3978/-7992` である。正本は [`3fcdc3ed-range/range-counts.txt`](3fcdc3ed-range/range-counts.txt)、[`3fcdc3ed-range/commit-summaries.txt`](3fcdc3ed-range/commit-summaries.txt)、[`3fcdc3ed-range/selected-diffs.txt`](3fcdc3ed-range/selected-diffs.txt) である。

| commit / 領域 | 実測分類 | AudioLens consumer 影響 |
| --- | --- | --- |
| `46d2d1a6` consumer-verify Synvelis OBS oracle wiring | upstream workflow/contract test/docs/evidence | AudioLens local lane と crate は変わらない。upstream workflow 結果を AudioLens Pass へ転用しない。 |
| `4ae20a36` / `ba59dbee` rf#1171 ADR/index | upstream docs/ADR | crate source 差分なし。AL 側 oracle 消費移行は後続 slice。 |
| `16844674` legacy `ui/browser-test` / `ui/showcase` removal | upstream legacy UI removal、CI/mise/docs/evidence | AudioLens vendor 対象外。vendor 対象 4 package の diff は 0 files で、AL UI 機能退行とみなさない。 |
| `543dced7` rf#1191 device-loss eject invalidation path | driver/harness measurement surface | pinned checkout には含まれるが、AudioLens は provision しない。consumer provisioning benefit と記録しない。 |
| `6b73dd3f` rf#251 closeout | upstream closeout docs/evidence | rev-watch 追従材料。AL 検証 Pass ではない。 |
| `b4086fa1` / `3fcdc3ed` rf#1118 closeout | upstream closeout docs/evidence/index | rev-watch 追従材料。AL 検証 Pass ではない。 |

### zero-diff の実測

[`3fcdc3ed-range/zero-diff-checks.txt`](3fcdc3ed-range/zero-diff-checks.txt) の実測では、次はすべて 0 files だった。

- upstream `crates/`。
- upstream `Cargo.lock`、root `Cargo.toml`、`crates/**/Cargo.toml`。
- AudioLens vendor 対象の `ui/core`、`ui/components`、`ui/binding`、`ui/viz`。

したがって、この range には AudioLens が依存する ruviform production/test-support crate source、public API、feature、dependency、vendored TypeScript source の差分は入らない。AudioLens 側 `Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 置換だけで、`Cargo.toml`、gpui source、無関係依存 version、package 追加・削除に差分はない（[`3fcdc3ed-range/audio-lens-lock-diff.txt`](3fcdc3ed-range/audio-lens-lock-diff.txt)）。

### AudioLens dependency / direct use

[`3fcdc3ed-range/consumer-dependency-checks.txt`](3fcdc3ed-range/consumer-dependency-checks.txt) の補助証拠では、direct use は `crates/al-analysis/tests/rf628_oracle.rs` の rf628 deterministic PCM fixture/oracle に限られる。`cargo tree --locked -i ruviform-audio-test` では `al-analysis` の dev-dependency としてだけ現れる。`ruviform-io-wav` と `ruviform-audio-device` は AudioLens lock に入らない。`rf628_oracle.rs` の変更は不要だった。

## rf#1191 provisioning boundary

rf#1191 関連差分は `drivers/rvf-virtual-audio/common.cpp`、`tools/testsigned-driver/TestDevice.ps1`、`tools/virtual-audio-driver/Invoke-FaultCases.ps1`、upstream probe workflow/docs/evidence にある。driver は removable/surprise-removal OK を返し、harness は `CM_Request_Device_Eject` を評価して veto/failure 時に remove/recreate stimulus へ fallback する。

一方、AudioLens の `mise.toml`、`tools/`、`.github/` への read-only 調査では、`virtual-audio`、`testsigned`、`TestDevice`、`Invoke-FaultCases`、`Invoke-XrunCases`、device-loss harness の provision 経路は見つからなかった（`rg` exit 1 = no matches。[`3fcdc3ed-range/provisioning-and-vendor-checks.txt`](3fcdc3ed-range/provisioning-and-vendor-checks.txt)）。したがって rf#1191 は pinned checkout の内容変化として記録するが、AudioLens の consumer provisioning benefit、device-loss recovery 完了、driver install、virtual endpoint acceptance、EXT-L3 Pass とは記録しない。Synvelis/upstream provisioned runner の効果も転用しない。

## upstream covering CI

終了時点でも target exact `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d` の upstream `ci` / `daily-ci` / `consumer-verify` run は未観測だった。commit status は `pending` / 0 statuses、check-runs も 0 件である。ancestor や別 SHA の success は exact target Pass に昇格しない。記録は [`3fcdc3ed-range/upstream-status-final.txt`](3fcdc3ed-range/upstream-status-final.txt) と [`3fcdc3ed-range/upstream-ci-checks.txt`](3fcdc3ed-range/upstream-ci-checks.txt) にある。

## canonical Windows headless lane

集計は [`3fcdc3ed-lane/summary.tsv`](3fcdc3ed-lane/summary.tsv)、[`3fcdc3ed-lane/lane-summary.json`](3fcdc3ed-lane/lane-summary.json)、[`3fcdc3ed-lane/summary-run.txt`](3fcdc3ed-lane/summary-run.txt) にある。最終 prek 出力は [`3fcdc3ed-lane/final-prek.txt`](3fcdc3ed-lane/final-prek.txt) にある。raw command logs は gitignore 対象のため commit しない。

| # | command | exit | 観測結果 |
| ---: | --- | ---: | --- |
| 1 | `mise run verify-toolchain` | 0 | toolchain 確認 |
| 2 | `mise run sync-ui-deps` | 0 | vendor `REV` 同期 |
| 3 | `mise exec -- cargo fetch --locked` | 0 | 依存取得。補助証拠（canonical = mise） |
| 4 | `mise run check-ruviform-lock` | 0 | 25 packages が単一 SHA |
| 5 | `mise run check-ruviform-rev` | 0 | pin guard 通過 |
| 6 | `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | lock と vendor `REV` 一致 |
| 7 | `mise run fmt` | 0 | rustfmt 差分なし |
| 8 | `mise run check al-media` | 0 | compile check |
| 9 | `mise run test al-media` | 0 | 264 passed / 0 failed |
| 10 | `mise run check al-analysis` | 0 | compile check |
| 11 | `mise run test al-analysis` | 0 | 151 passed / 0 failed。rf628 oracle は 7 passed / 0 failed |
| 12 | `mise run check al-service` | 0 | compile check |
| 13 | `mise run test al-service` | 0 | 11 passed / 0 failed |
| 14 | `mise run check al-cli` | 0 | compile check |
| 15 | `mise run test al-cli` | 0 | 50 passed / 0 failed |
| 16 | `mise run test al-cli --test obs_noninterference` | 0 | 2 passed / 0 failed |
| 17 | `mise run check-cli-headless` | 0 | 10 headless crates の依存木に GUI/GPU/WebView framework なし |
| 18 | `mise run check al-gui` | 0 | compile check |
| 19 | `mise run lint al-gui` | 0 | clippy 通過 |
| 20 | `mise run test al-gui` | 0 | 100 passed / 0 failed |
| 21 | `mise run check-ui` | 0 | TypeScript 型検査通過 |
| 22 | `mise run test-ui` | 0 | 113 passed / 0 failed / 36 suites |
| 23 | `mise run check-ui-gpui` | 0 | GPUI compile check |
| 24 | `mise run lint-ui-gpui` | 0 | GPUI clippy 通過 |
| 25 | `mise run test-ui-gpui` | 0 | 118 passed / 0 failed |
| 26 | `mise run build-ui-gpui` | 0 | `al-desktop` Native Build/Link 通過 |
| 27 | `mise run test-ui-gpui-real-headless` | 0 | run + 9 cases。9 cases は `not_run` / `environment_blocked` / `deterministic-backend` / `real_window_session=not_started` の fail-closed blocked-probe |
| 28 | `mise run test-formal` | 0 | 22 passed / 0 failed（WAV 11、container 8、PCM NaN classification 3） |
| 29 | `mise exec -- prek run --all-files` | 0 | lane 実行時点の tracked files に対する hook 通過。docs/evidence 追加後の最終再実行も exit 0 |

### 個別確認

- rf628 oracle: f64 fidelity、長尺 scenario、gap/NaN/validity、独立 oracle との一致を含む 7 tests が非回帰。
- CLI headless: `check-cli-headless` は `no GUI framework deps in 10 headless crates` を報告。
- OBS non-interference: logging 設定差で解析値・CLI・Export 射影が変わらない 2 tests が非回帰。
- TypeScript UI: dataset waveform/spectrogram source、time mapping、feature catalog、theme parity、SyncTimeline を含む 113 tests が非回帰。
- GPUI headless: 118 tests が非回帰。
- Native Build/Link: `build-ui-gpui` で gpui fork 経由の `al-desktop` build/link が通過。
- real GUI probe: `evidence/al219/gui-real-headless.jsonl` は run + 9 cases、repo SHA `4a0ec1778401ba02ff6f3014f56e2961e5077daa`。全 case が `not_run` / `environment_blocked` / `deterministic-backend` / `real_window_session=not_started` であり、実 Window Pass を主張しない fail-closed blocked-probe 形状を維持した。

## pstack Verification 分類

| 分類 | 結果 | 記録 |
| --- | --- | --- |
| Runtime Verification | Pass（変更範囲・Windows headless） | canonical Windows headless lane 29 件をすべて実走し、すべて exit 0。merge 後統合 CI、interactive GUI-L2、EXT-L3、macOS/Linux の Pass ではない。 |
| Formal Verification | NotApplicable（証明系として）。repository formal lane は Pass | `mise run test-formal` は property suite であり、Kani/model checking 等の証明 artifact ではない。証明系はこの zero-crate-diff pin slice では実施しない。 |
| session subagent / independent review | NotRun | この Dispatch は helper worker/subagent を要求せず、worker preamble も単独作業を指示した。未実施を Pass にしない。 |

## InfrastructureFailure / mirror worktree

`os error 206` は観測しなかった。verification-only mirror worktree は使わなかった。mbx cache mapping warning は観測したが、コマンド exit code と生成物に影響する product failure ではない。

## rollback 条件と手順

rollback は未実行。rollback 条件は、pin guard/cargo fetch の失敗、scoped lock 以外の大きな依存 drift、compile/test 非回帰を lease 内で解決できない場合、range 実測が zero-crate-diff 分類と矛盾して consumer 影響を判断できない場合とする。手順は次のとおり。

```bash
node tools/update-ruviform-rev.mjs 8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

## NotRun / Deferred / NotApplicable

- interactive Windows GUI-L2、実 Window、実 pixel、実 OS 入力、IME/DPI: NotRun/Deferred。
- Windows EXT-L3、外部実機、仮想 audio/MIDI endpoint provisioning、driver install: NotRun/Deferred。AudioLens が提供しない機能は NotApplicable。
- rf#1191 provisioned rerun: AudioLens に provision 経路がないため NotApplicable/NotRun。
- macOS/Linux OS-L1: NotRun/Deferred。
- exact upstream `ci` / `daily-ci` / `consumer-verify`: 未観測のため NotRun/unknown。
- merge 後 AudioLens main 統合 CI、cross-consumer tuple、rf#1171 oracle の AL 側消費移行、Kani、性能・メモリ・長時間ベンチマーク: NotRun/Deferred。

## shared file / 生成物

- 共有ファイル `Cargo.lock` は 25 個の ruviform source fragment の SHA 置換だけ。手編集や unscoped cargo update はしていない。
- `Cargo.toml`、root/crate manifest、`mise.toml`、`.github/**`、`tools/`、`crates/` production source、`crates/al-analysis/tests/rf628_oracle.rs` は変更していない。
- `evidence/al219/gui-real-headless.jsonl` は `mise run test-ui-gpui-real-headless` の実出力で更新した。repo SHA は `4a0ec1778401ba02ff6f3014f56e2961e5077daa`、9 cases は実 Window 未開始の blocked-probe であり、GUI-L2 Pass へ昇格しない。
- docs index（`docs/**/README.md`）は Worker 契約どおり編集・再生成していない。Coordinator が統合時に整備する。

## 関連文書

- [仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/al127-ruviform-pin-3fcdc3ed.md)
- [設計](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/designs/al127-ruviform-pin-3fcdc3ed.md)
- [検証仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/al127-ruviform-pin-3fcdc3ed.md)
