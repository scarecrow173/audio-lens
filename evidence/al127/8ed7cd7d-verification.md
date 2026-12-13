# AL #127: Ruviform `8ed7cd7d` の Windows headless 検証

## 対象と環境

- 2026-12-05、Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`。mise `2026.11.2`、rustc/cargo `1.99.1`、Node `26.12.1`、npm `11.20.0`、prek `0.5.7`。
- AudioLens base: `c72f9e22517b6a03750a6ddb35826451c781a0f4`。pin 更新 commit は `28f54bacff34df9bd99c399cedd7d9f367354e9f`、branch は `chore/127-ruviform-pin-8ed7cd7d`。
- Ruviform: `cdabcbfd6316a840172f82b4421d6f1b91cea7b9` → `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677`。`Cargo.lock` resolved SHA も `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677`。
- [設計](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/designs/ruviform-8ed7cd7d-rev-watch.md)・[仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/ruviform-8ed7cd7d-rev-watch.md)・[検証仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/ruviform-8ed7cd7d-rev-watch.md)

## upstream drift

作業開始時と lane 完了直後の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は候補 `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677` だった。PR 作成後の最終確認では upstream main が `46d2d1a646c73548bc8d131032f49d00cabd91b7` へ進んだ。`8ed7cd7d..46d2d1a6` は 1 commit / 6 files で、`.github/workflows/consumer-verify.yml`、`ci/consumer-verify` contract test、rf281 docs/test-spec/evidence の consumer-verify wiring 差分である。これは検証済み target に含まれない post-target drift なので、target は `8ed7cd7d` に固定し、未検証の drift を採用候補へ昇格しない。AudioLens upstream main は最終確認時に base `c72f9e22517b6a03750a6ddb35826451c781a0f4` と一致した。

## 上流差分と AudioLens の利用範囲

`cdabcbfd..8ed7cd7d` は実測で 3 commits、14 files（+2283/−45）である。事前分類の 15 files と 1 file 差があるため、dispatch 時点の `git diff` 実測を正本とする。commit は `37db419213ef09027e7cde442eb89c11fdc9be37`（rf#1186 positive xrun injection の正式 Unsupported 分類）、`eaf11aabbf8f756d8fe8fa827f5a6589bdd795db`（no-position input provenance の upstream test）、`8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677`（rf#1171 独立 PCM oracle の io-wav round-trip 接続）である。

production crate の source、production dependency を変える manifest、workflow、upstream `ui/` TypeScript source に差分はない。crate 配下で source diff を持つのは `crates/ruviform-audio-test/src/oracle.rs`（+48/−0）だけである。追加 API は `pcm_describe_f32_bits` と `pcm_describe_f64_bits` で、binary32/binary64 の exponent/fraction フィールドを整数として zero/subnormal/normal/infinity/sNaN/qNaN へ分類する。浮動小数点演算を witness 分類へ使わない。`tests/oracle.rs` 側の変更は test-local helper から公開 helper への置き換えであり、test の削除や判定緩和ではない。

`crates/ruviform-io-wav/Cargo.toml` は `ruviform-audio-test` を dev-dependency として追加する。production dependency graph と downstream feature resolution へ伝播しない。`tests/roundtrip.rs` は WAV chunk 構造、transparent transfer、endian repacking、f32→f64 widening、f64→f32 narrowing、float→integer oracle、quiet bit/sign/payload/channel/frame 順序 mutation の拒否を固定する。`ruviform-io-wav` は AudioLens lock と依存木に入らない。`cargo tree --locked -i ruviform-io-wav` は package 不在で失敗し、このことを確認した。

no-position input provenance test は `capture=None` と `frame_position=None` が置換・合成されずに伝播することを upstream test で固定する。rf#1186 positive xrun injection の Unsupported 分類は `tools/virtual-audio-driver/Invoke-XrunCases.ps1` と evidence に限定される。AudioLens はこの tool chain を依存にも検証にも使わない。

この差分は additive/test-only と分類する。`pcm_assert_eq`、`pcm_reference_block`、`PcmCompare`、`PcmFixture`、`PcmPattern`、`PcmScenario`、`PcmSegment` の定義と公開契約に差分はない。AudioLens の direct use は `crates/al-analysis/tests/rf628_oracle.rs` の既存 rf628 fixture/oracle に限られ、`pcm_describe_f32_bits` と `pcm_describe_f64_bits` の direct use は `crates/` と `ui/` で 0 件だった。`cargo tree --locked -i ruviform-audio-test` では `al-analysis` の dev-dependency としてだけ現れた。rf#1171 は open、rf#1186 は closed、rf#281 は open、rf#294 は closed。いずれも参照情報であり、この slice の Pass 条件へ引き上げない。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | 開始時・lane 完了時は候補 `8ed7cd7d...`。PR 作成後の最終確認では `46d2d1a6...` へ drift。 |
| `node tools/update-ruviform-rev.mjs 8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677` | 0 | 25 packages を候補 SHA へ更新。 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform/REV` が候補 SHA に一致。vendor は gitignore 対象。 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立。依存取得の補助証拠であり、canonical は mise task。 |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA。 |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match`。 |
| `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor が存在し、lock SHA に一致。 |

