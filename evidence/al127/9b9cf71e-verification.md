# AL #127: Ruviform `9b9cf71e` の Windows headless 検証

## 対象と環境

- 2026-12-05、Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`。mise `2026.11.2`、rustc/cargo `1.99.1`、Node `26.12.1`、npm `11.20.0`、prek `0.5.7`。
- AudioLens base: `5c05516488fe82b2b0d28ddf61dd615678e05ddf`。pin 更新 commit は `40fdac885587c821b01d79f8bfca9ddacda3b55d`、branch は `chore/127-ruviform-pin-9b9cf71e`。
- Ruviform: `b50dd296acee936bb218fd7c4a3e4c708f4da951` → `9b9cf71e6d848247399491ded86372d17445727c`。`Cargo.lock` resolved SHA も `9b9cf71e6d848247399491ded86372d17445727c`。
- [設計](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/designs/ruviform-9b9cf71e-rev-watch.md)・[仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/ruviform-9b9cf71e-rev-watch.md)・[検証仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/ruviform-9b9cf71e-rev-watch.md)

## upstream drift

作業開始時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は候補 `9b9cf71e6d848247399491ded86372d17445727c` だった。最終確認時の upstream main は `a7d36141f349ea7c1634c6718cf6aaef61a9dfb3` へ進んだ。`9b9cf71e..a7d36141` は GitHub compare API で 1 commit / 2 files、`docs/evidence/audio-device-midi-evidence.md` と `evidence/rf251-audio-input/report.md` の docs/evidence 差分だった。固定候補は upstream main へ浮動化せず、`9b9cf71e` を維持した。

## 上流差分と AudioLens の利用範囲

`b50dd296..9b9cf71e` は 1 commit、5 files（+393/−36）。commit は `9b9cf71e6d848247399491ded86372d17445727c`（`test(audio): endian repacking oracle を追加 (#1184)`）で、parent は旧 pin `b50dd296acee936bb218fd7c4a3e4c708f4da951` である。

| 上流ファイル | 増減 | 分類 | AudioLens への影響 |
| --- | ---: | --- | --- |
| `crates/ruviform-audio-test/src/oracle.rs` | +74/−6 | test-only oracle の source | `pcm_assert_endian_repacking` を追加。既存 API は残る。AL lock 内だが dev-dependency 経由の試験利用に限る。 |
| `crates/ruviform-audio-test/tests/oracle.rs` | +248/−2 | upstream crate test | dependency として compile される AL 製品コードではない。 |
| `docs/designs/issue-1171-pcm-transfer-precision-oracle.md` | +19/−3 | docs | 実行経路への影響なし。 |
| `evidence/rf1171/pcm-transfer-precision-oracle/README.md` | +44/−22 | evidence | 実行経路への影響なし。 |
| `evidence/rf1171/pcm-transfer-precision-oracle/windows-x86_64-witness.txt` | +8/−3 | evidence | 実行経路への影響なし。 |

`pcm_assert_endian_repacking` は source と observed の幅と endian を別々に受け取り、幅宣言が一致する場合だけ各 byte 列を宣言された endian で整数語へ decode して順序付きに比較する。正しい little-endian ↔ big-endian repacking を受理し、quiet bit、符号、payload、語順の変更を拒否する。API は additive で、test-only の `ruviform-audio-test` に置かれる。

`pcm_assert_transparent_transfer` は内部実装が `pcm_word_bytes`、`validate_pcm_byte_shape`、`compare_pcm_words` へ分割された。公開 signature、幅と endian を共有する前提、byte length と frame shape の検査、整数語の完全一致という契約は変わらない。`pcm_assert_eq`、`pcm_reference_block`、`PcmFixture`、`PcmScenario` に差分はない。

AudioLens の direct use は `crates/al-analysis/tests/rf628_oracle.rs` の既存 rf628 fixture/oracle に限られる。`rg` で `crates/` と `ui/` を確認し、`pcm_assert_endian_repacking`、`pcm_assert_transparent_transfer`、`pcm_assert_f32_to_f64`、`pcm_assert_f64_to_f32` の direct use は 0 件だった。既存 direct use は `PcmFixture`、`PcmScenario`、`pcm_reference_block`、`pcm_assert_eq` で、該当ファイルは `crates/al-analysis/Cargo.toml` のコメントと `crates/al-analysis/tests/rf628_oracle.rs` だけである。`cargo tree --locked -i ruviform-audio-test` では `al-analysis` の dev-dependency として現れた。`ruviform-audio-device` は `Cargo.lock` と依存木に入らない。

rf#1171 は open のまま残る。この slice は upstream main 追従であり、rf#1171 の close を待たない。rf#1171/evidence が consumer 接続の追跡先として `audio-lens#274` を示す点は参照情報であり、この slice の依存条件ではない。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | 開始時は `9b9cf71e...`、最終確認時は drift 後の `a7d36141...`。 |
| `node tools/update-ruviform-rev.mjs 9b9cf71e6d848247399491ded86372d17445727c` | 0 | 25 packages を候補 SHA へ更新。 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform/REV` が候補 SHA に一致。vendor は gitignore 対象。 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立。依存取得の補助証拠であり、canonical は mise task。 |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA。 |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match`。 |
| `mise run setup-ui` | 0 | npm devDependencies を lock から復元。検証ではなく setup。 |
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
| `mise run test-ui-gpui-real-headless` | 0 | fail-closed blocked-probe。出力は 10 lines（run + 9 cases）で、`repo.sha` は `40fdac885587c821b01d79f8bfca9ddacda3b55d`。9 cases は `not_run` / `environment_blocked` / `environment_kind=deterministic-backend` / `real_window_session=not_started`。実 Window Pass は主張しない。 |
| `mise run test-formal` | 0 | 22 pass / 0 fail / 0 ignored。WAV/MP4/AVI property test。Kani 証明ではない。 |
| `mise exec -- prek run --all-files` | 0 | pin commit 時点の追跡ファイルで exit 0。docs/evidence 追加後の staged tree でも最終確認として exit 0。 |

GPUI/formal の件数は、canonical lane の exit 0 後に同じ mise コマンドを cache 済み環境で再実行した出力でも 118 pass / 22 pass を確認した。確認再実行では既存の `proc-macro-error2 v2.0.1` 将来互換性警告と、mbx managed target への output move が `os error 5` で bypass される警告が出た。いずれも今回追加・更新した依存や検証条件の緩和ではない。警告を抑制する変更はしていない。

必要な Windows headless lane が通過したため、この slice では `9b9cf71e` を採用する。これは最終製品受入ではない。統合 CI は merge 後の対象 AudioLens SHA で別途判定する。

## Requirement × Result

| Requirement | Result | 根拠 |
| --- | --- | --- |
| PIN | Pass | 25 packages が単一 SHA、vendor `REV` 一致、manifest 非変更、lock 差分は 25 source fragment のみ。 |
| DIFF | Pass | 1 commit / 5 files を分類。crate source は `ruviform-audio-test` の additive test-only oracle だけ。 |
| AL | Pass | media/analysis/service/cli の check/test が exit 0。rf628 oracle を含む独立 oracle が非回帰。 |
| CLI | Pass | `check-cli-headless` が 10 headless crates で禁止 GUI/GPU/WebView framework なし。 |
| UI | Pass | TypeScript/GPUI headless、`al-desktop` Native Build/Link が exit 0。 |
| OBS | Pass | `obs_noninterference` 2 pass。 |
| FORMAL | Pass | property suite 22 pass。Kani 証明とは別。 |
| HYGIENE | Pass | toolchain/fmt/prek が exit 0。docs/evidence 追加後の staged tree でも prek を再実行して exit 0。 |
| REAL | Pass（blocked-probe 形状） | 9 cases が実 Window Pass を主張せず `not_run` / `environment_blocked`。GUI-L2 Pass ではない。 |
| DRIFT | Pass | 固定候補 `9b9cf71e` を維持し、drift 後の `a7d36141` を候補へ昇格しなかった。 |

## upstream CI / consumer-verify

target exact `9b9cf71e` では GitHub check runs が 0 件、commit status も `pending` で status 0 件だった。`gh run list --repo scarecrow173/ruviform --commit 9b9cf71e...` でも upstream `ci` / `daily-ci` / `consumer-verify` は観測されず、PR #1184 の branch checks も報告されなかった。したがって upstream covering CI は NotRun/unknown とする。rf#1181 は upstream Full CI failure tracker として open だが、この slice の target exact 証拠ではない。

upstream evidence には endian-repacking oracle の実装コミットに対する Windows ローカル Passと、追加前 oracle の 3OS 手動 Full CI が記録されている。これらは target exact `9b9cf71e` の upstream `ci` / `daily-ci` / `consumer-verify` Pass ではない。ancestor や別 SHA の成功を target exact の Pass に昇格しない。

## NotRun と判定範囲

| 検証 | 要求状態と結果 | 残る作業 |
| --- | --- | --- |
| Windows GUI-L2 | slice では Deferred / NotRun。提供する GUI の最終受入では Required | 実 Window の入力、focus、描画、IME/DPI を interactive Windows で判定する。 |
| Windows EXT-L3 | Deferred / NotRun。未提供の Plugin/Device 接続は NotApplicable | 提供する接続機能を対象に OS API/実 ABI で検証する。 |
| macOS/Linux | slice では Deferred / NotRun。OS-L1 は最終受入で Required | 対象 AudioLens SHA の Native Build/Link・独立 oracle を確認する。 |
| merge 後の統合 CI | slice では Deferred / NotRun | 対象 AudioLens `main` SHA の Daily Full CI または手動 Full CI を照合する。 |
| exact upstream `ci` / `consumer-verify` | target exact では未観測、NotRun/unknown | upstream target exact の証拠を確認する。 |
| Synvelis、cross-consumer tuple | Deferred / NotRun | `ruviform SHA + audio-lens SHA + synvelis SHA` の一致 tuple を確認する。 |
| rf1171 oracle の AL 側消費 | NotRun | `pcm_assert_endian_repacking` を製品検証へ接続する場合は `audio-lens#274` 側で別途判定する。 |
| Kani、性能・メモリ、長時間ベンチマーク | Deferred / NotRun | property suite を Kani 証明とみなさず、性能非回帰を別途検証する。 |

## 復帰手順

```bash
node tools/update-ruviform-rev.mjs b50dd296acee936bb218fd7c4a3e4c708f4da951
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

25 sources と vendor `REV` が旧 SHA に戻ったこと、lock に無関係な差分がないことを確認する。Required lane の失敗または未実行が残る場合は候補を採用しない。
