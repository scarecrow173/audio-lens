---
id: "DESIGN-8ed7cd7d127revwatch"
type: "design"
status: "approved"
title: "Ruviform 8ed7cd7d 追従の依存境界"
created: "2026-12-05"
updated: "2026-12-05"
owners: []
relations:
  implements:
    - "docs/specs/ruviform-8ed7cd7d-rev-watch.md"
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/designs/ruviform-cdabcbfd-rev-watch.md"
---

# Ruviform `8ed7cd7d` 追従の依存境界

## 上流差分の概形

`cdabcbfd..8ed7cd7d` は実測で 3 commits、14 files（+2283/−45）である。事前分類の 15 files と 1 file 差があるため、本書では dispatch 時点の `git diff` 実測を正本とする。production crate の source、production dependency を変える manifest、workflow、upstream `ui/` TypeScript source に差分はない。crate 配下の差分は test-support crate `ruviform-audio-test` と `ruviform-io-wav` の dev-dependency/test 接続に限定される。

| upstream commit | 主な内容 | 分類 | AudioLens への影響 |
| --- | --- | --- | --- |
| `37db419213ef09027e7cde442eb89c11fdc9be37` | rf#1186 positive xrun injection の verdict を正式 Unsupported へ分類する harness 変更と evidence | ruviform 内部 test tooling/docs/evidence | AudioLens は `tools/virtual-audio-driver/` を使わない。`ruviform-audio-device` は AudioLens lock と依存木に入らない。 |
| `eaf11aabbf8f756d8fe8fa827f5a6589bdd795db` | no-position input provenance を固定する upstream test と rf1118 evidence | additive test-only/docs/evidence | production source 差分なし。AudioLens は upstream input pipeline test を direct use しない。 |
| `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677` | rf#1171 独立 PCM oracle を io-wav round-trip test へ接続し、bit witness describe helper を `ruviform-audio-test` 公開面へ移す | additive test-only oracle/test 接続 | `ruviform-audio-test` は AudioLens では dev-dependency 経由の試験利用に限る。`ruviform-io-wav` は AudioLens lock に入らない。 |

## rf#1171 系 oracle 接続の境界

`crates/ruviform-audio-test/src/oracle.rs` には +48/−0 で `pcm_describe_f32_bits` と `pcm_describe_f64_bits` が追加された。両 helper は binary32/binary64 の exponent/fraction フィールドを整数として分類し、zero/subnormal/normal/infinity/sNaN/qNaN を witness 文字列へ写す。浮動小数点演算を witness 分類へ使わない。`tests/oracle.rs` 側では同じ処理をしていた test-local helper が削除され、公開 helper へ置き換わっただけである。

`crates/ruviform-io-wav/Cargo.toml` は `ruviform-audio-test` を dev-dependency として追加する。production dependency graph と downstream feature resolution へ伝播しない。`tests/roundtrip.rs` の追加は、実際に書いた WAV の RIFF/WAVE・`fmt `・`data` chunk を test 側で検査し、PCM payload に transparent transfer、endian repacking、f32→f64 widening、f64→f32 harness narrowing、float→integer oracle を適用する。quiet bit、符号、payload、channel/frame 順序の mutation が拒否されることも固定する。container の公開 API、受理 format、production semantic に差分はない。

この差分は additive/test-only と分類する。`pcm_assert_eq`、`pcm_reference_block`、`PcmCompare`、`PcmFixture`、`PcmPattern`、`PcmScenario`、`PcmSegment` の定義と公開契約に差分はない。`src/pcm.rs` にも差分はない。rf#1171 は open、rf#1186 は closed、rf#281 は open、rf#294 は closed。いずれも参照情報であり、この slice の Pass 条件へ引き上げない。

## no-position input provenance と xrun 分類の境界

