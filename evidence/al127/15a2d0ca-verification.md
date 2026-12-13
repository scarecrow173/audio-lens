# AL #127: Ruviform `15a2d0ca` の Windows headless 検証

## 対象と環境

- 2026-12-04、Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`。mise `2026.11.2`、rustc/cargo `1.99.1`、Node `26.12.1`、npm `11.20.0`、prek `0.5.7`。
- AudioLens base: `e784689f65020696c91ad1169619e3377a56c8d6`。pin 更新 commit は `a2378a0137eb5489953e9ef7e1c6c18f4e6b2349`、branch は `chore/127-ruviform-pin-current`。
- Ruviform: `00d1aa2c4f2b68f545fa8e0898a51d238964b1ef` → `15a2d0ca618cfb6d5f28aea81c753982590a8a1d`。`Cargo.lock` resolved SHA も `15a2d0ca618cfb6d5f28aea81c753982590a8a1d`。
- [設計](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/designs/ruviform-15a2d0ca-rev-watch.md)・[仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/ruviform-15a2d0ca-rev-watch.md)・[検証仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/ruviform-15a2d0ca-rev-watch.md)

## upstream drift

作業開始時と pin 更新後の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は、いずれも候補 `15a2d0ca618cfb6d5f28aea81c753982590a8a1d` だった。検証中の drift はない。

## 上流差分と AudioLens の利用範囲

`00d1aa2c..15a2d0ca` は 4 commits、20 files（+905/−24）。分類したファイル数は docs 13、evidence 6、tools 1 である。crate production source、crate test、crate manifest、upstream lock/manifest、workflow、vendor の差分は 0 件だった。`00d1aa2c` は `15a2d0ca` の ancestor である。

| 上流コミット | 分類 | AudioLens への影響 |
| --- | --- | --- |
| `29ee7958` | upstream SysVAD endpoint selection を endpoint contract ベースへ修正する診断 lane の変更。PowerShell script、docs、evidence。 | 採用。製品解析経路外の upstream diagnostic tooling。crate source 差分なし。 |
| `9a965005` | endpoint contract の topology backlink 誤判定を修正する診断 lane の変更。PowerShell script、docs、evidence。 | 採用。製品解析経路外の upstream diagnostic tooling。crate source 差分なし。 |
| `42e8310e` | rf1118 closeout evidence の再評価。docs/evidence のみ。 | 採用。実行経路への影響なし。 |
| `15a2d0ca` | rf1118 closeout reassessment の docs index 同期。 | 採用。実行経路への影響なし。 |

AudioLens lock の 25 package は `ruviform-audio`、`audio-analysis`、`audio-core`、`audio-plugin-bridge`、`audio-test`、`dsp`、`exec`、`graph`、`io-avi`、`io-file`、`io-symphonia`、`math`、`media-core`、`media-io`、`numeric`、`observability`、`plugin-core`、`plugin-host`、`rt`、`ui`、`ui-gpui`、`ui-test`、`ui-theme`、`video-core`、`viz` である。この range では 25 package すべての crate source が無差分であり、direct/transitive どちらにも新しい挙動変更は入らない。

`crates/` と `ui/` で `CommandParams`、`CommandParam`、`submit_input`、`InputSpec`、`OutOfProcessPluginHost`、`EndpointDetachToken`、`Plugin::buses` を検索したが direct use は 0 件だった。gpui source switch、`Plugin::buses` 契約変更、wire version bump、`Input`/`CommandParams`、IME/native surface、`ruviform-audio` capture 修正は `00d1aa2c` までに取り込み済みであり、今回の range では NotApplicable である。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | 開始時・更新後とも `15a2d0ca...`。 |
| `node tools/update-ruviform-rev.mjs 15a2d0ca618cfb6d5f28aea81c753982590a8a1d` | 0 | 25 packages を候補 SHA へ更新。 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform/REV` が候補 SHA に一致。vendor は gitignore 対象。 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立。 |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA。 |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match`。 |
| `mise run setup-ui` | 0 | npm devDependencies を lock から復元。 |
| `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor が存在し、lock SHA に一致。 |

