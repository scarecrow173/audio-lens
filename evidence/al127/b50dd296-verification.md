# AL #127: Ruviform `b50dd296` の Windows headless 検証

## 対象と環境

- 2026-12-04、Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`。mise `2026.11.2`、rustc/cargo `1.99.1`、Node `26.12.1`、npm `11.20.0`、prek `0.5.7`。
- AudioLens base: `f019a0851d965a47117777ff72393c432c7e412c`。pin 更新 commit は `f1b19fb985cc18d6ea27a2617558e62460c570e6`、branch は `chore/127-ruviform-pin-current`。
- Ruviform: `15a2d0ca618cfb6d5f28aea81c753982590a8a1d` → `b50dd296acee936bb218fd7c4a3e4c708f4da951`。`Cargo.lock` resolved SHA も `b50dd296acee936bb218fd7c4a3e4c708f4da951`。
- [設計](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/designs/ruviform-b50dd296-rev-watch.md)・[仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/ruviform-b50dd296-rev-watch.md)・[検証仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/ruviform-b50dd296-rev-watch.md)

## upstream drift

作業開始時と最終確認時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は、いずれも候補 `b50dd296acee936bb218fd7c4a3e4c708f4da951` だった。検証中の drift はない。

## 上流差分と AudioLens の利用範囲

`15a2d0ca..b50dd296` は 17 commits、167 files（+34964/−195）。分類したファイル数は evidence 118、docs 22、tools 10、drivers 8、crates 7、workflow 2 である。`15a2d0ca` は `b50dd296` の ancestor である。

crate の差分は `ruviform-audio-device` に 3 files、`ruviform-audio-test` に 4 files だけである。`ruviform-audio-device` は AudioLens の `Cargo.lock` と依存木に入らない。AudioLens lock 内で source diff を持つのは `ruviform-audio-test` だけであり、残り 24 package に crate source diff はない。

| 上流コミット | 分類 | AudioLens への影響 |
| --- | --- | --- |
| `f9be4e9c` | rf1034 closeout evidence の再評価。docs/evidence。 | 採用。実行経路への影響なし。 |
| `39671e87` | rf1034 reassessment の docs index 同期。 | 採用。実行経路への影響なし。 |
| `c259c65b` | rf1034 final CI confirmation の記録。evidence。 | 採用。実行経路への影響なし。 |
| `8f955b6e` | upstream SysVAD の Native WASAPI 比較 lane。workflow、`ruviform-audio-test` の test file、tools、docs/evidence。 | 採用。upstream diagnostic lane と crate test の変更。dependency として compile する `src/` はこの commit では変わらない。 |
| `f00be6fa` | xrun/device loss の注入・観測。`ruviform-audio-device` source、tools、evidence。 | 採用。`ruviform-audio-device` は AL lock 外。opt-in diagnostic を製品精度証拠へ転用しない。 |
| `337b9a17` | device loss の endpoint 状態と HRESULT 記録。`ruviform-audio-device` source/test、tools、evidence。 | 採用。AL lock 外の upstream device backend 観測。 |
| `334c1b0d` | device interface と PortCls remove の相関。tools/evidence。 | 採用。AL 依存木外の diagnostic tooling。 |
| `ced89e58` | virtual driver remove と `STATUS_DEVICE_BUSY` の相関。driver、tools、evidence。 | 採用。Windows driver source は AL Rust 依存木外。 |
| `0d798bd7` | PCM transparent transfer と precision conversion の独立 oracle。`ruviform-audio-test` source/test、docs/evidence。 | 採用。AL lock 内の唯一の crate source 変更。既存 rf628 API へ additive であり、compile/test で非回帰を確認した。 |
| `53f3cb52` | native/fault probe 後の rf1118 closeout 再評価。docs/evidence。 | 採用。実行経路への影響なし。 |
| `0883ab1d` | driver adapter lifetime attribution observability。workflow、driver、evidence。 | 採用。AL 依存木外の driver diagnostic。 |
| `1895352e` | device recreation の責務境界と次実装 slice の設計。docs/evidence。 | 採用。実行経路への影響なし。 |
| `d9e1f896` | removal 完了証拠を待って device を再作成する upstream lane。workflow、tools、evidence。 | 採用。AL 依存木外の diagnostic lane。 |
| `7dce4ae1` | removal wait strong evidence validation の記録。tools/evidence。 | 採用。AL 依存木外の記録と tooling。 |
| `e07d59ef` | removal quiescence contract の再設計。docs/evidence。 | 採用。実行経路への影響なし。 |
| `f8d6d7e5` | removal quiescence gate を lifecycle evidence で fail-closed 化。tools/evidence。 | 採用。AL 依存木外の upstream gate。 |
| `b50dd296` | hosted BLOOP probe evidence の保存。docs/evidence。 | 採用。実行経路への影響なし。 |

`ruviform-audio-test` の `src/pcm.rs` には `PCM_WITNESS_F32` と `PCM_WITNESS_F64` が追加された。`src/oracle.rs` には `PcmWordWidth`、`PcmByteOrder`、`pcm_assert_transparent_transfer`、`pcm_assert_f32_to_f64`、`pcm_assert_f64_to_f32` が追加された。既存の `PcmFixture`、`PcmScenario`、`pcm_reference_block`、`pcm_assert_eq` の実装差分はない。AudioLens の direct use は `crates/al-analysis/tests/rf628_oracle.rs` の既存 rf628 fixture/oracle に限られ、追加された API の direct use は 0 件だった。

`crates/` と `ui/` で `CommandParams`、`CommandParam`、`submit_input`、`InputSpec`、`OutOfProcessPluginHost`、`EndpointDetachToken`、`Plugin::buses` を検索したが direct use は 0 件だった。gpui source switch、`Plugin::buses` 契約変更、wire version bump、`Input`/`CommandParams`、IME/native surface、`ruviform-audio` capture 修正は `15a2d0ca` までに取り込み済みであり、今回の range では NotApplicable である。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | 開始時・最終確認時とも `b50dd296...`。 |
| `node tools/update-ruviform-rev.mjs b50dd296acee936bb218fd7c4a3e4c708f4da951` | 0 | 25 packages を候補 SHA へ更新。 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform/REV` が候補 SHA に一致。vendor は gitignore 対象。 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立。 |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA。 |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match`。 |
| `mise run setup-ui` | 0 | npm devDependencies を lock から復元。 |
| `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor が存在し、lock SHA に一致。 |

