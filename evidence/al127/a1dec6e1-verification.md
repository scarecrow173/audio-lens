# AL #127: Ruviform `a1dec6e1` の Windows headless 検証

## 対象と環境

- 2026-12-02、Windows `10.0.26300.9974`、`x86_64-pc-windows-msvc`。mise `2026.11.2`、rustc `1.99.1`、Node `26.12.1`、npm `11.20.0`、prek `0.5.7`。
- AudioLens: pin 更新 commit `9aeec594381e2b285df935f226d156e5d5fbee12` に最新 `origin/main` `80f96386a178b618afaed8038bc46f9608b94cc7` を取り込んだ merge commit `90bd08efcf5b7bb9938370399fcca4e12b08897e` で最終検証した。文書と evidence はこの検証後の commit に含める。
- Ruviform: `8c1db4a30af5190730aa67efac5379e19ffd167b` → `a1dec6e1bcc9a30afa3c9137d803f598b9cf41db`。`Cargo.lock` resolved SHA も `a1dec6e1bcc9a30afa3c9137d803f598b9cf41db`。
- [設計](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/designs/ruviform-a1dec6e1-rev-watch.md)・[仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/ruviform-a1dec6e1-rev-watch.md)・[検証仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/ruviform-a1dec6e1-rev-watch.md)

## upstream drift