`crates/ruviform-audio-test/tests/pipeline_input.rs` の追加 test は、capture timestamp と frame position を報告できない input-only fake を使い、`capture=None` と `frame_position=None` が typed runtime を通じて置換・合成されずに伝播することを固定する。PCM fixture 内の logical position は別途保持され、半分 gain の processor 経由で sample 内容が順序どおり照合される。production input pipeline の source diff はない。

`tools/virtual-audio-driver/Invoke-XrunCases.ps1` は positive overflow case が non-notification allocation に阻害され、typed xrun・clock discontinuity・forward gap・invalidation・backend error がすべて零、かつ input/output callback が進んだ場合だけ、元の Fail detail を保持したまま Unsupported へ再分類する。negative case と signal/error/callback 欠落を伴う case は Fail のままである。変更は ruviform 内部 controller と evidence に限定され、driver production semantic は変わらない。AudioLens はこの tool chain を依存にも検証にも使わない。

## 依存境界

AudioLens lock の ruviform package は 25 個で、この range で crate source diff を持つのは `ruviform-audio-test` だけである。`ruviform-io-wav` は upstream diff に現れるが AudioLens lock と依存木に入らない。`crates/` 配下で `ruviform-audio-test` 以外の source diff は 0 件であり、`.github/` と upstream `ui/` に差分はない。

AudioLens の direct use は `crates/al-analysis/tests/rf628_oracle.rs` の既存 rf628 fixture/oracle に限られる。既存 direct use は `PcmCompare`、`pcm_assert_eq`、`pcm_reference_block`、`PcmFixture`、`PcmPattern`、`PcmScenario`、`PcmSegment` である。`crates/` と `ui/` で `pcm_describe_f32_bits`、`pcm_describe_f64_bits` の direct use は 0 件だった。`cargo tree --locked -i ruviform-audio-test` では `al-analysis` の dev-dependency としてだけ現れ、production dependency graph には入らない。`cargo tree --locked -i ruviform-io-wav` は package 不在で失敗し、AudioLens lock に入らないことを確認した。

## lockfile-primary の境界

manifest には引き続き Git source だけを書き、候補 SHA は `Cargo.lock` が保持する。`node tools/update-ruviform-rev.mjs 8ed7cd7d...` で lock を再生成し、UI vendor は `mise run sync-ui-deps` で同期する。実測した `Cargo.lock` 差分は 25 個の ruviform source fragment の SHA 更新だけであり、`Cargo.toml`、gpui source、無関係な依存 version、package 追加・削除に差分はない。

upstream `ui/` TypeScript source に差分はない。したがって vendor の内容は変わらず、gitignore 済み生成物の `REV` だけが候補 SHA へ同期される。

## upstream covering CI

target exact `8ed7cd7d` では upstream `ci` run `47470270457`（workflow_dispatch、23 jobs、success）が観測された。同じ SHA の `daily-ci` run `47470243703` も success だが、job は `decide` と `decide-consumer-verify` の 2 件だけで、製品検証 job を含まない。target exact の `consumer-verify` run は観測されなかった。したがって upstream `ci` は exact success、daily-ci は decision-only success、consumer-verify は NotRun/unknown とする。ancestor や別 SHA の成功を target exact の Pass に昇格しない。

## 復帰条件

compile/test の失敗が候補に起因し、AudioLens の編集範囲では直せない場合は、次の手順で旧 pin `cdabcbfd6316a840172f82b4421d6f1b91cea7b9` へ戻す。

```bash
node tools/update-ruviform-rev.mjs cdabcbfd6316a840172f82b4421d6f1b91cea7b9
mise run sync-ui-deps
mise exec -- cargo fetch --locked
mise run check-ruviform-lock
mise run check-ruviform-rev
mise exec -- node tools/check-ruviform-rev.mjs --require-vendor
```

復帰後も失敗が残る場合は実行環境または既存 main の問題として切り分ける。失敗が upstream の欠陥なら AudioLens に恒久 workaround を置かず、Ruviform Issue と残件へ記録する。
