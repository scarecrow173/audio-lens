---
id: "DESIGN-b50dd296127revwatch"
type: "design"
status: "approved"
title: "Ruviform b50dd296 追従の依存境界"
created: "2026-12-04"
updated: "2026-12-04"
owners: []
relations:
  implements:
    - "docs/specs/ruviform-b50dd296-rev-watch.md"
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/designs/ruviform-15a2d0ca-rev-watch.md"
---

# Ruviform `b50dd296` 追従の依存境界

## 上流差分の概形

`15a2d0ca..b50dd296` は 17 commits、167 files（+34964/−195）。分類したファイル数は evidence 118、docs 22、tools 10、drivers 8、crates 7、workflow 2 である。crate の差分は `ruviform-audio-device` に 3 files、`ruviform-audio-test` に 4 files だけである。crate manifest、upstream lock、upstream `ui/` TypeScript source の差分はない。

件数は大きいが、大半は rf1118 virtual audio driver の device loss/removal 観測、rf1171 PCM oracle、rf1034/rf1118 closeout、rf762 hosted BLOOP probe の記録である。AudioLens lock の 25 package のうち、source diff を持つのは `ruviform-audio-test` だけである。`ruviform-audio-device` は AudioLens の `Cargo.lock` と依存木に入らない。

| 上流コミット | 分類 | AudioLens への影響 |
| --- | --- | --- |
| `f9be4e9c` | rf1034 closeout evidence の再評価。docs/evidence。 | 採用。実行経路への影響なし。 |
| `39671e87` | rf1034 reassessment の docs index 同期。 | 採用。実行経路への影響なし。 |
| `c259c65b` | rf1034 final CI confirmation の記録。evidence。 | 採用。実行経路への影響なし。 |
| `8f955b6e` | upstream SysVAD の Native WASAPI 比較 lane。workflow、`ruviform-audio-test` の test file、tools、docs/evidence。 | 採用。upstream diagnostic lane と crate test の変更。AL が dependency として compile する `src/` は変わらない。 |
| `f00be6fa` | xrun/device loss の注入・観測。`ruviform-audio-device` source、tools、evidence。 | 採用。`ruviform-audio-device` は AL lock 外。opt-in diagnostic を製品精度証拠へ転用しない。 |
| `337b9a17` | device loss の endpoint 状態と HRESULT 記録。`ruviform-audio-device` source/test、tools、evidence。 | 採用。AL lock 外の upstream device backend 観測。 |
| `334c1b0d` | device interface と PortCls remove の相関。tools/evidence。 | 採用。AL 依存木外の diagnostic tooling。 |
| `ced89e58` | virtual driver remove と `STATUS_DEVICE_BUSY` の相関。driver、tools、evidence。 | 採用。Windows driver source は AL Rust 依存木外。 |
| `0d798bd7` | PCM transparent transfer と precision conversion の独立 oracle。`ruviform-audio-test` source/test、docs/evidence。 | 採用候補の本体。AL lock 内だが既存 API へ additive。compile/test で非回帰を確認する。 |
| `53f3cb52` | native/fault probe 後の rf1118 closeout 再評価。docs/evidence。 | 採用。実行経路への影響なし。 |
| `0883ab1d` | driver adapter lifetime attribution observability。workflow、driver、evidence。 | 採用。AL 依存木外の driver diagnostic。 |
| `1895352e` | device recreation の責務境界と次実装 slice の設計。docs/evidence。 | 採用。実行経路への影響なし。 |
| `d9e1f896` | removal 完了証拠を待って device を再作成する upstream lane。workflow、tools、evidence。 | 採用。AL 依存木外の diagnostic lane。 |
| `7dce4ae1` | removal wait strong evidence validation の記録。tools/evidence。 | 採用。AL 依存木外の記録と tooling。 |
| `e07d59ef` | removal quiescence contract の再設計。docs/evidence。 | 採用。実行経路への影響なし。 |
| `f8d6d7e5` | removal quiescence gate を lifecycle evidence で fail-closed 化。tools/evidence。 | 採用。AL 依存木外の upstream gate。 |
| `b50dd296` | hosted BLOOP probe evidence の保存。docs/evidence。 | 採用。実行経路への影響なし。 |

## 依存境界

