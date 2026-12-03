---
id: "DESIGN-00d1aa2c127revwatch"
type: "design"
status: "approved"
title: "Ruviform 00d1aa2c 追従の依存境界"
created: "2026-12-03"
updated: "2026-12-03"
owners: []
relations:
  implements:
    - "docs/specs/ruviform-00d1aa2c-rev-watch.md"
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/designs/ruviform-a1dec6e1-rev-watch.md"
---

# Ruviform `00d1aa2c` 追従の依存境界

## 上流差分の概形

`a1dec6e1..00d1aa2c` は 20 commits、203 files（+44,709/−151）。大半は upstream の vendored CPAL、docs、evidence、rf1118 probe である。分類したファイル数は crate production source 11、crate test 9、crate manifest 1、upstream lock/manifest 各 1、docs 60、evidence 31、vendor 82、tools 5、workflow 2 である。

AudioLens lock の 25 package では、`ruviform-audio-plugin-bridge`（4 files）と `ruviform-plugin-host`（8 files）に production source 差分がある。`ruviform-audio-test`（4 files）は manifest/test のみで `src` に差分はない。残り 22 package に差分はない。`ruviform-audio-device` の timestamp 修正はこの range に含まれるが、その package は AudioLens lock へ入らない。

## 依存境界

AudioLens の direct use は、`al-analysis` の RF628 test が `ruviform-audio-test` の `PcmFixture`、`PcmScenario`、`pcm_reference_block` を使う箇所だけである。`ruviform-plugin-host` と `ruviform-audio-plugin-bridge` は `ruviform-audio-test` 経由の推移依存であり、AudioLens production code から plugin host/bridge API を呼ばない。`ruviform-audio-device`、rf1118 driver/probe、SysVAD comparison lane は AudioLens の解析経路に入らない。

この境界から、L1 endpoint detach receipt と delivery budget oracle は推移依存の compile 非回帰として扱う。callback timestamp contract は lock 外の upstream device 修正として扱い、AudioLens の PCM oracle へ直接適用しない。vendor CPAL と SysVAD 比較 lane も upstream 検証基盤の差分であり、AudioLens lock に `cpal` を新規混入させない。

## 主要差分の採否

| 差分 | 判定 | 理由 |
| --- | --- | --- |
| `629e26a3` endpoint detach receipt | 採用（推移依存 compile のみ） | `EndpointDetachToken` と bounded receipt ledger は additive で、既存 process contract を破壊しない。AudioLens に direct use はない。 |
| `bc31a492` delivery budget oracle | 採用（test 基盤） | oracle と fixture の追加であり、production scheduling の保証変更ではない。`l1-test-worker --block-service-ms` は test-only の制御注入。 |
| rf1118 position/scheduling probes | 採用（影響なし） | upstream の device/test 診断であり、AudioLens lock 外または test 専用。 |
| `68d89b6a` / `e207e245` output/input timestamp fix | 採用（lock 外） | backend invocation instant と media timing を分ける upstream 修正。対象 crate は AudioLens lock に入らず、製品解析経路の意味論を変えない。 |
| SysVAD comparison lane と vendored CPAL | 採用（AudioLens lock 外） | upstream の diagnostic lane とそれに必要な vendor/patch。AudioLens lock diff には CPAL 追加がない。 |
| docs/evidence/index 更新 | 採用（実行経路への影響なし） | 文書と検証記録であり、production semantics を変えない。 |

この range には `Plugin::buses` の契約変更、wire v5→v9、`Input`/`CommandParams`、IME/native surface、gpui source switch は含まれない。これらは前回までに取り込み済みの差分であり、今回の評価対象として再分類しない。

## lockfile-primary の境界

manifest には引き続き Git source だけを書き、候補 SHA は `Cargo.lock` が保持する。`node tools/update-ruviform-rev.mjs 00d1aa2c...` で lock を再生成し、UI vendor は `mise run sync-ui-deps` で同期する。実測した `Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新だけであり、`Cargo.toml`、gpui source、無関係な依存 version に差分はない。

## 復帰条件

compile/test の失敗が候補に起因し、AudioLens の編集範囲では直せない場合は、次の手順で旧 pin `a1dec6e1bcc9a30afa3c9137d803f598b9cf41db` へ戻す。

```bash
node tools/update-ruviform-rev.mjs a1dec6e1bcc9a30afa3c9137d803f598b9cf41db
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

復帰後も失敗が残る場合は実行環境または既存 main の問題として切り分ける。失敗が upstream の欠陥なら AudioLens に恒久 workaround を置かず、Ruviform Issue と残件へ記録する。
