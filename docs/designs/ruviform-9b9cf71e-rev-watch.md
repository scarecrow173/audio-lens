---
id: "DESIGN-9b9cf71e127revwatch"
type: "design"
status: "approved"
title: "Ruviform 9b9cf71e 追従の依存境界"
created: "2026-12-05"
updated: "2026-12-05"
owners: []
relations:
  implements:
    - "docs/specs/ruviform-9b9cf71e-rev-watch.md"
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/designs/ruviform-b50dd296-rev-watch.md"
---

# Ruviform `9b9cf71e` 追従の依存境界

## 上流差分の概形

`b50dd296..9b9cf71e` は 1 commit、5 files（+393/−36）である。commit は `9b9cf71e6d848247399491ded86372d17445727c`（`test(audio): endian repacking oracle を追加 (#1184)`）で、parent は旧 pin `b50dd296acee936bb218fd7c4a3e4c708f4da951` である。

| 上流ファイル | 増減 | 分類 | AudioLens への影響 |
| --- | ---: | --- | --- |
| `crates/ruviform-audio-test/src/oracle.rs` | +74/−6 | test-only oracle の source | `pcm_assert_endian_repacking` を追加。既存 API は残る。AL lock 内だが dev-dependency 経由の試験利用に限る。 |
| `crates/ruviform-audio-test/tests/oracle.rs` | +248/−2 | upstream crate test | dependency として compile される AL 製品コードではない。 |
| `docs/designs/issue-1171-pcm-transfer-precision-oracle.md` | +19/−3 | docs | 実行経路への影響なし。 |
| `evidence/rf1171/pcm-transfer-precision-oracle/README.md` | +44/−22 | evidence | 実行経路への影響なし。 |
| `evidence/rf1171/pcm-transfer-precision-oracle/windows-x86_64-witness.txt` | +8/−3 | evidence | 実行経路への影響なし。 |

rf#1171 は open のまま残る。この slice は upstream main 追従であり、rf#1171 の close を待たない。rf#1171/evidence が consumer 接続の追跡先として `audio-lens#274` を示す点は参照情報であり、この slice の依存条件ではない。

## 依存境界

AudioLens lock の 25 package は `ruviform-audio`、`audio-analysis`、`audio-core`、`audio-plugin-bridge`、`audio-test`、`dsp`、`exec`、`graph`、`io-avi`、`io-file`、`io-symphonia`、`math`、`media-core`、`media-io`、`numeric`、`observability`、`plugin-core`、`plugin-host`、`rt`、`ui`、`ui-gpui`、`ui-test`、`ui-theme`、`video-core`、`viz` である。この range で crate source diff を持つのは `ruviform-audio-test` だけであり、残り 24 package に crate source diff はない。`ruviform-audio-device` は AudioLens の `Cargo.lock` と依存木に入らない。

`pcm_assert_endian_repacking` は source と observed の幅と endian を別々に受け取り、幅宣言が一致する場合だけ各 byte 列を宣言された endian で整数語へ decode して順序付きに比較する。正しい little-endian ↔ big-endian repacking を受理し、quiet bit、符号、payload、語順の変更を拒否する。API は additive で、test-only の `ruviform-audio-test` に置かれる。

`pcm_assert_transparent_transfer` は内部実装が `pcm_word_bytes`、`validate_pcm_byte_shape`、`compare_pcm_words` へ分割された。公開 signature、幅と endian を共有する前提、byte length と frame shape の検査、整数語の完全一致という契約は変わらない。`pcm_assert_eq`、`pcm_reference_block`、`PcmFixture`、`PcmScenario` に差分はない。

AudioLens の direct use は `crates/al-analysis/tests/rf628_oracle.rs` の既存 rf628 fixture/oracle に限られる。`crates/` と `ui/` で `pcm_assert_endian_repacking`、`pcm_assert_transparent_transfer`、`pcm_assert_f32_to_f64`、`pcm_assert_f64_to_f32` の direct use は 0 件だった。既存 direct use は `PcmFixture`、`PcmScenario`、`pcm_reference_block`、`pcm_assert_eq` である。`cargo tree --locked -i ruviform-audio-test` では `al-analysis` の dev-dependency としてだけ現れる。

## lockfile-primary の境界

manifest には引き続き Git source だけを書き、候補 SHA は `Cargo.lock` が保持する。`node tools/update-ruviform-rev.mjs 9b9cf71e...` で lock を再生成し、UI vendor は `mise run sync-ui-deps` で同期する。実測した `Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新だけであり、`Cargo.toml`、gpui source、無関係な依存 version、package 追加・削除に差分はない。

upstream `ui/` TypeScript source に差分はない。したがって vendor の内容は変わらず、gitignore 済み生成物の `REV` だけが候補 SHA へ同期される。

## upstream covering CI

target exact `9b9cf71e` では GitHub check runs が 0 件、commit status も `pending` で観測された。`gh run list --commit 9b9cf71e...` でも upstream `ci` / `daily-ci` / `consumer-verify` は観測されず、PR #1184 の branch checks も報告されていない。したがって upstream covering CI は NotRun/unknown とする。rf#1181 は upstream Full CI failure tracker として open だが、この slice の target exact 証拠ではない。

upstream evidence には endian-repacking oracle の実装コミットに対する Windows ローカル Pass と、追加前 oracle の 3OS 手動 Full CI が記録されている。これらは target exact `9b9cf71e` の upstream `ci` / `daily-ci` / `consumer-verify` Pass ではない。ancestor や別 SHA の成功を target exact の Pass に昇格しない。

## 復帰条件

compile/test の失敗が候補に起因し、AudioLens の編集範囲では直せない場合は、次の手順で旧 pin `b50dd296acee936bb218fd7c4a3e4c708f4da951` へ戻す。

```bash
node tools/update-ruviform-rev.mjs b50dd296acee936bb218fd7c4a3e4c708f4da951
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

復帰後も失敗が残る場合は実行環境または既存 main の問題として切り分ける。失敗が upstream の欠陥なら AudioLens に恒久 workaround を置かず、Ruviform Issue と残件へ記録する。
