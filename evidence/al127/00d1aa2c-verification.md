# AL #127: Ruviform `00d1aa2c` の Windows headless 検証

## 対象と環境

- 2026-12-03、Windows `10.0.26300`、`x86_64-pc-windows-msvc`。mise `2026.11.2`、rustc/cargo `1.99.1`、Node `26.12.1`、npm `11.20.0`、prek `0.5.7`。
- AudioLens base: `80e762724322f3d41969290650ba6df9de57830f`。pin 更新 commit は `fb220710da92864a4ad005ffa7b9197389fdd5ea`。
- Ruviform: `a1dec6e1bcc9a30afa3c9137d803f598b9cf41db` → `00d1aa2c4f2b68f545fa8e0898a51d238964b1ef`。`Cargo.lock` resolved SHA も `00d1aa2c4f2b68f545fa8e0898a51d238964b1ef`。
- [設計](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/designs/ruviform-00d1aa2c-rev-watch.md)・[仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/ruviform-00d1aa2c-rev-watch.md)・[検証仕様](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/ruviform-00d1aa2c-rev-watch.md)

## upstream drift

作業開始時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は固定候補 `00d1aa2c` と一致した。検証中に upstream main は `29ee79587b4c80327e7a6532722a7a519a976c52`（`fix(audio): upstream SysVAD endpoint selection を endpoint contract ベースに修正 (#1160)`）へ進行した。

GitHub compare では `00d1aa2c..29ee7958` が 1 commit / 10 files、ahead 1 / behind 0 であり、対象は docs/evidence と `tools/virtual-audio-driver/Invoke-UpstreamSysVadComparison.ps1` である。crate production source は含まないが、この commit は本 slice で検証していない。Coordinator の固定候補運用に従い、drift を採用候補へ昇格せず `00d1aa2c` を維持する。

## 上流差分と AudioLens の利用範囲

`a1dec6e1..00d1aa2c` は 20 commits、203 files（+44,709/−151）。分類したファイル数は crate production source 11、crate test 9、crate manifest 1、upstream lock/manifest 各 1、docs 60、evidence 31、vendor 82、tools 5、workflow 2。大半は upstream が rf1118 diagnostics のために追加した vendored CPAL である。

| 上流コミット | 分類 | AudioLens への影響 |
| --- | --- | --- |
| `629e26a3` | L1 endpoint detach receipt。`EndpointDetachToken`、receipt、bounded ledger、bridge control token。 | additive。AudioLens direct use なし。推移依存 compile のみ。 |
| `bc31a492` | L1 delivery budget oracle、service-time injection、probe fixture。 | test 基盤。production scheduling 保証の変更ではない。 |
| `829eeded` | native scheduling oracle probe。 | upstream test。 |
| `00df0933` | CPAL raw callback probe。 | upstream test/vendor CPAL。AL lock へ CPAL は混入しない。 |
| `8a9aa694` | output adapter chunk attribution test。 | upstream test。 |
| `68d89b6a` | output callback timestamp 修正。callback instant は backend invocation、playback/capture は media timing。 | `ruviform-audio-device` は AL lock 外。 |
| `e205df66` | rf1118 docs index 同期。 | 実行経路への変更なし。 |
| `22784ac0` | rf1118 probe closeout evaluation。 | docs/evidence。 |
| `cb5d2c60` | docs index 同期。 | 実行経路への変更なし。 |
| `f3885ff1` | input adapter chunk attribution test。 | upstream test。 |
| `60f4717d` | docs index 同期。 | 実行経路への変更なし。 |
| `e207e245` | input callback timestamp 修正。 | `ruviform-audio-device` は AL lock 外。 |
| `98590aa8` | docs index 同期。 | 実行経路への変更なし。 |
| `037ecff7` | input live-attribution oracle と evidence。 | upstream test/evidence。 |
| `7937f696` | docs index 同期。 | 実行経路への変更なし。 |
| `24ae72be` | rf1118 evidence 更新。 | 実行経路への変更なし。 |
| `f9985c4c` | upstream SysVAD comparison lane。 | diagnostic lane。AL 製品解析経路外。 |
| `8cf9fee0` | SysVAD build の MSBuild host 修正。 | upstream tooling。 |
| `1b6a03da` | SysVAD signtool arch 修正。 | upstream tooling。 |
| `00d1aa2c` | rf1118 upstream SysVAD comparison docs index 同期。 | 実行経路への変更なし。 |

