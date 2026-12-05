---
id: "DESIGN-cdabcbfd127revwatch"
type: "design"
status: "approved"
title: "Ruviform cdabcbfd 追従の依存境界"
created: "2026-12-05"
updated: "2026-12-05"
owners: []
relations:
  implements:
    - "docs/specs/ruviform-cdabcbfd-rev-watch.md"
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/designs/ruviform-9b9cf71e-rev-watch.md"
---

# Ruviform `cdabcbfd` 追従の依存境界

## 上流差分の概形

`9b9cf71e..cdabcbfd` は 5 commits、50 files（+10890/−251）である。crate source diff は `crates/ruviform-audio-test` の 2 fileだけで、production crate の source、manifest、workflow、`ui/` TypeScript source に差分はない。

| upstream commit | 主な内容 | 分類 | AudioLens への影響 |
| --- | --- | --- | --- |
| `a7d36141f349ea7c1634c6718cf6aaef61a9dfb3` | rf251 virtual endpoint evidence の更新 | docs/evidence | 実行経路への影響なし。 |
| `f6e2358054221dea1310fd565b0c72d0538df2b3` | rf1118 removal positive path harness evidence、ruviform 内部 `tools/virtual-audio-driver/` の PowerShell lane | test tooling/docs/evidence | AudioLens はこの tool を使わない。`ruviform-audio-device` は lock と依存木に入らない。 |
| `efe77dccc9883abf79e782b6d15137d39c515ebd` | rf465 legacy webview removal ledger の更新 | docs/evidence | 実行経路への影響なし。 |
| `c808eff270781cdf334e7fbe95a2f6e35faf613d` | rf#1171 float → integer PCM conversion oracle、witness、upstream test の追加 | additive test-only oracle | AudioLens lock 内の `ruviform-audio-test` に入るが、dev-dependency 経由の試験利用に限る。 |
| `cdabcbfd6316a840172f82b4421d6f1b91cea7b9` | rf1118 文書の docs index 同期 | upstream docs index | 実行経路への影響なし。 |

## rf#1171 系 oracle の境界

`crates/ruviform-audio-test/src/oracle.rs` は +266/−0、`src/pcm.rs` は +59/−0、`tests/oracle.rs` は +466/−3 である。`tests/oracle.rs` の削除は import 群の書き換えに伴うもので、既存 test の削除や緩和ではない。

追加された公開面は次のとおりである。

- `PCM_FLOAT_TO_INTEGER_POLICY`: 固定変換 policy の witness 識別子。caller-selectable policy API ではない。
- `PcmIntegerFormat`: `U8`、`S16`、`S24`、`S32` の整数コード幅と符号を表す `#[non_exhaustive]` enum。`S24` は packed 3-byte wire encoding ではなく数値範囲である。
- `pcm_assert_f32_to_integer` / `pcm_assert_f64_to_integer`: binary32/binary64 の bit word、frame-major interleave、観測整数コード、対象 format を照合する test-only oracle。
- `PCM_FLOAT_TO_INT_WITNESS_F32` / `PCM_FLOAT_TO_INT_WITNESS_F64`: NaN payload、符号付きゼロ、subnormal、丸め境界、full scale、有限 overflow、±Inf、通常の有限値を含む 22 語の witness。

固定 policy は NaN を零振幅コードへ写像し、±Inf と範囲外を full scale へ飽和させ、有限値を target scale へ変換して丸め、clip する。S16/S24/S32 は half-away-from-zero、U8 は WAV ADR の最終コード `(x+1)*128` を丸める。独立参照は IEEE フィールドを整数として decode し、native の浮動小数点 conversion を参照実装に使わない。

この差分は additive である。`pcm_assert_eq`、`pcm_reference_block`、`PcmCompare`、`PcmFixture`、`PcmPattern`、`PcmScenario`、`PcmSegment` の定義と公開契約に差分はない。rf#1171 は open のまま残る。この slice は upstream main 追従であり、rf#1171 の close を待たない。rf#281（cross-consumer gate）は open、rf#294 は closed だが、いずれも参照情報であり、この slice の Pass 条件へ引き上げない。

## 依存境界

AudioLens lock の 25 package は `ruviform-audio`、`audio-analysis`、`audio-core`、`audio-plugin-bridge`、`audio-test`、`dsp`、`exec`、`graph`、`io-avi`、`io-file`、`io-symphonia`、`math`、`media-core`、`media-io`、`numeric`、`observability`、`plugin-core`、`plugin-host`、`rt`、`ui`、`ui-gpui`、`ui-test`、`ui-theme`、`video-core`、`viz` である。この range で crate source diff を持つのは `ruviform-audio-test` だけであり、残り 24 package に crate source diff はない。`crates/` 配下で `ruviform-audio-test` 以外の差分は 0 件である。`ruviform-audio-device` は AudioLens の `Cargo.lock` と依存木に入らない。

AudioLens の direct use は `crates/al-analysis/tests/rf628_oracle.rs` の既存 rf628 fixture/oracle に限られる。既存 direct use は `PcmCompare`、`pcm_assert_eq`、`pcm_reference_block`、`PcmFixture`、`PcmPattern`、`PcmScenario`、`PcmSegment` である。`crates/` と `ui/` で `pcm_assert_f32_to_integer`、`pcm_assert_f64_to_integer`、`PcmIntegerFormat`、`PCM_FLOAT_TO_INTEGER_POLICY`、`PCM_FLOAT_TO_INT_WITNESS_F32/F64` の direct use は 0 件だった。`cargo tree --locked -i ruviform-audio-test` では `al-analysis` の dev-dependency としてだけ現れる。

## lockfile-primary の境界

manifest には引き続き Git source だけを書き、候補 SHA は `Cargo.lock` が保持する。`node tools/update-ruviform-rev.mjs cdabcbfd...` で lock を再生成し、UI vendor は `mise run sync-ui-deps` で同期する。実測した `Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新だけであり、`Cargo.toml`、gpui source、無関係な依存 version、package 追加・削除に差分はない。

upstream `ui/` TypeScript source に差分はない。したがって vendor の内容は変わらず、gitignore 済み生成物の `REV` だけが候補 SHA へ同期される。

## upstream covering CI

target exact `cdabcbfd` では GitHub check runs が 1 件だけ観測され、それは `ci-issue-tracker-reconcile` の `reconcile` success（run `47423835813`）である。commit status は `pending` で status 0 件であり、target exact の upstream `ci` / `daily-ci` / `consumer-verify` は観測されない。したがって covering CI は NotRun/unknown とする。`ci-issue-tracker-reconcile` は製品検証の covering CI ではなく、ancestor や別 SHA の成功を target exact の Pass に昇格しない。

## 復帰条件

compile/test の失敗が候補に起因し、AudioLens の編集範囲では直せない場合は、次の手順で旧 pin `9b9cf71e6d848247399491ded86372d17445727c` へ戻す。

```bash
node tools/update-ruviform-rev.mjs 9b9cf71e6d848247399491ded86372d17445727c
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

復帰後も失敗が残る場合は実行環境または既存 main の問題として切り分ける。失敗が upstream の欠陥なら AudioLens に恒久 workaround を置かず、Ruviform Issue と残件へ記録する。
