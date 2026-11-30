# WAV PCM float conversion scalar exact proof の検証境界

対象は Issue #274 の WAV-PCM-CONV-007 float32/float64 decode conversion subboundary slice である。production `decode_samples` が行う IEEE float byte-to-f64 conversion を、production から実際に呼ばれる allocation/diagnostic/Vec/I/O を持たない scalar helper へ抽出し、fixed byte width ごとの全 bit pattern について independent oracle と照合する。本 slice は float conversion の solver-cost evaluation と成立する範囲の scalar exact proof を行う最小単位であり、WAV-PCM-CONV-007 Property 全体、writer encode、MP4/AVI residual、Issue #274 全体を完了させるものではない。

base は dispatch worktree の `origin/main` = `365053ba2f44b655e7a1b19572635ac5951a1ab6`（PR #319 merge commit）である。run id は Orca task id `task_0a6ac730742a` とする。

## 1. Property と製品リスク

WAV float PCM sample は、file byte 列を IEEE 754 binary32/binary64 として解釈し、AudioLens の内部表現である `f64` native scale へ写像する。byte order、zero sign、subnormal normalization、infinity、NaN classification、widening の誤りは、波形の符号・振幅・特殊値を静かに壊し、後段の比較解析へ誤った入力を渡す。

この conversion は 1 sample の fixed-width byte storage だけで決まり、layout validation、frame alignment、Vec 収集、chunk scan、parser integration、diagnostic formatting、I/O、allocation とは分離できる。したがって検証粒度は public parser whole-call や `decode_samples` 全体ではなく、production scalar conversion helper とする。

## 2. production seam と True to the Code

実装前に確定する seam は width ごとの次の 2 個である。

```text
decode_wav_pcm_f32_sample(bytes: [u8; 4]) -> f64
decode_wav_pcm_f64_sample(bytes: [u8; 8]) -> f64
```

helper は wire byte storage を `f64` へ写像するだけで、`String` allocation、diagnostic formatting、`Vec`、I/O を持たない。`decode_samples` は従来どおり `sample_layout`、frame alignment validation、`Vec` 収集、public error 写像を担い、float arm から対応する production helper を呼ぶ。`cfg(kani)` だけの複製 model、proof-only production 置換、fmt/alloc/IO stub は使わない。

## 3. conversion semantics と証明文言

固定する conversion semantics は次である。

| width | encoding | production semantics | proof で主張する範囲 |
| ---: | --- | --- | --- |
| 32 bit | IEEE 754 binary32 little-endian | wire bytes を binary32 として解釈し、`f64` へ exact widening する | 非 NaN では output `f64` bit pattern を independent oracle と exact equality で照合する。NaN input では output が NaN classification であることだけを照合し、NaN sign/quiet bit/payload は証明範囲から明示的に外す |
| 64 bit | IEEE 754 binary64 little-endian | wire bytes を binary64 として解釈し、そのまま `f64` 値とする | zero/inf/NaN/subnormal を含む全 input bit pattern で output `f64` bit pattern を independent oracle と exact equality で照合する |

normalized [-1,1] へは写像しない。sample format 名、codec 名、error kind/message、public API、integer conversion semantics、writer encode semantics は変更しない。

Rust の `{to,from}_{le,be,ne}_bytes` は non-arithmetic bitwise operation として wire bit pattern を保存する。一方、binary32 から binary64 への cast/widening は NaN を返す場合に sign、quiet bit、payload が非決定的である。このため float32 NaN input について output NaN bit pattern を exact に定義できない。黙って input domain から外すのではなく、全 input bit patternを保持し、NaN classification と NaN payload/sign の未証明を分離する。NaN input を除く zero sign、subnormal、infinity、finite value の widening は deterministic であり、output bits を exact に主張できる。

## 4. harness 数と input domain

preferred harness は次の 2 proof とする。

- `wav_pcm_float32_sample_exact`
- `wav_pcm_float64_sample_exact`

input domain は width ごとの fixed symbolic byte storage の全 bit pattern とする。float32 は `[u8; 4]` 全域、float64 は `[u8; 8]` 全域である。`kani::assume` は初期設計では置かない。input narrowing、representative value split、NaN exclusion assume、endianness split、valid/invalid split は使わない。各 storage は固定長なので、wire byte storage 以外に暗黙の長さ domain はない。