AudioLens lock の 25 package では、`ruviform-audio-plugin-bridge`（4 files）と `ruviform-plugin-host`（8 files）に production source 差分がある。`ruviform-audio-test`（4 files）は manifest/test のみで `src` に差分はない。残り 22 package に差分はない。依存 chain は `ruviform-plugin-host -> ruviform-audio-plugin-bridge -> ruviform-audio-test -> al-analysis -> al-service -> al-cli/al-gui` で、plugin host/bridge は dev-dependency 経由の transitive compile surface である。

`crates/` と `ui/` で `ruviform_audio_device`、`ruviform_plugin_host`、`ruviform_audio_plugin_bridge`、`EndpointDetach`、`ProcessOutcome`、timestamp contract 関連識別子を検索したが direct use は 0 件だった。`ruviform-audio-test` の direct use は `crates/al-analysis/tests/rf628_oracle.rs` の deterministic PCM fixture/oracle（`PcmFixture`、`PcmScenario`、`pcm_reference_block`）だけである。

## Pin と vendor

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 0 | 開始時は `00d1aa2c...`。最終確認では drift 節の SHA。 |
| `node tools/update-ruviform-rev.mjs 00d1aa2c4f2b68f545fa8e0898a51d238964b1ef` | 0 | 25 packages を候補 SHA へ更新。 |
| `mise run sync-ui-deps` | 0 | `ui/vendor/ruviform/REV` が候補 SHA に一致。vendor は gitignore 対象。 |
| `mise exec -- cargo fetch --locked` | 0 | locked fetch 成立。 |
| `mise run check-ruviform-lock` | 0 | 25 packages、単一 SHA。 |
| `mise run check-ruviform-rev` | 0 | lockfile-primary、`REV match`。 |
| `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | vendor が存在し、lock SHA に一致。 |

`Cargo.toml` 差分はない。PR 対象 diff の `Cargo.lock` は 25 個の ruviform source fragment の SHA 更新だけであり、package 追加・削除や無関係な version/source bump はない。gpui は前 slice から `scarecrow173/gpui` tag `v0.2.2-rf2`（peeled `b3144f286b942fbb5f478da73db13a826cef054a`）であり、今回の diff ではない。

## Windows headless の実行結果

| コマンド | exit | 観測結果 |
| --- | ---: | --- |
| `mise run setup-ui` | 0 | npm devDependencies を lock から復元。 |
| `mise run verify-toolchain` | 0 | Rust toolchain を確認。 |
| `mise run fmt` | 0 | 整形差分なし。 |
| `mise run check al-analysis` / `mise run test al-analysis` | 0 / 0 | 151 pass / 0 fail / 0 ignored。RF628 oracle（f64、長尺、gap/NaN/Validity）、PTS/provenance を含む。 |
| `mise run check al-service` / `mise run test al-service` | 0 / 0 | 11 pass / 0 fail / 0 ignored。Dataset query、cancel/resume、export。 |
| `mise run check al-cli` / `mise run test al-cli` | 0 / 0 | 50 pass / 0 fail / 0 ignored。CLI・制御 CLI・OBS・Export。 |
| `mise run check-cli-headless` | 0 | CLI 依存木に禁止 GUI/GPU/WebView framework なし。 |
| `mise run check al-gui` / `mise run lint al-gui` / `mise run test al-gui` | 0 / 0 / 0 | 100 pass / 0 fail / 0 ignored。 |
| `mise run check-ui` / `mise run test-ui` | 0 / 0 | vendor 照合・型検査、113 pass（36 suites、fail 0・skip 0）。 |
| `mise run check-ui-gpui` / `mise run lint-ui-gpui` / `mise run test-ui-gpui` | 0 / 0 / 0 | 118 pass / 0 fail / 0 ignored。Fake/GPUI parity と scenario を含む。 |
| `mise run build-ui-gpui` | 0 | gpui fork 経由の `al-desktop` Native Build/Link。 |
| `mise run test-ui-gpui-real-headless` | 0 | fail-closed blocked-probe。10 lines（run + 9 cases）の `repo.sha` は pin commit と一致し、9 cases は `not_run` / `environment_blocked` / `real_window_session=not_started`。実 Window Pass は主張しない。lease 外 tracked JSONL は検査後に復元した。 |
| `mise run test-formal` | 0 | 14 pass / 0 fail / 0 ignored。WAV/MP4/AVI property test。Kani 証明ではない。 |
| `mise run test al-cli --test obs_noninterference` | 0 | 2 pass / 0 fail / 0 ignored。 |
| `mise exec -- prek run --all-files` | 0 | 実行時点の追跡ファイルの hook 検査。 |

GPUI Build/Link では既存の `proc-macro-error2 v2.0.1` 将来互換性警告が出た。この依存は今回追加・更新されたものではない。mbx の cache mapping warning は managed target/cache の警告であり、検証失敗ではない。

必要な Windows headless lane が通過したため、この slice では `00d1aa2c` を採用する。これは最終製品受入ではない。統合 CI は merge 後の対象 AudioLens SHA で別途判定する。

## upstream CI / consumer-verify

2026-12-03T15:05:44Z の再クエリで、target exact `00d1aa2c` の GitHub Actions run は未観測だった。exact target の upstream `ci` / `consumer-verify` は NotRun/unknown とする。ancestor や別 SHA の成功を exact Pass に昇格しない。

参考証拠として、production-equivalent な直近 ancestor `f9985c4c` では upstream `ci` run `47067357308` が success、`consumer-verify` run `47084911327` が success だった。`f9985c4c..00d1aa2c` の crate production source 差分はないが、これは target exact の CI Pass ではない。consumer artifact の AudioLens laneは status pass（pass 18 / skipped 1 / not_run 1 / unsupported 2）で、`audiolens-gui-consumer-side` not_run、real window と macOS unsupported を含む。Synvelis lane も status pass だが not_run/unsupported を含む。

## NotRun と判定範囲

| 検証 | 要求状態と結果 | 残る作業 |
| --- | --- | --- |
| Windows GUI-L2 | slice では Deferred / NotRun。提供する GUI の最終受入では Required | 実 Window の入力、focus、描画、IME/DPI を interactive Windows で判定する。 |
| Windows EXT-L3 | Deferred / NotRun。未提供の Plugin/Device 接続は NotApplicable | 提供する接続機能を対象に OS API/実 ABI で検証する。 |
| macOS/Linux | slice では Deferred / NotRun。OS-L1 は最終受入で Required | 対象 AudioLens SHA の Native Build/Link・独立 oracle を確認する。 |
| merge 後の統合 CI | slice では Deferred / NotRun | 対象 AudioLens `main` SHA の Daily Full CI または手動 Full CI を照合する。 |
| exact upstream `ci` / `consumer-verify` | target exact では未観測、NotRun/unknown | upstream target exact の証拠を確認する。 |
| Synvelis、cross-consumer tuple | Deferred / NotRun | `ruviform SHA + audio-lens SHA + synvelis SHA` の一致 tuple を確認する。 |
| 新 API/新能力の AL 側消費 | Deferred / NotApplicable | detach receipt、delivery budget、rf1118 probe が必要になった時点で設計する。 |
| Kani、性能・メモリ、長時間ベンチマーク | Deferred / NotRun | property suite を Kani 証明とみなさず、性能非回帰を別途検証する。 |

## 復帰手順

```bash
node tools/update-ruviform-rev.mjs a1dec6e1bcc9a30afa3c9137d803f598b9cf41db
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

25 sources と vendor `REV` が旧 SHA に戻ったこと、lock に無関係な差分がないことを確認する。Required lane の失敗または未実行が残る場合は候補を採用しない。
