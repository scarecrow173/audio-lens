# AL #127: Ruviform `cdabcbfd` の Windows headless 検証

## 対象と環境

- 2026-12-05、Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`。mise `2026.11.2`、rustc/cargo `1.99.1`、Node `26.12.1`、npm `11.20.0`、prek `0.5.7`。
- AudioLens base: `e118ee69618304f6275bd43e1906e8dfd9464692`。pin 更新 commit は `8d445f016d504a7b9c20a95d3e54c3e59c51dbfc`、branch は `chore/127-ruviform-pin-cdabcbfd`。
- Ruviform: `9b9cf71e6d848247399491ded86372d17445727c` → `cdabcbfd6316a840172f82b4421d6f1b91cea7b9`。`Cargo.lock` resolved SHA も `cdabcbfd6316a840172f82b4421d6f1b91cea7b9`。
- [設計](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/designs/ruviform-cdabcbfd-rev-watch.md)・[仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/ruviform-cdabcbfd-rev-watch.md)・[検証仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/ruviform-cdabcbfd-rev-watch.md)

## upstream drift

作業開始時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は候補 `cdabcbfd6316a840172f82b4421d6f1b91cea7b9` だった。最終確認時も同じ SHA で、drift はなかった。

## 上流差分と AudioLens の利用範囲

`9b9cf71e..cdabcbfd` は 5 commits、50 files（+10890/−251）。commit は `a7d36141`（rf251 evidence）、`f6e23580`（rf1118 removal positive path harness evidence）、`efe77dcc`（rf465 ledger）、`c808eff2`（rf#1171 float → integer PCM conversion oracle）、`cdabcbfd`（rf1118 docs index）である。

crate source diff は `crates/ruviform-audio-test/src/oracle.rs`（+266/−0）と `src/pcm.rs`（+59/−0）だけである。`tests/oracle.rs` は +466/−3 の upstream crate test で、削除は import 群の書き換えであり既存 test の削除・緩和ではない。production crate の source、manifest、workflow、upstream `ui/` TypeScript source に差分はない。`crates/` 配下で `ruviform-audio-test` 以外の差分は 0 件だった。残りは docs/evidence と ruviform 内部 tool `tools/virtual-audio-driver/` で、AudioLens はこの tool を使わない。

追加 API は `PCM_FLOAT_TO_INTEGER_POLICY`、`PcmIntegerFormat`、`pcm_assert_f32_to_integer`、`pcm_assert_f64_to_integer`、`PCM_FLOAT_TO_INT_WITNESS_F32/F64` である。固定 policy は NaN を零振幅コード、±Inf と範囲外を full scale、有限値を target scale への scaling・rounding・clip で照合する。独立参照は IEEE フィールドを整数として decode し、native conversion を参照実装に使わない。U8/S16/S24/S32、binary32/binary64、frame/channel 順序、NaN payload 非依存、subnormal、丸め、clip、mutation 検出を upstream test が固定 witness で検査する。

この差分は additive/test-only と分類する。`pcm_assert_eq`、`pcm_reference_block`、`PcmCompare`、`PcmFixture`、`PcmPattern`、`PcmScenario`、`PcmSegment` の定義と公開契約に差分はない。AudioLens の direct use は `crates/al-analysis/tests/rf628_oracle.rs` の既存 rf628 fixture/oracle に限られ、新 API の direct use は `crates/` と `ui/` で 0 件だった。`cargo tree --locked -i ruviform-audio-test` では `al-analysis` の dev-dependency としてだけ現れた。`ruviform-audio-device` は `Cargo.lock` と依存木に入らない。rf#1171 は open、rf#281 は open、rf#294 は closed。いずれも参照情報であり、この slice の Pass 条件へ引き上げない。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | 開始時・最終確認時とも候補 `cdabcbfd...`。 |
| `node tools/update-ruviform-rev.mjs cdabcbfd6316a840172f82b4421d6f1b91cea7b9` | 0 | 25 packages を候補 SHA へ更新。 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform/REV` が候補 SHA に一致。vendor は gitignore 対象。 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立。依存取得の補助証拠であり、canonical は mise task。 |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA。 |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match`。 |
| `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor が存在し、lock SHA に一致。 |

`Cargo.toml` 差分はない。PR 対象 diff の `Cargo.lock` は 25 個の ruviform source fragment の SHA 更新だけであり、package 追加・削除や無関係な version/source bump はない。gpui source に差分はない。upstream `ui/` TypeScript source に差分はなく、vendor の内容は変わらず `REV` だけが候補 SHA へ同期された。

