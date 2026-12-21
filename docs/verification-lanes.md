# 検証 lane の接続と手動入口

この文書は、CI 調査で列挙された検証 lane と `#[ignore]` 試験を現行の `mise.toml`、`.github/workflows/`、`.github/actions/packed-verify/action.yml`、`.pre-commit-config.yaml` と照合した結果です。照合基準は 2026-12-22 の `main` commit `bd14e868` です。workflow YAML のタスク名検索だけでなく、mise の依存、通常の `cargo test --workspace` に含まれる test target、prek hook、Daily CI の Node self-test も接続経路として扱います。

## 区分

- **CI接続済み**: LinuxまたはWindowsのRequired Full CI、PR Fast Check、Daily CI self-test、Linux hygiene のいずれかが現行で実行する。
- **CI接続を提案**: OS-L1で決定的に実行できるが現行接続がない。workflow の変更は別PRに分ける。
- **手動明記**: 実 window、対話承認、外部 solver、大規模計測、package 指定の Stage0 入口なので通常 CI で一括実行しない。
- **退役候補**: 今回の候補にはない。

macOS lane は観測 laneです。LinuxとWindowsの lane だけを Required 証明として扱います。表の「現行接続」は接続の有無だけを示します。未実行の lane を Pass と読み替えません。

Wave2 候補は 26 lane で、内訳は CI接続済み 16、CI接続を提案 2、手動明記 8 です。`#[ignore]` 試験は 4 件で、すべて手動明記です。

## 自動接続の入口

- `ci.yml` は UbuntuとWindowsで `.github/actions/packed-verify` を実行し、macOSでは同じ action を観測 lane で実行する。
- `packed-verify` は `verify-toolchain`、`check-ruviform-rev`、`check-ruviform-lock`、`test-full`、`check-cli-headless`、`test-ui-gpui`、`build-ui-gpui` を各OSで実行する。Linuxでは `fmt`、`lint-full`、`lint-ui-gpui`、非Linuxでは `check-full`、`build-full`、`check-ui-gpui` を実行する。PR 580 以降、Linuxでは `lint-ui-gpui` が `check-ui-gpui` の型検査を兼ねる。
- Linux hygiene の `prek run --all-files` は `check-agent-assets` の本体、`check-ci-workflow`、`check-ci-tracker-workflows` を実行する。
- `daily-ci.yml` の Node self-test は `check-ci-workflow` と `check-ci-tracker-workflows` が検査する workflow 契約を再度実行する。
- `pr-fast-check.yml` は `verify-pr-fast` を実行する。ローカルの事前確認には `mise run preflight` を使う。

## Wave2 候補の対応表

