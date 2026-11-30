# WAV PCM integer conversion scalar exact proof の検証境界

対象は Issue #274 の WAV-PCM-CONV-007 integer PCM byte-to-f64 conversion subboundary slice である。production `decode_samples` が行う u8 unsigned offset binary と s16/s24/s32 little-endian signed integer conversion を、production から実際に呼ばれる allocation/diagnostic/Vec/I/O を持たない scalar helper へ抽出し、fixed byte width ごとの全 byte pattern が独立 oracle と bit-exact に一致することを Kani で検証する。本 slice は WAV-PCM-CONV-007 の integer subboundary を前進させる最小単位であり、WAV-PCM-CONV-007 Property 全体、float conversion、writer encode、Issue #274 全体を完了させるものではない。

base は dispatch worktree の `origin/main` = `d4ffe7fc6e1c00a297ac58495577076eb2e26dec`（PR #318 merge commit）である。run id は Orca task id `task_fd406507fba0` とする。

## 1. Property と製品リスク

WAV integer PCM sample は、file byte 列から `f64` の integer-scale sample 値への写像が製品契約の根拠である。u8 は unsigned offset binary として `raw - 128` に写像し、s16/s24/s32 は little-endian signed integer として写像する。sign extension、offset bias、byte order の誤りは、波形の符号・振幅・DC offset を静かに壊し、後段の比較解析へ誤った入力を渡す。

この conversion は 1 sample の fixed-width byte storage だけで決まり、layout validation、frame alignment、Vec 収集、chunk scan、parser integration、diagnostic formatting、I/O、allocation とは分離できる。したがって検証粒度は public parser whole-call や `decode_samples` 全体ではなく、production scalar conversion helper とする。

## 2. production seam と True to the Code

実装前に確定する seam は width ごとの次の 4 個である。

```text
decode_wav_pcm_u8_sample(byte: u8) -> f64
decode_wav_pcm_s16_sample(bytes: [u8; 2]) -> f64
decode_wav_pcm_s24_sample(bytes: [u8; 3]) -> f64
decode_wav_pcm_s32_sample(bytes: [u8; 4]) -> f64
```

helper は byte storage を integer-scale `f64` へ写像するだけで、`String` allocation、diagnostic formatting、`Vec`、I/O を持たない。`decode_samples` は従来どおり `sample_layout`、frame alignment validation、`Vec` 収集、public error 写像を担い、各 integer arm から対応する production helper を呼ぶ。float32/float64 path はこの seam に入れず、既存の写像を維持する。`cfg(kani)` だけの複製 model、proof-only production 置換、fmt/alloc/IO stub は使わない。

## 3. conversion semantics

固定する conversion semantics は次である。

| width | encoding | production semantics |
| ---: | --- | --- |
| 8 bit | unsigned offset binary | `f64(raw as integer - 128)`、結果は -128..127 |
| 16 bit | signed little-endian | low byte を下位、high byte を上位とする二の補数 signed integer |
| 24 bit | signed little-endian | byte0/1/2 を低位から順に並べた 24 bit 二の補数 signed integer。bit23 が立つ場合だけ符号拡張する |
| 32 bit | signed little-endian | byte0..3 を低位から順に並べた 32 bit 二の補数 signed integer |

すべての integer width の結果は `f64` で正確に表現できる。normalized [-1,1] へは写像しない。sample format 名、codec 名、error kind/message、public API、float conversion semantics、writer encode semantics は変更しない。

## 4. harness 数と input domain

preferred harness は次の 4 proof とする。

- `wav_pcm_integer_sample_width8_exact`
- `wav_pcm_integer_sample_width16_exact`
- `wav_pcm_integer_sample_width24_exact`
- `wav_pcm_integer_sample_width32_exact`

input domain は width ごとの fixed symbolic byte storage の全 bit pattern とする。8 bit は `u8` 全域、16 bit は `[u8; 2]` 全域、24 bit は `[u8; 3]` 全域、32 bit は `[u8; 4]` 全域である。`kani::assume` は初期設計では置かない。input narrowing、representative value split、endianness split、valid/invalid split は使わない。各 storage は固定長なので、wire byte storage 以外に暗黙の長さ domain はない。

proof loop は独立 oracle の bit/weight 反復だけであり、反復回数は width に比例する。unwinding assertions を無効化せず、`prove_safety_only` にしない。solver cost が 1 proof 5 分/4 GiB を超える場合だけ exact-cover split を検討する。その場合でも input domain の合併が元領域を覆うこと、assume の充足可能性、主要経路到達性、保証差を matrix に記録する。入力や保証を弱める目的で split しない。

## 5. independent oracle

oracle は production helper の写しではなく、proof 内で bit/integer 演算から独立に構成する。

- byte weight loop で unsigned magnitude を構成する。
- signed width では sign bit と modulus から二の補数値を求める。
- u8 unsigned offset では中心値 128 からの距離と符号を独立に求める。
- 最後に integer-scale `f64` と exact equality で比較する。

production の `i16::from_le_bytes`、`i32::from_le_bytes`、24-bit mask/sign extension をそのまま oracle へ複製しない。proof assertion は actual/expected の `f64` exact equality とする。approximate comparison や round-trip への置き換えはしない。

## 6. mutation plan