作業開始時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` では upstream main が固定候補 `a1dec6e1` と一致した。検証中に upstream main は `629e26a3c18491f22c73436af7cc67bf896b2c79`（`feat(plugin): L1 endpoint detach receipt を追加 (#1138)`）へ進行した。GitHub compare では `a1dec6e1..629e26a3` が 1 commit / 16 files、ahead 1 / behind 0 である。

Coordinator 決定に従い、本 slice は固定候補 `a1dec6e1` を維持する。`629e26a3` は未検証の drift であり、この slice の採用候補へ昇格しない。`629e26a3` への pin bump は後続 slice とする。

## 上流差分と AudioLens の利用範囲

[固定 SHA 間の比較](https://github.com/scarecrow173/ruviform/compare/8c1db4a30af5190730aa67efac5379e19ffd167b...a1dec6e1bcc9a30afa3c9137d803f598b9cf41db) は 10 commits、61 files（+8,825/−647）。内訳は crate production source 10、crate test 6、crate manifest 1、上流 `Cargo.lock` 1、docs 13、drivers 5、evidence 24、workflow 1。上流 `ui/` の source 差分はない。

| 上流コミット | 分類と差分 | AudioLens への影響 |
| --- | --- | --- |
| `d38c7c8f` (rf#1122) | positive capture overflow を正式 Unsupported として再定義する docs/test 整理。 | AudioLens の runtime/API 差分なし。 Unsupported 語彙の参照として記録する。 |
| `8bd289c0` (rf#1124) | rf1009 overflow design の docs index 更新。 | 実行経路への変更なし。 |
| `57b9f7ac` (rf#1126) | `ruviform-ui-gpui/src/gpui_driver/real_window.rs` で real Input GUI-L2 session 開始時の focus 観測を OS snapshot から seed。 | `ruviform-ui-gpui` は `al-gui` の direct dependency。変更は `real-scenario` の実 Window 経路に限定され、headless fake/parity の対象外。compile/link と blocked-probe の fail-closed 形状を確認し、実 Window GUI-L2 Pass には昇格しない。 |
| `cb7d2802` (rf#1127) | plugin-test L1 attach note-off oracle を output-loss contract に整合。 | upstream の plugin test oracle。AudioLens の PCM oracle 実装や direct contract の変更ではない。 |
| `b8d8b994` (rf#1130) | rf1118 output position source probe、virtual audio driver/WMI/probe 関連差分。 | `ruviform-audio-device` は AudioLens lock 外。driver/probe は製品解析経路で利用しない。 |
| `b9c55eb2` (rf#1133) | plugin process outcome observability。`EndpointProcessOutcome`、`ProcessOutcomeProvenance`、bridge の bounded `ProcessOutcomeReport` channel と overflow counter を追加。 | additive observability。既存 `PluginEndpoint::process` は provenance を落とした legacy result を返し、`Err(HostError)` 経路と失敗時出力 silence の意味は維持される。AudioLens に direct use はなく、`ruviform-audio-test` 経由の推移依存として compile 非回帰を確認する。 |
| `8a830a4d` (rf#1134) | rf1118 transient position probe。 | `ruviform-audio-device` / driver / probe 側。AudioLens lock 外または未利用。 |
| `41fed79b` (rf#1135) | rf1129 process result observability documents の index 更新。 | 実行経路への変更なし。 |
| `3405036a` (rf#1136) | rf465 legacy webview retirement ledger の更新。 | 実行経路への変更なし。Legacy 撤去 Gate の最終判定は別 slice。 |
| `a1dec6e1` (rf#1137) | os endpoint probe harness legs の安定化。 | `ruviform-audio-test/tests/os_endpoint.rs` 等の upstream test harness。AudioLens が利用する PCM fixture/oracle の実装変更ではない。 |

AudioLens 側の direct use を `rg` で確認した。`ruviform_plugin_host`、`ruviform_audio_plugin_bridge`、`PluginEndpoint`、`ProcessOutcome` の `crates/`・`ui/` 内一致は 0 件。`ruviform-audio-test` の direct use は `crates/al-analysis/tests/rf628_oracle.rs` の deterministic PCM fixture / oracle（`PcmFixture`、`PcmScenario`、`pcm_reference_block`）のみである。`ruviform-ui-gpui` は `al-gui` の optional direct dependency で、`al-desktop` が `GpuiDriver`/`ViewMount`、real scenario binary が real-window harness API を利用する。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | 開始時は `a1dec6e1bcc9a30afa3c9137d803f598b9cf41db`。最終確認時は drift 節の SHA。 |
| `node tools/update-ruviform-rev.mjs a1dec6e1bcc9a30afa3c9137d803f598b9cf41db` | 0 | 共通 Git source の 25 packages を更新。 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform/REV` が候補 SHA に一致。vendor は gitignore 対象。 |
| `mise exec -- cargo fetch --locked` | 0 | 候補で locked fetch 成立。最終 merge 後も exit 0。 |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA。最終 merge 後も exit 0。 |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match`。最終 merge 後も exit 0。 |
| `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor が存在し、lock SHA に一致。最終 merge 後も exit 0。 |

`Cargo.toml` 差分はない。PR 対象 diff の `Cargo.lock` は 25 個の ruviform source fragment の SHA 更新のみであり、package 追加・削除や無関係な version/source bump はない。

## Windows headless の実行結果

下表は最新 `origin/main` 取り込み後の最終 lane を記録する。fixture/oracle の判定に上流 CI の結果は用いていない。

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `mise run verify-toolchain` | 0 | Rust toolchain を確認。 |
| `mise run fmt` | 0 | 整形差分なし。 |
| `mise run check-cli-headless` | 0 | CLI の依存木に禁止 GUI/GPU/WebView framework なし。 |
| `mise run check al-media` / `mise run test al-media` | 0 / 0 | 型検査および media ingest、WAV/AVI/MP4・AAC、golden。241 pass / 0 fail / 0 ignored。 |
| `mise run check al-analysis` / `mise run test al-analysis` | 0 / 0 | 型検査と 151 pass / 0 fail / 0 ignored。RF628 独立 oracle（f64、長尺、gap/NaN/Validity）、AV sync（PTS・stream clock・provenance）を含む。 |
| `mise run check al-service` / `mise run test al-service` | 0 / 0 | 型検査、Dataset query、cancel/resume、export。11 pass / 0 fail / 0 ignored。 |
| `mise run check al-cli` / `mise run test al-cli` | 0 / 0 | 型検査、CLI・制御 CLI・OBS・Export。50 pass / 0 fail / 0 ignored。 |
| `mise run check al-gui` / `mise run test al-gui` | 0 / 0 | 既定 feature の all-targets 型検査と 100 pass / 0 fail / 0 ignored。 |
| `mise run test-formal` | 0 | 14 pass / 0 fail / 0 ignored。WAV/MP4/AVI property test であり Kani 証明ではない。 |
| `mise run test al-cli --test obs_noninterference` | 0 | 2 pass / 0 fail / 0 ignored。logging 設定間の解析値、CLI と Export の射影を比較。 |
| `mise run lint al-gui` | 0 | 既定 feature、warnings denied。 |
| `mise run setup-ui` | 0 | npm devDependencies を lock から復元。 |
| `mise run check-ui` / `mise run test-ui` | 0 / 0 | vendor 照合・型検査、113 pass（36 suites、fail 0・skip 0）。 |
| `mise run check-ui-gpui` / `mise run lint-ui-gpui` | 0 / 0 | `gpui-test` の all-targets 型検査と lint。 |
| `mise run test-ui-gpui` | 0 | 118 pass / 0 fail / 0 ignored。Fake/GPUI parity と scenario を含む。 |
| `mise run build-ui-gpui` | 0 | 本番 `gpui` feature の Native Build/Link。`al-desktop.exe` の生成を確認。 |
| `mise run test-ui-gpui-real-headless` | 0 | fail-closed blocked-probe のみ。実 Window は全 9 件 NotRun。 |
| `mise exec -- prek run --all-files` | 0 | 追跡ファイルの hook 検査。最終 tree で exit 0。自動修正なし。 |

```bash
mise run test-ui-gpui-real-headless
```

この canonical コマンドは内部で `cargo run --locked -p al-gui --features gpui-real --bin al-gui-real-scenario -- --blocked-probe --out evidence/al219/gui-real-headless.jsonl` を実行する。生成 JSONL のヘッダー `repo.sha` は検証 merge commit と一致し、全 9 件が `not_run`、`environment_blocked`、`deterministic-backend`、`real_window_session=not_started` であることを確認した。生成ファイルの SHA-256 は `98070bfbbf2f83aa4c78e595ab63d73e3aab79ff2b8f516063a31eef071543d8`。lease 外の tracked 証跡を残さないため、検査後に `evidence/al219/gui-real-headless.jsonl` を実行前の内容へ復元した（復元後 SHA-256 `c4c369e650378c7da3a3c5a193c7432c4727c9f67faeb6ef89f62109270e97af`）。この blocked-probe は実 Window Pass の証拠ではない。

GPUI の Build/Link で `proc-macro-error2 v2.0.1` の将来互換性警告が出た。この依存は今回の pin bump で追加・更新されたものではなく、前回の [8c1db4a3 検証](8c1db4a3-verification.md)でも同じ警告を記録している。

必要な Windows headless lane がすべて通過したため、この slice では `a1dec6e1` を採用する。これは最終製品受入ではない。統合 CI はマージ後の対象 AudioLens SHA で別途判定する。

## upstream CI / consumer-verify

2026-12-02T21:09Z 時点の GitHub Actions 最終再クエリで、target exact `a1dec6e1bcc9a30afa3c9137d803f598b9cf41db` に観測された run は `virtual-audio-driver-probe` run `46958106697`（workflow_dispatch、completed success）のみだった。target exact の upstream `ci` / `consumer-verify` run は未観測であり、NotRun/unknown とする。ancestor や別 SHA の成功を target exact の Pass に昇格しない。AudioLens 側 branch CI と merge 後 main SHA の CI は Coordinator の統合判定に委譲する。

## NotRun と判定範囲

| 検証 | 要求状態と結果 | 残る作業 |
| --- | --- | --- |
| Windows GUI-L2 | slice では Deferred / NotRun。提供する GUI の最終受入では Required | 実 Window の入力、フォーカス、描画、IME/DPI を interactive Windows で判定する。 |
| Windows EXT-L3 | Deferred / NotRun。未提供の Plugin/Device 接続は NotApplicable | 提供する接続機能を対象に、OS API/実 ABI を経由する別の検証を行う。 |
| macOS/Linux | slice では Deferred / NotRun。OS-L1 は最終受入で Required | 対象 AudioLens SHA の Native Build/Link・独立 oracle を確認する。 |
| マージ後の統合 CI | slice では Deferred / NotRun | 対象 AudioLens `main` SHA の Daily Full CI または手動 Full CI を照合する。 |
| exact upstream `ci` / `consumer-verify` | target exact では未観測、NotRun/unknown | upstream の対象 SHA に対する証拠を別途確認する。 |
| Synvelis、cross-consumer tuple | Deferred / NotRun | `ruviform SHA + audio-lens SHA + synvelis SHA` の一致する証跡を別途確認する。 |
| 新 API/新能力の AL 側消費 | Deferred / NotApplicable | process outcome observability、real Input、virtual endpoint probe 等を必要な slice で設計する。 |
| Kani、性能・メモリ、長時間ベンチマーク | Deferred / NotRun | AL property suite を Kani 証明とみなさず、性能非回帰も別途検証する。 |

## 復帰手順

ローカル再現または採用後の切り戻しでは、リポジトリルートで旧 SHA に対して同じ lockfile-primary 手順を行い、vendor を再同期する。

```bash
node tools/update-ruviform-rev.mjs 8c1db4a30af5190730aa67efac5379e19ffd167b
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

25 sources と vendor `REV` が旧 SHA に戻ったこと、lock に無関係な差分がないことを確認する。原因が候補の回帰か実行環境かを切り分け、Required lane の失敗または未実行が残る場合は候補を採用しない。
