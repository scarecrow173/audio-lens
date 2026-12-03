---
id: "DESIGN-15a2d0ca127revwatch"
type: "design"
status: "approved"
title: "Ruviform 15a2d0ca 追従の依存境界"
created: "2026-12-04"
updated: "2026-12-04"
owners: []
relations:
  implements:
    - "docs/specs/ruviform-15a2d0ca-rev-watch.md"
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/designs/ruviform-00d1aa2c-rev-watch.md"
---

# Ruviform `15a2d0ca` 追従の依存境界

## 上流差分の概形

`00d1aa2c..15a2d0ca` は 4 commits、20 files（+905/−24）。分類したファイル数は docs 13、evidence 6、tools 1 である。crate production source、crate test、crate manifest、upstream lock/manifest、workflow、vendor の差分は 0 件である。

コミット件名には `fix(audio)` を含むが、実差分は rf1118 upstream SysVAD comparison の診断 tooling とその記録に限定される。`crates/` 配下の production code は変わらない。したがって、AudioLens lock の 25 package には API 契約、wire format、feature、production semantics の差分がない。

| 上流コミット | 分類 | AudioLens への影響 |
| --- | --- | --- |
| `29ee7958` | upstream SysVAD endpoint selection を endpoint contract ベースへ修正する診断 lane の変更。PowerShell script、docs、evidence。 | 採用。製品解析経路外の upstream diagnostic tooling。AL が消費する crate source は無差分。 |
| `9a965005` | endpoint contract の topology backlink 誤判定を修正する診断 lane の変更。PowerShell script、docs、evidence。 | 採用。製品解析経路外の upstream diagnostic tooling。AL が消費する crate source は無差分。 |
| `42e8310e` | rf1118 closeout evidence の再評価。docs/evidence のみ。 | 採用。実行経路への影響なし。 |
| `15a2d0ca` | rf1118 closeout reassessment の docs index 同期。 | 採用。実行経路への影響なし。 |

## 依存境界

AudioLens は `ruviform-numeric`、`ruviform-audio-analysis`、`ruviform-viz`、`ruviform-ui`、`ruviform-ui-gpui`、`ruviform-audio-test` などを直接利用する。しかし今回の range では、それらを含む lock 内 25 package の crate source に差分がない。このため direct/transitive の区別は依存境界の確認に留まり、挙動変更の採否判断は発生しない。

`crates/` と `ui/` では、`CommandParams`、`CommandParam`、`submit_input`、`InputSpec`、`OutOfProcessPluginHost`、`EndpointDetachToken`、`Plugin::buses` の direct use は 0 件である。`ruviform-plugin-host` と `ruviform-audio-plugin-bridge` は `ruviform-audio-test` 経由の推移依存であり、AudioLens production code から plugin host/bridge API を呼ばない。今回の range はこれらの crate source も変更しない。

`ruviform-audio-device`、rf1118 driver/probe、upstream SysVAD comparison lane は AudioLens の解析経路に入らない。今回の tooling 差分は upstream の Windows driver diagnostic lane を修正するものであり、AudioLens の PCM oracle、CLI、GUI、Export、Job/Dataset の意味論へ直接作用しない。

## 前回までに取り込み済みの差分

gpui registry から fork source への切替、`Plugin::buses` の契約変更、wire version bump、`Input`/`CommandParams`、IME/native surface、`ruviform-audio` capture 修正は、現行 pin `00d1aa2c` までの range で取り込み済みである。今回の `00d1aa2c..15a2d0ca` には含まれない。このため、これらを今回の採否対象として再判定せず、NotApplicable として扱う。direct use がないことの確認は依存境界の記録に留める。

## lockfile-primary の境界

manifest には引き続き Git source だけを書き、候補 SHA は `Cargo.lock` が保持する。`node tools/update-ruviform-rev.mjs 15a2d0ca...` で lock を再生成し、UI vendor は `mise run sync-ui-deps` で同期する。実測した `Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新だけであり、`Cargo.toml`、gpui source、無関係な依存 version に差分はない。gpui は前 slice から `scarecrow173/gpui` tag `v0.2.2-rf2` を使う。

## 復帰条件

compile/test の失敗が候補に起因し、AudioLens の編集範囲では直せない場合は、次の手順で旧 pin `00d1aa2c4f2b68f545fa8e0898a51d238964b1ef` へ戻す。

```bash
node tools/update-ruviform-rev.mjs 00d1aa2c4f2b68f545fa8e0898a51d238964b1ef
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

復帰後も失敗が残る場合は実行環境または既存 main の問題として切り分ける。失敗が upstream の欠陥なら AudioLens に恒久 workaround を置かず、Ruviform Issue と残件へ記録する。