| lane | 現行接続 | 対応 | 根拠と手動入口 |
| --- | --- | --- | --- |
| `check` | なし | 手動明記 | package 指定の Stage0 入口。`mise run check <package>`。package 単位の短い確認は local、workspace/3OS は Full CI という検証階層の境界。 |
| `lint` | なし | 手動明記 | package 指定の Stage0 入口。`mise run lint <package>`。自動判定は PR Fast Check と Linux `lint-full` が担う。 |
| `test` | なし | 手動明記 | package 指定の Stage0 入口。`mise run test <package>`。自動判定は PR Fast Check と `test-full` が担う。 |
| `check-agent-assets` | あり | CI接続済み | prek が index 検査本体を実行する。task 全体の境界 test も含めてローカルで確認するときは `mise run check-agent-assets`。 |
| `check-ci-tracker-workflows` | あり | CI接続済み | prek と Daily CI self-test が実行する。ローカル再現は `mise run check-ci-tracker-workflows`。 |
| `check-ci-workflow` | あり | CI接続済み | prek と Daily CI self-test が実行する。ローカル再現は `mise run check-ci-workflow`。 |
| `check-cli-headless` | あり | CI接続済み | `packed-verify` が各OSで実行する。ローカル再現は `mise run check-cli-headless`。 |
| `check-formal-registry` | なし | CI接続を提案 | solver を使わない registry と証跡の整合検査で OS-L1 に置ける。PR 582 で現行 `crates/al-media/src/wav.rs` に対応する WAV mutation/native evidence が追加され、照合基準では `mise run check-formal-registry` が Pass する。以前の接続前提だった stale evidence は解消している。手動入口は `mise run check-formal-registry`。 |
| `check-full` | あり | CI接続済み | 非Linuxの `packed-verify` が実行する。Linuxでは `lint-full` が同じ workspace target を型検査する。ローカル再現は `mise run check-full`。 |
| `check-ruviform-lock` | あり | CI接続済み | `packed-verify` が各OSで実行する。ローカル再現は `mise run check-ruviform-lock`。 |
| `check-ruviform-rev` | あり | CI接続済み | `packed-verify` が各OSで実行する。ローカル再現は `mise run check-ruviform-rev`。 |
| `check-test-tmp` | あり | CI接続済み | `test-full` の `depends` で実行される。単独再現は `mise run check-test-tmp`。 |
| `check-ui-gpui` | あり | CI接続済み | 非Linuxの `packed-verify` が実行する。Linuxでは PR 580 以降実行せず、`lint-ui-gpui` が同じ feature とすべての target の型検査を兼ねる。ローカル再現は `mise run check-ui-gpui`。 |
| `lint-full` | あり | CI接続済み | Linuxの `packed-verify` が実行する。ローカル再現は `mise run lint-full`。 |
| `lint-ui-gpui` | あり | CI接続済み | Linuxの `packed-verify` が実行する。ローカル再現は `mise run lint-ui-gpui`。 |
| `test-formal` | あり | CI接続済み | 対象 test target は通常の `cargo test --workspace` に含まれ、`test-full` が実行する。絞った再実行は `mise run test-formal`。 |
| `test-formal-kani` | なし | 手動明記 | Windows native で `cargo kani` が動かず、WSL2またはLinux/macOSと solver provision を必要とする。全件 lane は247件を逐次実行し legacy timeout を含む。手動入口は後述。Daily CI 集約は design contract だが、現行の証明コストと provision を解決する別PRが必要。 |
| `test-full` | あり | CI接続済み | `packed-verify` が各OSで実行する。ローカル再現は `mise run test-full`。 |
| `test-ui-gpui` | あり | CI接続済み | `packed-verify` が各OSで実行する。headless parity lane であり、実 window の成功とは別に扱う。 |
| `test-ui-gpui-real` | なし | 手動明記 | interactive Windows desktop で実 window を開く GUI-L2 lane。`mise run test-ui-gpui-real`。headless環境の `NotRun` を Pass と読み替えない。 |
| `test-ui-gpui-real-headless` | なし | CI接続を提案 | window を開かない deterministic blocked-probe、bin 契約 test、theme-source compile contract を実行する。OS-L1で自動化できる。現行の手動入口は `mise run test-ui-gpui-real-headless`。 |
| `test-ui-gpui-theme-source` | なし | 手動明記 | interactive Windows desktop で client 領域を golden 比較する。`mise run test-ui-gpui-theme-source <mode>`。mode は `light` または `dark`。 |
| `test-ui-gpui-theme-source-approval` | なし | 手動明記 | 人が確認した staged candidate を baseline へ昇格する。CIで自動承認しない。入口は後述。 |
| `verify-full` | なし | 手動明記 | `check-agent-assets`、`fmt`、`check-full`、`lint-full`、`test-full` を束ねるローカル入口。CIは構成要素を個別に実行するため、同じ task を重複接続しない。 |
| `verify-pr-fast` | あり | CI接続済み | `pr-fast-check.yml` が `AL_VERIFY_SCOPE` を設定して実行する。ローカルの通常入口は `mise run preflight`。 |
| `verify-toolchain` | あり | CI接続済み | `packed-verify` が各OSで実行する。ローカル再現は `mise run verify-toolchain`。 |

## `#[ignore]` 試験の対応表

| 試験 | 対応 | 根拠と手動入口 |
| --- | --- | --- |
| `theme_source_real_comparison` | 手動明記 | interactive Windows desktop だけが対象。`mise run test-ui-gpui-theme-source light` と `mise run test-ui-gpui-theme-source dark` を別々に実行する。 |
| `theme_source_real_approval` | 手動明記 | baseline 昇格は監査対象の人的判断。`AL_THEME_SOURCE_APPROVE=1` と `AL_THEME_SOURCE_APPROVED_BY=<id>` を明示して `mise run test-ui-gpui-theme-source-approval <mode>` を実行する。mode は `light` または `dark`。 |
| `pcm_view_measure_three_paths_large_fixture` | 手動明記 | 368MB fixture で allocation、wall time、RSS を測る証拠収集。36MB版は通常 test として CIに含まれる。入口は後述。 |
| `bench_prepare_many_parallel_vs_sequential` | 手動明記 | `prepare_many` の並列化だけを逐次実装と比較する release 計測。frozen benchmark は pipeline 全体の gate であり、この helper の分離計測を代替しない。入口は後述。 |

## 実 window lane の実行条件

`test-ui-gpui-real` は interactive Windows desktop で実行します。出力は `evidence/al219/gui-real-scenario.jsonl` です。window session を開始できない環境では catalog が `NotRun` と `observed.environment_blocked` を記録します。その記録は環境が遮断された事実であって、実 window の Pass ではありません。

`test-ui-gpui-real-headless` は逆に window を開かないことを検査します。catalog 全件が決定的に `NotRun` と `observed.environment_blocked` を返すこと、bin の外部契約、theme-source test target の `gpui-real` compile を検査します。この lane を CIへ接続しても、実 window lane の代替にはなりません。