proof loop は independent oracle の subnormal normalization または byte weight 反復だけであり、反復回数は width に比例する。unwinding assertions を無効化せず、`prove_safety_only` にしない。solver cost が 1 proof 5 分/4 GiB を超える場合だけ exact-cover split を検討する。その場合でも input domain の合併が元領域を覆うこと、assume の充足可能性、主要経路到達性、保証差を matrix に記録する。入力や保証を弱める目的で split しない。

## 5. independent oracle

oracle は production helper の写しではなく、proof 内で integer bit 演算から独立に構成する。

- wire bytes は production の `from_le_bytes` を写さず、byte position と bit weight から little-endian integer bits を構成する。
- float64 ではこの integer bits を output `f64::to_bits()` と exact equality で比較する。NaN payload を含む全 bit patternを対象にする。
- float32 では sign/exponent/fraction を integer bit 演算で分ける。
  - normal input では binary32 exponent/fraction から binary64 exponent/fraction を integer arithmetic で構成し、fraction を 29 bit 左へ移す。
  - subnormal input では highest set bit を独立に求め、normalization後の binary64 exponent/fractionを構成する。
  - zero sign、infinity sign、finite valueを exact bit patternで比較する。
  - NaN input では output bits から IEEE 754 NaN classification（exponent all ones かつ nonzero significand）だけを検査し、sign/quiet bit/payloadは比較しない。
- approximate comparison、値の round-trip、全入力で常に等しい trivial oracle、production expression の複製は使わない。

proof assertion は actual output の `f64::to_bits()` または classification bit と independent oracle の一致である。NaN classification bit は exact bit equality ではないため、matrix と docs で NaN payload/sign の未証明を明記する。

## 6. solver-cost evaluation の判定

正式登録前に trial harness を evidence-local spike 実行として分離し、1 proof 5 分以内・peak RSS 4 GiB 未満を目標、少なくとも共通予算 10 分以内・4 GiB 未満を canonical 採用条件とする。timeout、resource abort、environment missing は Pass にしない。timeout を proof 完了コストにしない。

trial は runner の正式 semantics を変えず、canonical registry に混ぜない。予算内で raw log `VERIFICATION:- SUCCESSFUL`、mutation detection、byte-for-byte revert、post-revert Pass が揃った場合だけ `wav-pcm-float-conversion` group へ登録する。予算・健全性を満たさない場合は input narrowing、assume 追加、bit-exact 意味の弱体化で見かけ上の Pass を作らず、matrix verdict は NotRun のまま、非採用理由と再評価条件を残す。

## 7. mutation plan

primary mutation は float32/float64 の endianness reversal または byte index ずれとする。具体的には production float32 helper の byte orderを反転し、little-endian wire bytes を reversed order で解釈する。期待結果は `wav-pcm-float-conversion` lane exit 1、runner verdict `fail`、少なくとも `wav_pcm_float32_sample_exact` が `VERIFICATION:- FAILED` を示すことである。compile error、runner error、diagnostic-only mutation は検出証拠にしない。

確認後は保存した byte-for-byte copy で完全 revert し、SHA256/cmp を記録して canonical lane を再実行する。revert 後の Pass だけを canonical verdict とし、mutation lane は検出能力 evidence として分離する。revert 差分が残る場合は canonical proof 採用にしない。

## 8. production integration と未証明領域

proof が示すのは、fixed byte width ごとの全 byte pattern に対する float PCM byte-to-f64 conversion の宣言した exactness である。production `decode_samples` が float arm から同じ helper を呼ぶこと、layout validation、frame alignment、Vec 収集、error kind/message、sample format/codec 名が変わらないことは、コード review、unit regression、対象 crate regression test、formal property lane で補完する。

この slice で証明しない残余領域は次である。

