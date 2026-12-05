---
id: "DESIGN-al127-3fcdc3ed-pin"
type: "design"
status: "approved"
title: "Ruviform 3fcdc3ed pin 追従の依存境界"
created: "2026-12-06"
updated: "2026-12-06"
owners: []
relations:
  implements:
    - "docs/specs/al127-ruviform-pin-3fcdc3ed.md"
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/designs/ruviform-8ed7cd7d-rev-watch.md"
---

# Ruviform `3fcdc3ed` pin 追従の依存境界

## 上流差分の概形

`8ed7cd7d..3fcdc3ed` は実測で線形 8 commits、94 files（+3978/−7992）である。merge commit は 0 件である。`crates/` 配下、upstream `Cargo.lock`、upstream root `Cargo.toml`、crate manifest、AudioLens が vendor する `ui/core`、`ui/components`、`ui/binding`、`ui/viz` の diff はいずれも 0 files である。

| upstream commit | 主な内容 | 分類 | AudioLens への影響 |
| --- | --- | --- | --- |
| `46d2d1a6` | Synvelis OBS non-interference oracle を upstream consumer-verify の canonical wiring へ接続する | upstream consumer-verify workflow/contract test/docs/evidence | AudioLens の local lane と依存 crate は変わらない。upstream workflow の証拠を AudioLens の Pass へ転用しない。 |
| `4ae20a36` / `ba59dbee` | rf#1171 非有限 PCM policy seam ADR と ADR index を追加する | upstream docs/ADR/evidence | crate source 差分なし。AudioLens 側 oracle 消費移行は後続 slice。 |
| `16844674` | legacy `ui/browser-test` と `ui/showcase` を物理撤去し、upstream CI/mise 契約と rf465 台帳を更新する | legacy UI removal、upstream CI/mise/docs/evidence | AudioLens vendor 対象は `ui/core`/`ui/components`/`ui/binding`/`ui/viz` であり、これらの diff は 0 files。撤去対象は vendor 対象外なので AudioLens UI 機能退行とみなさない。 |
| `543dced7` | rf#1191 device-loss eject invalidation path を評価する driver/harness 変更 | driver/harness measurement surface、upstream probe workflow/docs/evidence | pinned checkout には含まれるが、AudioLens は driver/harness を provision しない。consumer provisioning benefit、device-loss recovery 完了、EXT-L3 Pass とは記録しない。 |
| `6b73dd3f` | rf#251 closeout evidence を最新 classification へ更新する | upstream closeout docs/evidence | rev-watch の追従材料。AudioLens 検証 Pass ではない。 |
| `b4086fa1` / `3fcdc3ed` | rf#1118 closeout 再評価 3 の監査証跡と docs index を追加する | upstream closeout docs/evidence/index | rev-watch の追従材料。AudioLens 検証 Pass ではない。 |

## crate source と依存木の境界

この range では upstream `crates/` に diff がない。したがって AudioLens が依存する ruviform crate の production source、test-support source、public API、feature、dependency には upstream 差分が入らない。upstream `Cargo.lock` と manifest にも diff がないため、推移依存 version drift も入らない。

AudioLens の direct use は引き続き `crates/al-analysis/tests/rf628_oracle.rs` の rf628 deterministic PCM fixture/oracle に限られる。`cargo tree --locked -i ruviform-audio-test` では `al-analysis` の dev-dependency としてだけ現れる。`ruviform-io-wav` と `ruviform-audio-device` は AudioLens lock に入らない。`crates/al-analysis/tests/rf628_oracle.rs` の変更は不要と判断する。compile/test 非回帰のための最小限の test-only 適合が必要になった場合だけ編集し、oracle 判定を弱めない。

## rf#1191 driver/harness の境界

`543dced7` は `drivers/rvf-virtual-audio/common.cpp`、`tools/testsigned-driver/TestDevice.ps1`、`tools/virtual-audio-driver/Invoke-FaultCases.ps1`、upstream probe workflow、rf#1191 evidence を変更する。driver 側では root-enumerated software endpoint に `Removable` と `SurpriseRemovalOK` を返す。test harness 側では `CM_Request_Device_Eject` を precheck として評価し、veto/failure 時に従来の remove/recreate stimulus へ fallback する。

AudioLens の `mise.toml`、`tools/`、`.github/` には `virtual-audio`、`testsigned`、`TestDevice`、`Invoke-FaultCases`、`Invoke-XrunCases`、device-loss harness の provision 経路がない。したがって、この差分は pinned checkout の内容変化として記録するが、AudioLens の機能検証・driver install・virtual endpoint provisioning・EXT-L3 の証拠にしない。Synvelis や upstream の provisioned runner 結果を AudioLens の Pass に転用しない。

## legacy UI removal の境界

`16844674` が撤去する `ui/browser-test` と `ui/showcase` は AudioLens の vendor 対象ではない。AudioLens の vendor 同期正本は `tools/sync-ruviform-ui.mjs` の `PACKAGES = ["ui/core", "ui/components", "ui/binding", "ui/viz"]` である。これら 4 件の upstream diff は 0 files なので、vendor 内容の実質差分はなく、`REV` だけが候補 SHA へ同期される。legacy removal は al#189 棚卸しの参照材料として記録できるが、この slice の AudioLens UI 機能変更ではない。

## lockfile-primary の境界

manifest には引き続き Git source だけを書き、候補 SHA は `Cargo.lock` が保持する。`node tools/update-ruviform-rev.mjs 3fcdc3ed...` で lock を再生成し、UI vendor は `mise run sync-ui-deps` で同期する。実測した `Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新だけであり、`Cargo.toml`、gpui source、無関係な依存 version、package 追加・削除に差分はない。

## 復帰条件

compile/test の失敗が候補に起因し、AudioLens の編集範囲では直せない場合は、次の手順で旧 pin `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677` へ戻す。

```bash
node tools/update-ruviform-rev.mjs 8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

復帰後も失敗が残る場合は実行環境または既存 main の問題として切り分ける。失敗が upstream の欠陥なら AudioLens に恒久 workaround を置かず、Ruviform Issue と残件へ記録する。