`Cargo.toml` 差分はない。pin commit の `Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新だけであり、package 追加・削除や無関係な version/source bump はない。gpui source に差分はない。upstream `ui/` TypeScript source に差分はなく、vendor の内容は変わらず `REV` だけが候補 SHA へ同期された。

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
| `mise run build-ui-gpui` | 0 | gpui fork 経由の `al-desktop` Native Build/Link。dev profile build が 1m39s で完了。 |
| `mise run test-ui-gpui-real-headless` | 0 | fail-closed blocked-probe。出力は 10 lines（run + 9 cases）で、`repo.sha` は `28f54bacff34df9bd99c399cedd7d9f367354e9f`。9 cases は `not_run` / `environment_blocked` / `environment_kind=deterministic-backend` / `real_window_session=not_started`。実 Window Pass は主張しない。 |
| `mise run test-formal` | 0 | 22 pass / 0 fail / 0 ignored。WAV 11、container 8、PCM NaN classification 3。property suite であり Kani 証明ではない。 |
| `mise exec -- prek run --all-files` | 0 | pin commit 時点の追跡ファイルで exit 0。docs/evidence 追加後の最終確認でも exit 0。 |

fresh worktree に `ui/node_modules` がなかったため、lane 前に `mise run setup-ui`（exit 0、npm devDependencies 復元）を実行した。これは検証 lane ではなく環境復元として記録する。復元後の canonical UI lane は exit 0 だった。

GPUI 系の compile/build では既存の `proc-macro-error2 v2.0.1` 将来互換性警告が出た。mbx managed target では git checkout 内の絶対パスに stable cache mapping がない警告が出た。いずれも今回追加・更新した依存や検証条件の緩和ではない。警告を抑制する変更はしていない。

必要な Windows headless lane が通過したため、この slice では `8ed7cd7d` を採用する。これは最終製品受入ではない。統合 CI は merge 後の対象 AudioLens SHA で別途判定する。

## Requirement × Result

| Requirement | Result | 根拠 |
| --- | --- | --- |
| PIN | Pass | 25 packages が単一 SHA、vendor `REV` 一致、manifest 非変更、lock 差分は 25 source fragment のみ。 |
| DIFF | Pass | 3 commits / 14 files を分類。crate source は `ruviform-audio-test` の additive test-only helper だけ。 |
| AL | Pass | media/analysis/service/cli の check/test が exit 0。rf628 oracle を含む独立 oracle が非回帰。 |
| CLI | Pass | `check-cli-headless` が 10 headless crates で禁止 GUI/GPU/WebView framework なし。 |
| UI | Pass | TypeScript/GPUI headless、`al-desktop` Native Build/Link が exit 0。 |
| OBS | Pass | `obs_noninterference` 2 pass。 |
| FORMAL | Pass | property suite 22 pass。Kani 証明とは別。 |
| HYGIENE | Pass | toolchain/fmt/prek が exit 0。docs/evidence 追加後にも prek を再実行して exit 0。 |
| REAL | Pass（blocked-probe 形状） | 9 cases が実 Window Pass を主張せず `not_run` / `environment_blocked`。GUI-L2 Pass ではない。 |
| DRIFT | Pass | upstream main は最終確認で `46d2d1a6` へ進んだが、post-target drift として記録し、固定候補 `8ed7cd7d` を維持。 |

## pstack Verification

| 分類 | 結果 | 記録 |
| --- | --- | --- |
| Runtime Verification | Pass（変更範囲・Windows headless） | 実装後の実バイナリ/実サービス経路を canonical mise lane で実行した。pin guard、media/analysis/service/CLI の check/test、CLI headless 境界、GUI/UI/GPUI headless、`al-desktop` Native Build/Link、blocked-probe、OBS noninterference、fmt/prek は上表のとおり exit 0。これはローカル変更範囲の Runtime Verification であり、merge 後統合 CI や interactive GUI-L2 の Pass ではない。 |
| Formal Verification | NotApplicable（証明系として）。repository formal lane は Pass | pstack 上の証明系 Formal Verification（Kani/model checking 等）は、この additive/test-only dependency pin slice に要求される証明 artifact がないため実施しなかった。`mise run test-formal` は実行済みで 22 pass / 0 fail だが、WAV/MP4/AVI property suite であり Kani 証明ではない。この境界を変更しない。 |
| session subagent / independent review | NotRun | この Dispatch は helper worker/subagent を要求せず、worker preamble も「unless the task asks」条件で単独作業を指示していたため、worker 側の session subagent review は実施しなかった。レビュー未実施を実施済みと見せない。Coordinator の completion gate review は worker 内レビューではなく統合側の独立確認として扱う。 |

## upstream CI / consumer-verify

target exact `8ed7cd7d` では upstream `ci` run `47470270457`（workflow_dispatch、success、23 jobs success、https://github.com/scarecrow173/ruviform/actions/runs/47470270457）が観測された。同じ SHA の `daily-ci` run `47470243703`（success、https://github.com/scarecrow173/ruviform/actions/runs/47470243703）は `decide` と `decide-consumer-verify` の 2 jobs だけで、製品検証 job を含まない decision-only run と分類する。target exact の `consumer-verify` run は観測されなかった。commit status は `pending` で status 0 件だった。したがって upstream `ci` は exact success、daily-ci は decision-only success、consumer-verify は NotRun/unknown とする。ancestor や別 SHA の成功を target exact の Pass に昇格しない。

## NotRun と判定範囲

| 検証 | 要求状態と結果 | 残る作業 |
| --- | --- | --- |
| Windows GUI-L2 | slice では Deferred / NotRun。提供する GUI の最終受入では Required | 実 Window の入力、focus、描画、IME/DPI を interactive Windows で判定する。 |
| Windows EXT-L3 | Deferred / NotRun。未提供の Plugin/Device 接続は NotApplicable | 提供する接続機能を対象に OS API/実 ABI で検証する。 |
| macOS/Linux | slice では Deferred / NotRun。OS-L1 は最終受入で Required | 対象 AudioLens SHA の Native Build/Link・独立 oracle を確認する。 |
| merge 後の統合 CI | slice では Deferred / NotRun | 対象 AudioLens `main` SHA の Daily Full CI または手動 Full CI を照合する。 |
| exact upstream `consumer-verify` | target exact では未観測、NotRun/unknown | upstream target exact の証拠を確認する。 |
| exact upstream `daily-ci` の製品検証 | decision-only run のみ、製品検証 job は NotRun | product verification job を含む run を確認する。 |
| Synvelis、cross-consumer tuple | Deferred / NotRun | `ruviform SHA + audio-lens SHA + synvelis SHA` の一致 tuple を確認する。 |
| rf1171 oracle の AL 側消費 | NotRun | `pcm_describe_f32_bits` / `pcm_describe_f64_bits` や既存 precision oracle を製品検証へ接続する場合は `audio-lens#274` 側で別途判定する。 |
| Kani、性能・メモリ、長時間ベンチマーク | Deferred / NotRun | property suite を Kani 証明とみなさず、性能非回帰を別途検証する。 |

## 復帰手順

```bash
node tools/update-ruviform-rev.mjs cdabcbfd6316a840172f82b4421d6f1b91cea7b9
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

25 sources と vendor `REV` が旧 SHA に戻ったこと、lock に無関係な差分がないことを確認する。Required lane の失敗または未実行が残る場合は候補を採用しない。