- float32 NaN sign/quiet bit/payload。NaN classification だけを証明し、exact payload/sign は Rust semantics 上未定義として残す。
- writer encode clamp/round/cast、writer parameter/header/backpatch。
- data length/frame alignment constructor、frame interleaving、Vec decode、sample loop ordering。
- chunk scan、fmt/data presence/order、parser integration。
- diagnostics、I/O、allocation、公開 API 全体 no-panic。
- WAV-FMT-005、WAV-WRITER-009、MP4/AVI float conversion、MP4/AVI residual、runner tactical redesign、完全 cost matrix。

local proof Pass をこれらの未証明領域や WAV-PCM-CONV-007 Property 全体 Pass へ転用しない。

## 9. runner group と予算

proof が canonical 採用に耐える場合、runner には `wav-pcm-float-conversion` group を追加し、上記 2 proof を登録する。registry 総数は canonical 74 件から 76 件、canonical local proof は 55 件から 57 件、legacy inventory は 19 件のままとなる見込みである。coverage matrix、validator、`mise.toml`、formal spec、verify skill の件数・group名・再実行方法をこの構成へ同期する。exact-cover split が必要になった場合は件数差と理由を evidence/matrix に明示する。

## 10. 検証レーン

Required verification は次である。

- `mise run fmt`
- `mise run check al-media`
- `mise run lint al-media`
- `mise run test al-media`
- `mise run test-formal`
- canonical 採用時: `AL_KANI_HARNESS_GROUP=wav-pcm-float-conversion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-float-conversion-proof/kani-canonical mise run test-formal-kani`
- production mutation 後の `AL_KANI_HARNESS_GROUP=wav-pcm-float-conversion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-float-conversion-proof/kani-mutation mise run test-formal-kani`（failを期待）
- 完全 revert 後の canonical lane 再実行
- 近傍 regression として `wav-pcm-conversion`、`wav-pcm-layout`
- `mise exec -- node --check tools/run-formal-kani.mjs`
- `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`
- `mise exec -- prek run --all-files`

`mise run test-formal-kani` が正規実行入口である。cargo 単独実行は canonical evidence にしない。

## 11. 実測に基づく boundary 確定

solver-cost trial は evidence-local spike として実行し、canonical registry へ混ぜずに判定した。f32 は solver 0.45607886 s / wall 6.92 s / max RSS 320296 KiB、f64 は solver 0.15849112 s / wall 8.93 s / max RSS 313784 KiBで、いずれも raw log `VERIFICATION:- SUCCESSFUL`、exit 0 だった。wall time には WSL mirror 上の build/cached artifact 準備を含むが、1 proof 5 分・4 GiB 未満の目標と 10 分・4 GiB 未満の共通予算を大きく下回ったため、canonical 採用可と判定した。timeout/OOM/environment missing はなかった。

正式登録後の canonical final lane は `wav-pcm-float-conversion` 2/2 pass、total 5.466 s、max RSS 91264 KiBだった。raw solver verification time は f32 0.55804914 s、f64 0.15265377 sであり、両 raw logとも `VERIFICATION:- SUCCESSFUL` を示す。pre-mutation lane も 2/2 pass、5.683 s、91324 KiBだった。

mutation では production `decode_wav_pcm_f32_sample` の byte order を反転した。lane は exit 1 / verdict fail、`wav_pcm_float32_sample_exact` が endianness-dependent assertions で `VERIFICATION:- FAILED` を示し、`wav_pcm_float64_sample_exact` は無関係に Passした。mutation 後は保存 copy で byte-for-byte revert し、SHA256 `51c6b8002a0979d6bc49eea858d5edd22ee1215b603a43c8584ecadc249907f6` 一致、cmp exit 0 を確認した。post-revert lane は 2/2 pass、17.262 s、max RSS 319908 KiBだった。post-revert totalが canonical finalより大きいのは cache/build 条件差であり、保証差や timeout ではない。速度比は計算しない。

この結果、input narrowing assume、exact-cover split、NaN exclusion、fmt/alloc/IO stub は不要と確定した。f64 は NaN payload/sign を含む wire bit exactness を主張できる。f32 は非 NaN input で widened output bit exactness を主張できるが、NaN input では NaN classification のみを主張し、NaN sign/quiet bit/payload exactness は未証明のまま残す。WAV-PCM-CONV-007 Property 全体 verdict は NotRun を維持する。