`Cargo.toml` 差分はない。PR 対象 diff の `Cargo.lock` は 25 個の ruviform source fragment の SHA 更新だけであり、package 追加・削除や無関係な version/source bump はない。gpui は前 slice から `scarecrow173/gpui` tag `v0.2.2-rf2`（peeled `b3144f286b942fbb5f478da73db13a826cef054a`）であり、今回の diff ではない。upstream `ui/` TypeScript source に差分はなく、vendor の内容は変わらず `REV` だけが候補 SHA へ同期された。

## Windows headless の実行結果

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `mise run verify-toolchain` | 0 | rustc/cargo `1.99.1`、rustfmt/clippy を確認。 |
| `mise run fmt` | 0 | 整形差分なし。 |
| `mise run check al-analysis` / `mise run test al-analysis` | 0 / 0 | 151 pass / 0 fail / 0 ignored。rf628 oracle 7 pass を含み、f64、長尺、gap/NaN/Validity、PTS/provenance を確認。 |
| `mise run check al-service` / `mise run test al-service` | 0 / 0 | 11 pass / 0 fail / 0 ignored。Dataset query、cancel/resume、export。 |
| `mise run check al-cli` / `mise run test al-cli` | 0 / 0 | 50 pass / 0 fail / 0 ignored。CLI・制御 CLI・OBS・Export。 |
| `mise run test al-cli --test obs_noninterference` | 0 | 2 pass / 0 fail / 0 ignored。logging 状態が解析値・CLI・Export 射影へ干渉しない。 |
| `mise run check-cli-headless` | 0 | CLI 依存木に禁止 GUI/GPU/WebView framework なし（10 headless crates）。 |
| `mise run check al-gui` / `mise run lint al-gui` / `mise run test al-gui` | 0 / 0 / 0 | 100 pass / 0 fail / 0 ignored。 |
| `mise run check-ui` / `mise run test-ui` | 0 / 0 | vendor 照合・型検査、113 pass（36 suites、fail 0）。 |
| `mise run check-ui-gpui` / `mise run lint-ui-gpui` / `mise run test-ui-gpui` | 0 / 0 / 0 | 118 pass / 0 fail / 0 ignored。Fake/GPUI parity と scenario を含む。 |
| `mise run build-ui-gpui` | 0 | gpui fork 経由の `al-desktop` Native Build/Link。 |
| `mise run test-ui-gpui-real-headless` | 0 | fail-closed blocked-probe。pin commit 後の出力は 10 lines（run + 9 cases）で、`repo.sha` は `f1b19fb985cc18d6ea27a2617558e62460c570e6`。9 cases は `not_run` / `environment_blocked` / `real_window_session=not_started`。実 Window Pass は主張しない。lease 外 tracked JSONL は検査後に復元した。 |
| `mise run test-formal` | 0 | 22 pass / 0 fail / 0 ignored。WAV/MP4/AVI property test。Kani 証明ではない。 |
| `mise exec -- prek run --all-files` | 0 | 実行時点の追跡ファイルの hook 検査。docs 追加後の最終結果は後段へ記録する。 |