AudioLens lock の 25 package は `ruviform-audio`、`audio-analysis`、`audio-core`、`audio-plugin-bridge`、`audio-test`、`dsp`、`exec`、`graph`、`io-avi`、`io-file`、`io-symphonia`、`math`、`media-core`、`media-io`、`numeric`、`observability`、`plugin-core`、`plugin-host`、`rt`、`ui`、`ui-gpui`、`ui-test`、`ui-theme`、`video-core`、`viz` である。この range で `ruviform-audio-test` 以外の 24 package に crate source diff はない。

`ruviform-audio-test` の `src/pcm.rs` には `PCM_WITNESS_F32` と `PCM_WITNESS_F64` が追加された。`src/oracle.rs` には `PcmWordWidth`、`PcmByteOrder`、`pcm_assert_transparent_transfer`、`pcm_assert_f32_to_f64`、`pcm_assert_f64_to_f32` が追加された。既存の `PcmFixture`、`PcmScenario`、`pcm_reference_block`、`pcm_assert_eq` の実装差分はなく、AudioLens が使う rf628 oracle API は変わらない。upstream の `tests/oracle.rs` は crate 自体の検証であり、dependency として compile される AudioLens の製品コードではない。

`ruviform-audio-device` の変更は Windows real-device feature 下の opt-in fault trace と WASAPI capture 観測を含む。AudioLens の `Cargo.lock` に `ruviform-audio-device` はなく、`cargo tree` にも現れない。このため、device loss、xrun、PortCls、virtual driver removal の差分は dependency tree 外として分類する。これらは upstream EXT-L3 診断の精度を上げるが、AudioLens の OS-L1 headless oracle の Pass へ転用しない。

`ruviform-plugin-host` と `ruviform-audio-plugin-bridge` は引き続き `ruviform-audio-test` 経由の推移依存である。AudioLens production code から plugin host/bridge API を呼ばない。`crates/` と `ui/` で `CommandParams`、`CommandParam`、`submit_input`、`InputSpec`、`OutOfProcessPluginHost`、`EndpointDetachToken`、`Plugin::buses` を検索したが direct use は 0 件だった。

## 前回までに取り込み済みの差分

gpui registry から fork source への切替、`Plugin::buses` の契約変更、wire version bump、`Input`/`CommandParams`、IME/native surface、`ruviform-audio` capture 修正は、現行 pin `15a2d0ca` までの range で取り込み済みである。今回の `15a2d0ca..b50dd296` には含まれない。このため、これらを今回の採否対象として再判定せず、NotApplicable として扱う。

## lockfile-primary の境界

manifest には引き続き Git source だけを書き、候補 SHA は `Cargo.lock` が保持する。`node tools/update-ruviform-rev.mjs b50dd296...` で lock を再生成し、UI vendor は `mise run sync-ui-deps` で同期する。実測した `Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新だけであり、`Cargo.toml`、gpui source、無関係な依存 version、package 追加・削除に差分はない。gpui は前 slice から `scarecrow173/gpui` tag `v0.2.2-rf2`（peeled `b3144f286b942fbb5f478da73db13a826cef054a`）を使う。

upstream `ui/` TypeScript source に差分はない。したがって vendor の内容は変わらず、gitignore 済み生成物の `REV` だけが候補 SHA へ同期される。

## upstream covering CI

target exact `b50dd296` では `ci-issue-tracker-reconcile` run `47349103142` のみが観測され、upstream `ci` / `daily-ci` / `consumer-verify` は未観測である。直近 ancestor `f8d6d7e5` では `ci` run `47318050683` と `daily-ci` run `47317987734` が success だった。`f8d6d7e5..b50dd296` は docs/evidence のみで production code 差分はないが、この ancestor 成功を target exact の Pass に昇格しない。

## 復帰条件

compile/test の失敗が候補に起因し、AudioLens の編集範囲では直せない場合は、次の手順で旧 pin `15a2d0ca618cfb6d5f28aea81c753982590a8a1d` へ戻す。

```bash
node tools/update-ruviform-rev.mjs 15a2d0ca618cfb6d5f28aea81c753982590a8a1d
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

復帰後も失敗が残る場合は実行環境または既存 main の問題として切り分ける。失敗が upstream の欠陥なら AudioLens に恒久 workaround を置かず、Ruviform Issue と残件へ記録する。