## Windows headless の実行結果

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `mise run verify-toolchain` | 0 | rustc/cargo `1.99.1`、rustfmt/clippy を確認。 |
| `mise run sync-ui-deps` | 0 | vendor は候補 SHA と同期済み。 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立。依存取得の補助証拠。 |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA。 |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match`。 |
| `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor が存在し、lock SHA に一致。 |
| `mise run fmt` | 0 | 整形差分なし。 |
| `mise run check al-media` / `mise run test al-media` | 0 / 0 | 264 pass / 0 fail / 0 ignored。 |
| `mise run check al-analysis` / `mise run test al-analysis` | 0 / 0 | 151 pass / 0 fail / 0 ignored。rf628 oracle 7 pass を含み、f64、長尺、gap/NaN/Validity、PTS/provenance を確認。 |
| `mise run check al-service` / `mise run test al-service` | 0 / 0 | 11 pass / 0 fail / 0 ignored。Dataset query、cancel/resume、export。 |
| `mise run check al-cli` / `mise run test al-cli` | 0 / 0 | 50 pass / 0 fail / 0 ignored。CLI・制御 CLI・OBS・Export。 |
| `mise run test al-cli --test obs_noninterference` | 0 | 2 pass / 0 fail / 0 ignored。logging 状態が解析値・CLI・Export 射影へ干渉しない。 |
| `mise run check-cli-headless` | 0 | CLI 依存木に禁止 GUI/GPU/WebView framework なし（10 headless crates）。 |
| `mise run check al-gui` / `mise run lint al-gui` / `mise run test al-gui` | 0 / 0 / 0 | 100 pass / 0 fail / 0 ignored。 |
| `mise run check-ui` / `mise run test-ui` | 0 / 0 | vendor 照合・型検査、113 pass / 36 suites / fail 0。 |
| `mise run check-ui-gpui` / `mise run lint-ui-gpui` / `mise run test-ui-gpui` | 0 / 0 / 0 | 118 pass / 0 fail / 0 ignored。Fake/GPUI parity と scenario を含む。 |
| `mise run build-ui-gpui` | 0 | gpui fork 経由の `al-desktop` Native Build/Link。 |
| `mise run test-ui-gpui-real-headless` | 0 | fail-closed blocked-probe。出力は 10 lines（run + 9 cases）で、`repo.sha` は `8d445f016d504a7b9c20a95d3e54c3e59c51dbfc`。9 cases は `not_run` / `environment_blocked` / `environment_kind=deterministic-backend` / `real_window_session=not_started`。実 Window Pass は主張しない。 |
| `mise run test-formal` | 0 | 22 pass / 0 fail / 0 ignored。WAV/MP4/AVI property test。Kani 証明ではない。 |
| `mise exec -- prek run --all-files` | 0 | pin commit 時点の追跡ファイルで exit 0。docs/evidence 追加後の最終確認でも exit 0。 |

fresh worktree に `ui/node_modules` がなく、最初の `mise run check-ui` は `tsc` 不在、最初の `mise run test-ui` は `happy-dom` 不在で exit 1 だった。これは製品非回帰ではなく setup 不足なので、`mise run setup-ui`（exit 0、npm devDependencies 復元）後に同じ canonical command を再実行し、両方とも exit 0 を確認した。`setup-ui` は検証 lane ではなく環境復元として記録する。

GPUI 系の compile/build では既存の `proc-macro-error2 v2.0.1` 将来互換性警告が出た。mbx managed target では git checkout 内の絶対パスに stable cache mapping がない警告、build-script stdout の非 UTF-8 による cache bypass 警告が出た。いずれも今回追加・更新した依存や検証条件の緩和ではない。警告を抑制する変更はしていない。

必要な Windows headless lane が通過したため、この slice では `cdabcbfd` を採用する。これは最終製品受入ではない。統合 CI は merge 後の対象 AudioLens SHA で別途判定する。

## Requirement × Result

| Requirement | Result | 根拠 |
| --- | --- | --- |
| PIN | Pass | 25 packages が単一 SHA、vendor `REV` 一致、manifest 非変更、lock 差分は 25 source fragment のみ。 |
| DIFF | Pass | 5 commits / 50 files を分類。crate source は `ruviform-audio-test` の additive test-only oracle だけ。 |
| AL | Pass | media/analysis/service/cli の check/test が exit 0。rf628 oracle を含む独立 oracle が非回帰。 |
| CLI | Pass | `check-cli-headless` が 10 headless crates で禁止 GUI/GPU/WebView framework なし。 |
| UI | Pass | TypeScript/GPUI headless、`al-desktop` Native Build/Link が exit 0。setup 不足による初回失敗は復元後に同一 lane で解消。 |
| OBS | Pass | `obs_noninterference` 2 pass。 |
| FORMAL | Pass | property suite 22 pass。Kani 証明とは別。 |
| HYGIENE | Pass | toolchain/fmt/prek が exit 0。docs/evidence 追加後にも prek を再実行して exit 0。 |
| REAL | Pass（blocked-probe 形状） | 9 cases が実 Window Pass を主張せず `not_run` / `environment_blocked`。GUI-L2 Pass ではない。 |
| DRIFT | Pass | upstream main は開始時・最終確認時とも固定候補 `cdabcbfd` と一致。 |