GPUI Build/Link では既存の `proc-macro-error2 v2.0.1` 将来互換性警告が出た。この依存は今回追加・更新されたものではない。mbx の cache mapping warning、build-script UTF-8 warning、output move warning は managed target/cache の警告であり、検証失敗ではない。警告を抑制する変更はしていない。

必要な Windows headless lane が通過したため、この slice では `b50dd296` を採用する。これは最終製品受入ではない。統合 CI は merge 後の対象 AudioLens SHA で別途判定する。

## upstream CI / consumer-verify

target exact `b50dd296` では `ci-issue-tracker-reconcile` run `47349103142` success だけを観測した。exact target の upstream `ci` / `daily-ci` / `consumer-verify` は未観測であり、NotRun/unknown とする。ancestor や別 SHA の成功を exact Pass に昇格しない。

参考証拠として、直近 ancestor `f8d6d7e5` では `ci` run `47318050683` と `daily-ci` run `47317987734` が success だった。`f8d6d7e5` は `b50dd296` の ancestor であり、`f8d6d7e5..b50dd296` は 1 commit、17 files の docs/evidence だけで production code 差分はない。それでもこの ancestor 成功は target exact の CI Pass ではない。

## NotRun と判定範囲

| 検証 | 要求状態と結果 | 残る作業 |
| --- | --- | --- |
| Windows GUI-L2 | slice では Deferred / NotRun。提供する GUI の最終受入では Required | 実 Window の入力、focus、描画、IME/DPI を interactive Windows で判定する。 |
| Windows EXT-L3 | Deferred / NotRun。未提供の Plugin/Device 接続は NotApplicable | 提供する接続機能を対象に OS API/実 ABI で検証する。 |
| macOS/Linux | slice では Deferred / NotRun。OS-L1 は最終受入で Required | 対象 AudioLens SHA の Native Build/Link・独立 oracle を確認する。 |
| merge 後の統合 CI | slice では Deferred / NotRun | 対象 AudioLens `main` SHA の Daily Full CI または手動 Full CI を照合する。 |
| exact upstream `ci` / `consumer-verify` | target exact では未観測、NotRun/unknown | upstream target exact の証拠を確認する。 |
| Synvelis、cross-consumer tuple | Deferred / NotRun | `ruviform SHA + audio-lens SHA + synvelis SHA` の一致 tuple を確認する。 |
| rf1118/rf1171 diagnostic oracle の AL 側消費 | NotApplicable | AudioLens は upstream virtual driver diagnostic lane を製品検証へ取り込まない。 |
| Kani、性能・メモリ、長時間ベンチマーク | Deferred / NotRun | property suite を Kani 証明とみなさず、性能非回帰を別途検証する。 |

## 復帰手順

```bash
node tools/update-ruviform-rev.mjs 15a2d0ca618cfb6d5f28aea81c753982590a8a1d
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

25 sources と vendor `REV` が旧 SHA に戻ったこと、lock に無関係な差分がないことを確認する。Required lane の失敗または未実行が残る場合は候補を採用しない。
