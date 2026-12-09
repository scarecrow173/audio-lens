# Issue #189 post-merge gate 検証記録

## 判定

**Pass（Issue #189 の残り AC4-7）。** 旧 WebView の AudioLens 側物理撤去はすでに main へ反映済みで、現行 tree に撤去対象の bin/feature/asset/CI lane は残っていない。3OS OS-L1、Windows GUI-L2、macOS/Linux L1、cross-consumer の OS-L1/headless 非回帰を対象 SHA で確認した。

この判定は AudioLens 側の legacy WebView 撤去に対するものである。Ruviform 共通 crate 自体の削除、AudioLens が提供しない Audio/MIDI/Plugin の EXT-L3、macOS/Linux GUI-L2、Analysis tab 内の個別操作、Cancel 操作、component 別 pixel 照合はこの Issue の Pass として記録しない。

## 対象 tuple・環境

| 項目 | 値 |
| --- | --- |
| AudioLens repo SHA | `0dd5d1b4b8e480d790c099fbb7c3345c8ee93d8d` |
| branch | `scarecrow173/al189-webview-removal` |
| Ruviform resolved SHA | `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d` |
| local OS | Windows `10.0.26300.10248`, x86_64, interactive desktop session |
| local toolchain | rustc 1.99.1, mise 2026.11.2 |
| consumer-verify run | https://github.com/scarecrow173/ruviform/actions/runs/48305070228 |
| Full CI run | https://github.com/scarecrow173/audio-lens/actions/runs/48008201842 |

## 受入条件ごとの判定

| AC | 判定 | 根拠 |
| --- | --- | --- |
| AC4: 3OS CI Native/Headless/必要 Feature/GUI Fake/CLI + Ruviform #465/#294 consumer 非回帰 | **Pass** | Full CI run 48008201842 が `0dd5d1b4` で success。consumer-verify run 48305070228 が exact tuple で success。詳細は下記。 |
| AC5: Windows 利用機能 L2/L3 | **Pass（GUI-L2）/ NotApplicable（EXT-L3）** | interactive Windows session の `test-ui-gpui-real` で現行 9 case catalog 全件 `pass`、`environment_kind=real-window`。f64/長尺/gap/NaN は Windows CI の rf628 oracle 7 tests pass。Audio/MIDI/Plugin を製品機能として提供しないため EXT-L3 は NotApplicable。 |
| AC6: macOS/Linux L1 | **Pass** | Full CI の macOS/Ubuntu verify・gpui-verify・ui-verify が success。macOS/Linux GUI-L2/EXT-L3 は Deferred のまま。 |
| AC7: 判定記録 | **Pass** | 本ファイル、`removal-audit.txt`、`ci-48008201842.md`、consumer evidence JSON、`evidence/al219/`、更新済み feature matrix/inventory に記録。 |

## AC1-3 の再確認（物理撤去）

物理撤去は PR #270（merge commit `342aea7008e377d7dfa51d27eea689d6e1f6c251`）で完了済み。PR #271/#272 は AC2 feature matrix を追加した。今回の tree 監査は `removal-audit.txt` に記録し、次を確認した。

- `crates/al-gui/src/bin/al-gui.rs`: 不在。
- `crates/al-gui/src/assets.rs` と `crates/al-gui/assets/`: 不在。
- `.github/actions/webview-verify`: 不在。
- `Cargo.lock` に `ruviform-ui-webview`・`wry`・`tao`・`webkit2gtk`・`webview2-com` の exact package entry なし。
- `mise.toml` / `.github` に active な `check-ui-webview` / `lint-ui-webview` / `test-ui-webview` / `webview-verify` lane なし。
- 残る `webview` 文字列は、履歴文書、再導入 guard（`tools/check-headless-deps.mjs`）、driver-neutral/headless 境界を説明するコメント、または維持対象の `ui/` TS integration layer の記述である。active な legacy 実行経路ではない。
- `tao-core-video-sys` は gpui の optional `screen-capture` 依存 `zed-scap` に連なる名前であり、撤去した tao/wry WebView host stack ではない。現行 feature set の inverse dependency probe でも active dependency としては表示されない。