## pstack Verification

| 分類 | 結果 | 記録 |
| --- | --- | --- |
| Runtime Verification | Pass（変更範囲・Windows headless） | 実装後の実バイナリ/実サービス経路を canonical mise lane で実行した。pin guard、media/analysis/service/CLI の check/test、CLI headless 境界、GUI/UI/GPUI headless、`al-desktop` Native Build/Link、blocked-probe、OBS noninterference、fmt/prek は上表のとおり exit 0。これはローカル変更範囲の Runtime Verification であり、merge 後統合 CI や interactive GUI-L2 の Pass ではない。 |
| Formal Verification | NotApplicable（証明系として）。repository formal lane は Pass | pstack 上の証明系 Formal Verification（Kani/model checking 等）は、この additive/test-only dependency pin slice に要求される証明 artifact がないため実施しなかった。`mise run test-formal` は実行済みで 22 pass / 0 fail だが、WAV/MP4/AVI property suite であり Kani 証明ではない。この境界を変更しない。 |
| session subagent / independent review | NotRun | この Dispatch は helper worker/subagent を要求せず、worker preamble も「unless the task asks」条件で単独作業を指示していたため、worker 側の session subagent review は実施しなかった。レビュー未実施を実施済みと見せない。Coordinator の completion gate review は worker 内レビューではなく統合側の独立確認として扱う。 |

## upstream CI / consumer-verify

target exact `cdabcbfd` では GitHub check runs が 1 件だけ観測され、`ci-issue-tracker-reconcile` の `reconcile` success（run `47423835813`、https://github.com/scarecrow173/ruviform/actions/runs/47423835813）だった。commit status は `pending` で status 0 件だった。`gh run list --repo scarecrow173/ruviform --commit cdabcbfd...` でも upstream `ci` / `daily-ci` / `consumer-verify` は観測されなかった。したがって upstream covering CI は NotRun/unknown とする。`ci-issue-tracker-reconcile` は製品検証の covering CI ではなく、ancestor や別 SHA の成功を target exact の Pass に昇格しない。

## NotRun と判定範囲

| 検証 | 要求状態と結果 | 残る作業 |
| --- | --- | --- |
| Windows GUI-L2 | slice では Deferred / NotRun。提供する GUI の最終受入では Required | 実 Window の入力、focus、描画、IME/DPI を interactive Windows で判定する。 |
| Windows EXT-L3 | Deferred / NotRun。未提供の Plugin/Device 接続は NotApplicable | 提供する接続機能を対象に OS API/実 ABI で検証する。 |
| macOS/Linux | slice では Deferred / NotRun。OS-L1 は最終受入で Required | 対象 AudioLens SHA の Native Build/Link・独立 oracle を確認する。 |
| merge 後の統合 CI | slice では Deferred / NotRun | 対象 AudioLens `main` SHA の Daily Full CI または手動 Full CI を照合する。 |
| exact upstream `ci` / `consumer-verify` | target exact では未観測、NotRun/unknown | upstream target exact の証拠を確認する。 |
| Synvelis、cross-consumer tuple | Deferred / NotRun | `ruviform SHA + audio-lens SHA + synvelis SHA` の一致 tuple を確認する。 |
| rf1171 oracle の AL 側消費 | NotRun | `pcm_assert_f32_to_integer` / `pcm_assert_f64_to_integer` を製品検証へ接続する場合は `audio-lens#274` 側で別途判定する。 |
| Kani、性能・メモリ、長時間ベンチマーク | Deferred / NotRun | property suite を Kani 証明とみなさず、性能非回帰を別途検証する。 |

## 復帰手順

```bash
node tools/update-ruviform-rev.mjs 9b9cf71e6d848247399491ded86372d17445727c
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

25 sources と vendor `REV` が旧 SHA に戻ったこと、lock に無関係な差分がないことを確認する。Required lane の失敗または未実行が残る場合は候補を採用しない。
