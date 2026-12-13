# AL #127: Ruviform `8c1db4a3` の Windows headless 検証

## 対象と環境

- 2026-12-02、Windows `10.0.26300.9974`、`x86_64-pc-windows-msvc`。mise `2026.11.2`、rustc `1.99.1`、Node `26.12.1`、npm `11.20.0`、prek `0.5.7`。
- AudioLens: `git fetch origin main` 後の `8028f7e45fef6dbd72fe34d3408203888439e767` から `chore/al127-ruviform-rev-watch` を作成。候補検証時の実装はこの base、依存は以下の候補 lock。
- Ruviform: `4ad7e1e1bbadbac4c018fdd01689bf765eb5b491` → `8c1db4a30af5190730aa67efac5379e19ffd167b`。`git ls-remote` で候補と上流 `main` の一致を確認。
- [設計](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/designs/ruviform-8c1db4a3-rev-watch.md)・[仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/ruviform-8c1db4a3-rev-watch.md)・[検証仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/ruviform-8c1db4a3-rev-watch.md)

## 上流差分と AudioLens の利用範囲

[固定 SHA 間の比較](https://github.com/scarecrow173/ruviform/compare/4ad7e1e1bbadbac4c018fdd01689bf765eb5b491...8c1db4a30af5190730aa67efac5379e19ffd167b)
は 8 commits、138 files。内訳は `crates/` 23、`drivers/` 6、`tools/` 6、
`.github/` 2、`docs/` 13、`evidence/` 88。`Cargo.toml` と `ui/` の上流差分はない。

| 上流コミット | 分類と差分 | AudioLens への影響 |
| --- | --- | --- |
| `0c729841` (RF 1111) | bridge 境界の stale write を扱う `param_delivery` テスト。 | bridge は分析テストの推移依存。本番 bridge の変更なし。上流テスト自体は実行しない。 |
| `c9d89657` (RF 1114) | WMS app-local probe の hosted runner 計測。workflow、C++ probe、PowerShell、証跡。 | MIDI probe を呼ばない。製品実装・featureへの変更なし。 |
| `d7a120ee` (RF 1116) | GPUI 本番 `RvfView` に `ComponentSpec::Input` の描画、フォーカス、編集・送信、IME 対応を追加。test observer に Input 投影を追加し、実 Window ドライバに文字入力・paste・IME 補助を追加。 | `al-desktop` は同じ描画・パッチ・キー処理を使用する。既存ノードは parity で、本番 feature の統合は Native Build/Link で確認する。AudioLens の ViewSpec は Input を生成しない。実 Window 上の入力・画素は保証しない。 |
| `1ed3fc78` (RF 1115) | WMS app-local probe 文書の索引追加。 | 実行経路への変更なし。 |
| `c6d87d19` (RF 1117) | Plugin 本番: `Plugin`/`ErasedPlugin::deactivate` を接続し、成功後だけ host/export が `Initialized` を確定する。CLAP/VST3 が実 ABI の停止後の非活性化・再活性化を実装し、CLAP の動的パラメータのルーティングと実 ABI テストを更新。 | `cargo tree --locked -p al-analysis -i ruviform-plugin-host --edges normal,dev` で host → bridge → `ruviform-audio-test` → `al-analysis`（dev）を確認。core も推移依存。AudioLens に deactivate の呼出はなく、CLAP/VST3 adapter、export、実 ABI fixture は lock 外。 |
| `9e3bd27a` (RF 1057) | 仮想 Audio driver 本体に WMI control/callsite 診断を追加し、`os_endpoint` テストを更新。 | driver と OS endpoint テストは利用しない。PCM fixture/oracle の実装差分なし。 |
| `e0fa105f` (RF 1119) | `os_endpoint` テスト・証跡に WASAPI trace と回帰の相関計測を追加。 | AudioLens はこの OS endpoint テストを呼ばない。PCM fixture/oracle の実装差分なし。 |
| `8c1db4a3` (RF 1120) | opt-in MIDI reference 比較 workflow、PowerShell、WinMM loopback テスト・仕様を追加。 | MIDI 比較は製品受入でも AudioLens の試験でもない。 |

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `mise exec -- cargo update -p ruviform-audio-analysis --precise 8c1db4a30af5190730aa67efac5379e19ffd167b` | 0 | 共通 Git source の 25 packages を更新。 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform/REV` が候補 SHA に一致。vendor は gitignore 対象。 |
| `mise exec -- cargo fetch --locked` | 0 | 候補で locked fetch 成立。 |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA。 |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match`。 |
| `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor が存在し、lock SHA に一致。 |

base の `Cargo.lock` の旧 SHA だけを新 SHA に置き換えた出力と、生成した
`Cargo.lock` がバイト一致した（`diff` exit 0、`git diff --numstat` は `25/25`）。
manifest・依存グラフ・GPUI fork の SHA に差分はない。

## Windows headless の実行結果

下表はこの slice の Required lane とその準備を記録する。fixture/oracle の判定に上流 CI の結果は用いていない。

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `mise run verify-toolchain` | 0 | Rust toolchain を確認。 |
| `mise run fmt` | 0 | 整形差分なし。 |
| `mise run check-cli-headless` | 0 | CLI の依存木に禁止 GUI/GPU/WebView framework なし。 |
| `mise run check al-media` / `mise run test al-media` | 0 / 0 | 型検査および media ingest、WAV/AVI/MP4・AAC、golden。235 pass。 |
| `mise run check al-analysis` / `mise run test al-analysis` | 0 / 0 | 型検査と 151 pass。RF628 独立 oracle 7 件（f64、長尺、gap/NaN/Validity）、AV sync 7 件（PTS・stream clock・provenance）。 |
| `mise run check al-service` / `mise run test al-service` | 0 / 0 | 型検査、Dataset query、cancel/resume、export。11 pass。 |
| `mise run check al-cli` / `mise run test al-cli` | 0 / 0 | 型検査、CLI・制御 CLI・OBS・Export。50 pass。 |
| `mise run check al-gui` / `mise run test al-gui` | 0 / 0 | 既定 feature の all-targets 型検査と 100 pass。 |
| `mise run test-formal` | 0 | WAV 7、MP4/AVI 7 の property test。Kani 証明ではない。 |
| `mise run test al-cli --test obs_noninterference` | 0 | 2 pass（失敗・無視 0、wall 20 秒、test harness 18.94 秒）。実 `al` を起動し、logging 設定間の解析値、CLI と Export の射影を比較。 |
| `mise run lint al-gui` | 0 | 既定 feature、warnings denied。 |
| `mise run setup-ui` | 0 | npm devDependencies を lock から復元。 |
| `mise run check-ui` / `mise run test-ui` | 0 / 0 | vendor 照合・型検査、113 pass（36 suites、失敗・skip 0）。 |
| `mise run check-ui-gpui` / `mise run lint-ui-gpui` | 0 / 0 | `gpui-test` の all-targets 型検査と lint。 |
| `mise run test-ui-gpui` | 0 | 118 pass（失敗・無視 0）。Fake/GPUI parity と scenario を含む。 |
| `mise run build-ui-gpui` | 0 | 本番 `gpui` feature の Native Build/Link。`al-desktop.exe` の生成を確認。 |
| `gpui-real` blocked-probe（下記） | 0 | fail-closed 自己検証のみ。実 Window は全 9 件 NotRun。 |
| `mise exec -- prek run --all-files` | 0 | 追跡ファイルの hook 検査。自動修正なし。 |

```bash
mise exec -- cargo run --locked -p al-gui --features gpui-real --bin al-gui-real-scenario -- --blocked-probe --out target/al127-gui-real-headless.jsonl
```

正規タスク `test-ui-gpui-real-headless` の出力先だけを変更した。ヘッダーの `repo.sha` は
AudioLens base と一致し、全 9 件が `not_run`、`environment_blocked`、
`deterministic-backend`、`real_window_session=not_started` であることを JSONL から確認した。
ファイルの SHA-256 は `14ca0d5dd0d622c429b4f024fe846aad97307da20b8103c69f57b7830822cd9b`。
`evidence/al219/` の既存証跡は変更していない。

GPUI の Build/Link で `proc-macro-error2 v2.0.1` の将来互換性警告が出た。
この依存は base から変わっておらず、前回の [4ad7e1e1 検証](4ad7e1e1-verification.md)でも同じ警告を記録している。

必要な Windows headless lane がすべて通過したため、この slice では `8c1db4a3` を採用する。
これは最終製品受入ではない。統合 CI はマージ後の対象 AudioLens SHA で別途判定する。

## NotRun と判定範囲

| 検証 | 要求状態と結果 | 残る作業 |
| --- | --- | --- |
| Windows GUI-L2 | slice では Deferred / NotRun。提供する GUI の最終受入では Required | 実 Window の入力、フォーカス、描画、IME/DPI を interactive Windows で判定する。 |
| Windows EXT-L3 | Deferred / NotRun。未提供の Plugin/Device 接続は NotApplicable | 提供する接続機能を対象に、OS API/実 ABI を経由する別の検証を行う。 |
| macOS/Linux | slice では Deferred / NotRun。OS-L1 は最終受入で Required | 対象 AudioLens SHA の Native Build/Link・独立 oracle を確認する。 |
| マージ後の統合 CI | slice では Deferred / NotRun | 対象 AudioLens `main` SHA の Daily Full CI または手動 Full CI を照合する。 |
| exact upstream CI / consumer-verify、Synvelis、cross-consumer | Deferred / NotRun | 候補と各 Consumer の SHA が一致する証跡を別途確認する。 |
| Kani、性能・メモリ、長時間ベンチマーク | Deferred / NotRun | AL property suite を Kani 証明とみなさず、性能非回帰も別途検証する。 |

## 復帰手順

ローカル再現または採用後の切り戻しでは、リポジトリルートで旧 SHA に対して
同じ scoped update を行い、vendor を再同期する。

```bash
mise exec -- cargo update -p ruviform-audio-analysis --precise 4ad7e1e1bbadbac4c018fdd01689bf765eb5b491
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

25 sources と vendor `REV` が旧 SHA に戻ったこと、lock に無関係な差分がないことを確認する。
原因が候補の回帰か実行環境かを切り分け、Required lane の失敗または未実行が残る場合は候補を採用しない。