## AC4 — 3OS OS-L1 / consumer 非回帰

### 3OS Full CI

Run 48008201842 は head SHA `0dd5d1b4b8e480d790c099fbb7c3345c8ee93d8d` で `success`。要約は `ci-48008201842.md` に記録した。

- `verify` が Ubuntu/Windows/macOS で success。`test-full` 内の `rf628_oracle.rs` 7 tests は 3OSで `ok`。
- Windows/macOSでは `build-full` による workspace Native Build/Link success。Ubuntuでも `al-cli --profile ci` build と `gpui-verify` の `al-desktop` build が success。
- `check-cli-headless` は 3OSで `no GUI framework deps in 10 headless crates`。
- `gpui-verify` は Ubuntu/Windows/macOSで `check-ui-gpui`・`test-ui-gpui`・`build-ui-gpui` success、Ubuntuでは `lint-ui-gpui` も success。
- `ui-verify` は Ubuntu/Windows/macOSで success。
- `gui-real` job は headless CI の `not_run` placeholder であり、GUI-L2 Pass としては使っていない。

### consumer-verify exact tuple

Run 48305070228 は success。artifact の raw JSON を次へ保存した。

- `consumer-evidence-audiolens-48305070228.json`
  - tuple: Ruviform `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d` + AudioLens `0dd5d1b4b8e480d790c099fbb7c3345c8ee93d8d`
  - status: `pass`
  - lane 集計: 18 pass / 1 skipped / 1 not_run / 2 unsupported / fail 0
  - pass に含まれるもの: manifest pin、cargo fetch、lock check、`check-full`、al-cli smoke build、`check-cli-headless`、`test-full`、rf628 oracle、OBS oracle、UI vendor/check/test、GUI boundary/semantic。
- `consumer-evidence-synvelis-48305070228.json`
  - tuple: Ruviform `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d` + Synvelis `64116fc51fb1c9dd386b20c26db961ab2792b5ab`
  - status: `pass`
  - lane 集計: 20 pass / 1 skipped / 1 not_run / 3 unsupported / fail 0

`not_run` / `unsupported` 行は Consumer 側 fixture 未実装、ubuntu headless で capability を持たない実 window、macOS 実測、Synvelis plugin dock の固定行であり、pass に転用していない。本 AC で必要な OS-L1/headless/cross-consumer non-regression lane は fail 0である。

補足: 先に dispatch した run 48303472501 は、Synvelis に現在 main `fca1d60c2793c99255b8db7966029e840461d8e8` を指定した tuple 選定誤りで、`synvelis-check-full` が Ruviform `3fcdc3ed` より後の scheduling API を期待して fail した。これは candidate より新しい API を要求する consumer ref を古い candidate へ pin した downgrade 診断であり、Issue #189 の non-regression 証拠としては採用しない。正規の判定には、両 consumer の resolved SHA を固定した run 48305070228 を使う。

Ruviform #465 は 2026-12-09 時点で open だが、製品側撤去が upstream crate 撤去に先行する決定済みであり、Ruviform 共通 crate の物理削除は本 Issue の対象外。Ruviform #294 は closed。両 consumer の上記 tuple で非回帰を確認した。

## AC5 — Windows GUI-L2 / f64 独立 oracle

実 window 証拠は `evidence/al219/gui-real-scenario.jsonl`。run header の repo SHA は `0dd5d1b4b8e480d790c099fbb7c3345c8ee93d8d`、全 9 caseが `pass`、全 caseの `environment_kind` は `real-window`。実行 lane は `mise run test-ui-gpui-real`、exit 0。pointer は win32-SendInput、capture は win32-printwindow backend、1280x800 / scale 1.0。headless 側の fail-closed 形状も `evidence/al219/gui-real-headless.jsonl` で 9 case全件 `not_run` + `environment_blocked` + `deterministic-backend` を確認した。

Pass した 9 case:

- `al.desktop.jobs/job-select-resume`
- `al.source.seek/seek-commit`
- `al.dataset.workspace/workspace-tabs`
- `al.real-os.input/os-input-preflight`
- `al.real-os.pointer/seek-pointer-click`
- `al.real-os.keyboard/seek-key-end`
- `al.real-os.visual/capture-frame-desktop`
- `al.real-os.visual/capture-frame-source`
- `al.real-os.window/close-veto-approve`