theme-source の比較 lane は mode ごとに実行します。

```bash
mise run test-ui-gpui-theme-source light
mise run test-ui-gpui-theme-source dark
```

baseline がないときは candidate が `evidence/al464/theme-source/candidates/<mode>/` に staging されます。画像、背景、波形、gap、数値ラベル、cursor を人が確認してから approval lane を実行します。approval は clean worktree、現在の checkout SHA に一致する candidate、空でない operator identity を要求します。

```bash
AL_THEME_SOURCE_APPROVE=1 \
AL_THEME_SOURCE_APPROVED_BY=<operator-id> \
mise run test-ui-gpui-theme-source-approval light
```

`dark` も同じ手順で実行します。`AL_THEME_SOURCE_APPROVAL_NOTE` に確認メモを入れられます。approval lane は tracked baseline を書き換えるため、CIで実行しません。

## formal verification lane の実行条件

`mise run test-formal` は native の property suiteです。通常の workspace test に含まれるため、変更した package の確認後に絞って再実行するときだけ直接使います。

`mise run check-formal-registry` は Kaniを実行せず、coverage matrix、runner registry、pinned evidence の整合を検査します。fail は証跡または実装の drift を示すので、古い Pass を再利用せず原因を解消します。

Kani lane は selector を指定して実行します。

```bash
AL_KANI_HARNESS_GROUP=assurance-pack mise run test-formal-kani
```

個別 group には `wav-riff` や `mp4-pcm-decode` などを指定できます。複数 harness の直接指定には `AL_KANI_HARNESSES=<harness1,harness2>` を使います。group と直接指定は同時に設定しません。未指定の全件実行は247件を逐次実行する運用確認で、assurance pack の Pass と同じ意味ではありません。

Windowsでは WSL2 内に `cargo kani` を provision します。sampled division proof は Bitwuzla 0.9.1 も必要です。環境がないときは JSON verdict が `not_run` または `unsupported` でも exit 0 になるため、終了コードだけでなく verdict を確認します。

```bash
wsl -d Ubuntu -- bash -lc 'cargo install --locked kani-verifier && cargo kani setup'
```

`mise run measure-formal-cost-smoke` は assurance pack の選択単位だけを検査し、Kaniを実行しません。`mise run measure-formal-cost` は controlled cost measurement の長時間手動 lane で、`target/formal-cost/` に記録します。現行の記録では assurance pack 106件の wall time は約52分です。

## 大規模計測の手動入口

368MBの PCM view fixture は release build で実行します。fixture と report は `target/pcm-view-evidence/` に残ります。

```bash
mise exec -- cargo test --release --locked -p al-locate \
  pcm_view_measure_three_paths_large_fixture -- --ignored --nocapture
```

`prepare_many` の分離計測も release build で実行します。出力する speedup は観測値であり、性能 acceptance gate ではありません。pipeline 全体の gate には `mise run bench-frozen` を使います。

```bash
mise exec -- cargo test --release --locked -p al-locate \
  bench_prepare_many_parallel_vs_sequential -- --ignored --nocapture
```

## 別PRへ分ける CI 接続案

1. `test-ui-gpui-real-headless` を `packed-verify` の `test-ui-gpui` の後に追加する。UbuntuとWindowsで Required にし、macOSでは既存どおり観測 lane の結果として扱う。同時に `tools/check-ci-workflow.mjs` の `packed-verify` 構造契約へコマンドを追加し、削除や順序変更を fail-closed で検出する。`.pre-commit-config.yaml` の `check-ci-workflow` hook が退役済みの `actions/(verify|gpui-verify)` ではなく `actions/packed-verify/action.yml` を監視するように直す。
2. `check-formal-registry` を Linuxの `packed-verify` に追加する。PR 582 で WAV selective closure の mutation/native evidence は現行 `crates/al-media/src/wav.rs` に対応済みで、照合基準ではこの task が Pass する。接続時は `tools/check-ci-workflow.mjs` の構造契約も更新する。Kani不要で platform independent なため、Linux 1回でよい。
3. Kani assurance pack の Daily CI 集約は別設計とする。現行測定の約52分は `verify` job の25分上限を超え、KaniとBitwuzlaの provision も必要である。専用の scheduledまたはmanual lane で `AL_KANI_HARNESS_GROUP=assurance-pack mise run test-formal-kani` を実行し、verdictとraw log を artifact にし、Daily evaluator が結果を読む形を検討する。現行の `verify` jobへ直接追加しない。

## 退役判定

退役候補はありません。2件の実 window 試験と2件の `al-locate` 計測は、それぞれ GUI-L2、大規模証拠収集、helper 分離計測という現役の用途を持ちます。`test-ui-gpui-real-headless` と `check-formal-registry` は不要なのではなく、CI 接続が不足しています。