`Cargo.toml` 差分はない。PR 対象 diff の `Cargo.lock` は 25 個の ruviform source fragment の SHA 更新だけであり、package 追加・削除や無関係な version/source bump はない。gpui は前 slice から `scarecrow173/gpui` tag `v0.2.2-rf2`（peeled `b3144f286b942fbb5f478da73db13a826cef054a`）であり、今回の diff ではない。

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
| `mise run test-ui-gpui-real-headless` | 0 | fail-closed blocked-probe。pin commit 後の再実行では 10 lines（run + 9 cases）の `repo.sha` が `a2378a0137eb5489953e9ef7e1c6c18f4e6b2349`、9 cases は `not_run` / `environment_blocked` / `real_window_session=not_started` / `environment_kind=deterministic-backend`。実 Window Pass は主張しない。lease 外 tracked JSONL は検査後に復元した。 |
| `mise run test-formal` | 0 | 14 pass / 0 fail / 0 ignored。WAV/MP4/AVI property test。Kani 証明ではない。 |
| `mise exec -- prek run --all-files` | 0 | 実行時点の追跡ファイルの hook 検査。 |

GPUI Build/Link では既存の `proc-macro-error2 v2.0.1` 将来互換性警告が出た。この依存は今回追加・更新されたものではない。mbx の cache mapping warning と output move warning は managed target/cache の警告であり、検証失敗ではない。

必要な Windows headless lane が通過したため、この slice では `15a2d0ca` を採用する。これは最終製品受入ではない。統合 CI は merge 後の対象 AudioLens SHA で別途判定する。

## upstream CI / consumer-verify

target exact `15a2d0ca` の GitHub Actions run は未観測だった。exact target の upstream `ci` / `daily-ci` / `consumer-verify` は NotRun/unknown とする。ancestor や別 SHA の成功を exact Pass に昇格しない。

参考証拠として、直近 ancestor `9a965005` では `upstream-sysvad-comparison` run `47139955001` が success だった。`9a965005..15a2d0ca` は docs/evidence と docs index のみで production code 差分はないが、この run は target exact の CI Pass ではない。`f9985c4c` の upstream `ci` run `47067357308` と `consumer-verify` run `47084911327` も別 SHA の参考証拠であり、今回の exact Pass へ昇格しない。

## NotRun と判定範囲

| 検証 | 要求状態と結果 | 残る作業 |
| --- | --- | --- |
| Windows GUI-L2 | slice では Deferred / NotRun。提供する GUI の最終受入では Required | 実 Window の入力、focus、描画、IME/DPI を interactive Windows で判定する。 |
| Windows EXT-L3 | Deferred / NotRun。未提供の Plugin/Device 接続は NotApplicable | 提供する接続機能を対象に OS API/実 ABI で検証する。 |
| macOS/Linux | slice では Deferred / NotRun。OS-L1 は最終受入で Required | 対象 AudioLens SHA の Native Build/Link・独立 oracle を確認する。 |
| merge 後の統合 CI | slice では Deferred / NotRun | 対象 AudioLens `main` SHA の Daily Full CI または手動 Full CI を照合する。 |
| exact upstream `ci` / `consumer-verify` | target exact では未観測、NotRun/unknown | upstream target exact の証拠を確認する。 |
| Synvelis、cross-consumer tuple | Deferred / NotRun | `ruviform SHA + audio-lens SHA + synvelis SHA` の一致 tuple を確認する。 |
| rf1118 diagnostic lane の AL 側消費 | NotApplicable | AudioLens は upstream SysVAD comparison lane を製品検証へ取り込まない。 |
| Kani、性能・メモリ、長時間ベンチマーク | Deferred / NotRun | property suite を Kani 証明とみなさず、性能非回帰を別途検証する。 |

## 復帰手順

```bash
node tools/update-ruviform-rev.mjs 00d1aa2c4f2b68f545fa8e0898a51d238964b1ef
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

25 sources と vendor `REV` が旧 SHA に戻ったこと、lock に無関係な差分がないことを確認する。Required lane の失敗または未実行が残る場合は候補を採用しない。