`workspace-tabs` は Dataset workspace の Source/Spectrogram/Analysis tab 選択、mounted 観測、Analysis typed cell の AL 独立 oracle を合取する。`job-select-resume` は job 選択から Run tab、Resume receipt までの intent 列を検証する。visual 2 caseは実 window frame readback の非空 pixel を検証する。これらを組み合わせて、Windows GUI-L2 の入力 → Receipt → Dataset/Viz を Pass と判定した。

f64/NaN/gap/長尺は GUI lane の成功に混ぜず、#127 所有の独立 oracle で判定する。Windows CI job 147279642202 で `rf628_oracle.rs` 7 tests pass、exact consumer-verify でも `audiolens-rf628-oracle` pass。CLI/headless 非回帰は Windows/macOS/Linux CI と local `check-cli-headless` で確認した。

残る NotRun（Pass としないが、この撤去受入の必須 chain ではない）:

- `al.job.run` の新規 run 起動 UI: 未接続（既知の非スコープ）。
- Cancel 操作と `Cancelled` 終端 receipt。
- Analysis tab 内の個別操作。
- Dataset/Analysis の component 別 pixel 照合。

AudioLensは Audio/MIDI/Plugin の本番 OS API・実 ABI を製品機能として提供しないため、EXT-L3 は NotApplicable。物理機材・市販 Plugin は要求しない。

## AC6 — macOS/Linux L1

macOS/Ubuntuの Required は L1のみ。Full CI run 48008201842 で次を確認した。

- macOS: `verify` success（`build-full`、`test-full`、rf628 oracle 7 tests、al-cli build、`check-cli-headless`）、`gpui-verify` success、`ui-verify` success。
- Ubuntu: `verify` success（`test-full`、rf628 oracle 7 tests、al-cli build、`check-cli-headless`）、`gpui-verify` success（`al-desktop` build/link を含む）、`ui-verify` success。
- macOS/Linux GUI-L2/EXT-L3 は Deferredであり、今回実行していない。NotRunをPassにしない。

## local canonical verification

実行ログは gitignore のため commit しない。抽出表は `local-verification-summary.tsv`、action ledger は `actions.jsonl` にある。初回の `check-ui` / `test-ui` は fresh worktreeで vendored UI が未生成だったため失敗し、`sync-ui-deps` + `setup-ui` 後に再実行して両方 exit 0となった。最終結果:

| command | exit | observed |
| --- | ---: | --- |
| `mise run fmt` | 0 | pass |
| `mise run check al-gui` | 0 | pass |
| `mise run lint al-gui` | 0 | pass |
| `mise run test al-gui` | 0 | 100 passed / 0 failed |
| `mise run check-cli-headless` | 0 | no GUI framework deps in 10 headless crates |
| `mise run check-ui-gpui` | 0 | pass |
| `mise run lint-ui-gpui` | 0 | pass |
| `mise run test-ui-gpui` | 0 | 118 passed / 0 failed |
| `mise run build-ui-gpui` | 0 | pass |
| `mise run check-ui` | 0 | pass（vendor sync/setup 後の再実行） |
| `mise run test-ui` | 0 | 113 passed / 0 failed |
| `mise run test-ui-gpui-real-headless` | 0 | blocked-probe 9 case fail-closed |
| `mise run check-ci-workflow` | 0 | pass |
| `mise run check-ruviform-lock` | 0 | 25 packages single SHA |
| `mise run check-ruviform-rev` | 0 | pass |
| `mise run test-ui-gpui-real` | 0 | real-window 9 case pass（raw JSONLは `evidence/al219/`） |

## Rollback / 未撤去例外条件

今回新たに削除した製品コードはない。物理撤去済みであることを壊す回帰（legacy package entry、bin、asset、CI lane の再導入）が現れた場合は、`check-cli-headless` の guardと `removal-audit.txt` の分類を基準に revert ではなく再導入箇所を特定して除去する。Ruviform 本体や共有 `rvf.ipc.v1` schema、#106 の独立 Viz は rollback/撤去対象にしない。