primary mutation は 24-bit sign extension を壊す production mutation とする。具体的には `decode_wav_pcm_s24_sample` で sign bit が立つ場合の上位 bit 拡張を除去し、負の 24-bit 値を正値として扱う。期待結果は `wav-pcm-conversion` lane exit 1、runner verdict `fail`、少なくとも `wav_pcm_integer_sample_width24_exact` が `VERIFICATION:- FAILED` を示すことである。compile error、runner error、diagnostic-only mutation は検出証拠にしない。

確認後は保存した byte-for-byte copy で完全 revert し、SHA256/cmp を記録して canonical lane を再実行する。revert 後の Pass だけを canonical verdict とし、mutation lane は検出能力 evidence として分離する。

## 7. production integration と未証明領域

proof が示すのは、fixed byte width ごとの全 byte pattern に対する integer PCM byte-to-f64 conversion exactness である。production `decode_samples` が integer arm から同じ helper を呼ぶこと、layout validation、frame alignment、Vec 収集、error kind/message、sample format/codec 名が変わらないことは、コード review、unit regression、対象 crate regression test、formal property lane で補完する。

この slice で証明しない残余領域は次である。

- float32/float64 conversion bit-exactness。
- writer encode clamp/round/cast、writer parameter/header/backpatch。
- data length/frame alignment constructor、frame interleaving、Vec decode、sample loop ordering。
- chunk scan、fmt/data presence/order、parser integration。
- diagnostics、I/O、allocation、公開 API 全体 no-panic。
- WAV-FMT-005、WAV-WRITER-009、MP4/AVI residual、runner tactical redesign、完全 cost matrix。

local proof Pass をこれらの未証明領域や WAV-PCM-CONV-007 Property 全体 Pass へ転用しない。

## 8. runner group と予算

runner には `wav-pcm-conversion` group を追加し、上記 4 proof を登録する。registry 総数は canonical 70 件から 74 件、canonical local proof は 51 件から 55 件、legacy inventory は 19 件のままとなる見込みである。coverage matrix、validator、`mise.toml`、formal spec、verify skill の件数・group名・再実行方法をこの構成へ同期する。exact-cover split が必要になった場合は件数差と理由を evidence/matrix に明示する。

目標予算は 1 proof 5 分以内・peak RSS 4 GiB 未満とし、少なくとも共通予算の 10 分以内・4 GiB 未満を満たす。timeout、resource abort、environment missing は Pass にしない。

## 9. 検証レーン

Required verification は次である。

- `mise run fmt`
- `mise run check al-media`
- `mise run lint al-media`
- `mise run test al-media`
- `mise run test-formal`
- `AL_KANI_HARNESS_GROUP=wav-pcm-conversion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-pcm-conversion-proof/kani-canonical mise run test-formal-kani`
- production mutation 後の `AL_KANI_HARNESS_GROUP=wav-pcm-conversion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-pcm-conversion-proof/kani-mutation mise run test-formal-kani`（fail を期待）
- 完全 revert 後の canonical lane 再実行
- 近傍 regression として `wav-pcm-layout`、`wav-range`
- `mise exec -- node --check tools/run-formal-kani.mjs`
- `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`
- `mise exec -- prek run --all-files`

`mise run test-formal-kani` が正規実行入口である。cargo 単独実行は canonical evidence にしない。

## 10. 実測に基づく boundary 確定

preferred 4 proof、input narrowing なし、assume なしの構成を採用した。post-revert canonical lane は `wav-pcm-conversion` 4/4 verified、25.610 秒、peak RSS 320,196 KiB であり、1 proof 5 分以内・4 GiB 未満の目標予算を満たした。proof ごとの raw result はいずれも `VERIFICATION:- SUCCESSFUL` であり、timeout はない。exact-cover split は不要であり、input domain は width ごとの fixed symbolic byte storage の全 bit pattern のままである。

mutation では production `decode_wav_pcm_s24_sample` の 24-bit sign extension を除去した。mutation lane は exit 1、runner verdict `fail`、3/4 verified で、`wav_pcm_integer_sample_width24_exact` が `VERIFICATION:- FAILED` を示した。width8/16/32 proof は無関係に Pass し、24-bit ownership を持つ検出 evidence になった。revert は保存 copy の byte-for-byte 復元であり、SHA256 `6cf1f4d22acb65a55aa989ac6575fdb9079328d09993b2923c6d7f91d828adc1` が一致し、`cmp` exit 0 であった。post-revert canonical lane が再 Pass した。

近傍 regression は `wav-pcm-layout` 1/1 pass（21.987 秒、peak RSS 323,168 KiB）、`wav-range` 2/2 pass（16.022 秒、peak RSS 316,332 KiB）であった。`mise run fmt`、`check al-media`、`lint al-media`、`test al-media`、`test-formal`、runner `node --check`、coverage matrix validator はいずれも exit 0 であった。

本 slice で残る NotRun/未証明領域は第 7 節のとおりであり、integer conversion subboundary の local proof Pass を WAV-PCM-CONV-007 Property 全体、float conversion、writer encode、data length/frame alignment、frame interleaving、Vec decode、chunk scan、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic へ転用しない。旧 whole-call timeout との厳密な同条件比較は保証範囲が違うため行わず、coverage matrix の group rerun cost と本 slice の mutation/revert/post-revert cost を residual 付きで記録する。
