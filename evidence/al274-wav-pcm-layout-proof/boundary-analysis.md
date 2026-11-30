# WAV PCM layout scalar validation proof の検証境界

対象は Issue #274 の WAV-PCM-LAYOUT-006 slice である。production `sample_layout` が行う format tag/bits/channels/sample_rate/block_align/byte_rate validation を、production から実際に呼ばれる allocation/diagnostic を持たない scalar helper へ分離し、support/unsupported/malformed の accept/reject exact complement を Kani で検証する。本 slice は WAV-PCM-LAYOUT-006 を閉じる最小単位であり、Issue #274 全体、WAV parser 全体、PCM conversion、MP4/AVI residual を完了させるものではない。

base は dispatch 時点に fetch した `origin/main` = `fadd09be1631114f476208099d7e1f2b6dd9990d`（PR #315 merge commit）である。run id は Orca task id `task_2742dfb88b54` とする。

## 1. Property と製品リスク

WAV `fmt ` chunk / AVI audio `strf` が宣言する codec layout は、PCM byte stream の frame 幅、sample format、codec 名、decode 可否を決める。supported matrix 外を受け入れると未定義 codec を誤って decode し、zero/mismatch の layout を受け入れると frame alignment や byte offset の前提が壊れる。逆に supported matrix を拒否すると正常な PCM/float WAV・AVI audio stream を読めない。

この Property は 6 個の scalar field と固定 matrix だけで決まり、I/O、chunk scan、Vec decode、PCM conversion、diagnostic formatting、parser integration とは分離できる。したがって検証粒度は public parser whole-call ではなく production scalar validation helper とする。

## 2. production seam と True to the Code

実装前に確定する seam は次である。

```text
validate_wav_sample_layout(
  format_tag: u16,
  bits_per_sample: u16,
  channels: u16,
  sample_rate: u32,
  byte_rate: u32,
  block_align: u16,
) -> Result<WavSampleLayoutKind, WavSampleLayoutError>
```

helper は supported matrix、非零 gate、`block_align == channels * bytes_per_sample`、`byte_rate == sample_rate * block_align` の判定だけを持つ。`String` allocation、diagnostic formatting、`Vec`、I/O を持たない。`sample_layout` は helper の compact error reason を既存の `MediaError` message へ写像し、error kind、文言、優先順位、戻り値の型を変えない。`decode_samples` は従来どおり `sample_layout` を呼び、`decode_waveformatex`/`decode_wav`/`read_wav_range` 経路は同じ契約を共有する。

`cfg(kani)` だけの複製 model、proof-only production 置換、fmt/alloc/IO stub は使わない。proof は production helper を直接呼ぶ。独立 oracle は proof 内で specification として書くが、検証対象はその oracle ではなく production helper である。

## 3. supported matrix と error precedence

supported matrix は次の 6 通りだけである。

| format_tag | bits_per_sample | sample format | codec | bytes_per_sample |
| ---: | ---: | --- | --- | ---: |
| 1 | 8 | PcmU8 | pcm_u8 | 1 |
| 1 | 16 | PcmS16 | pcm_s16le | 2 |
| 1 | 24 | PcmS24 | pcm_s24le | 3 |
| 1 | 32 | PcmS32 | pcm_s32le | 4 |
| 3 | 32 | Float32 | pcm_f32le | 4 |
| 3 | 64 | Float64 | pcm_f64le | 8 |

error precedence は現行 production と同じ順序を維持する。

1. matrix 外は unsupported encoding。
2. matrix 内でも `channels == 0`、`sample_rate == 0`、または `block_align == 0` なら malformed zero layout。
3. `block_align != channels * bytes_per_sample` なら malformed block_align mismatch。
4. `byte_rate != sample_rate * block_align` なら malformed byte_rate mismatch。
5. すべて一致した場合だけ accept。

`channels * bytes_per_sample` は最大でも `65535 * 8` で u32 に収まる。`sample_rate * block_align` は u32 へ narrowing せず u64 で計算し、u32 に表現できない product を accept しない。accept は product が `byte_rate` と一致する場合だけなので、overflow する product は必然的に reject である。

## 4. harness 数と input domain

preferred harness は 1 件だけとする。

- `wav_pcm_layout_validation_exact`

input scalar domain は次の全 domain とする。

- `format_tag`: full `u16`
- `bits_per_sample`: full `u16`
- `channels`: full `u16`
- `sample_rate`: full `u32`
- `byte_rate`: full `u32`
- `block_align`: full `u16`

`kani::assume` は置かない。input narrowing、representative value への分割、valid/invalid split、format-width split は初期設計では使わない。反復、Vec、I/O、allocation、formatting を含まないため `#[kani::unwind]` は追加しない。unwinding assertions は無効化せず、`prove_safety_only` にしない。

solver cost が 5 分/4 GiB を超える場合だけ fallback として valid/invalid または format-width ごとの exact-cover split を検討する。その場合も input domain の合併が元領域を覆うことを matrix に記録し、unsupported・zero gate・block/byte mismatch・accept の各 class を跨ぐ complement が失われないことを確認する。fallback は実測超過が確認された場合に限り、入力や保証を弱める目的では使わない。

## 5. oracle と exact complement

independent oracle は production helper と同じ call を別実装でなぞるのではなく、次の specification で expected outcome を構成する。

1. matrix lookup が 6 通りだけを accept candidate とする。
2. matrix 外なら他 field に関係なく unsupported encoding。
3. matrix 内では zero gate、block_align equality、byte_rate equality を上記 precedence で適用する。
4. `channels * bytes_per_sample` と `sample_rate * block_align` は widening arithmetic で計算し、wrap しない。
5. accept 側では kind、sample format、bytes_per_sample が exact matrix に対応する。

proof は actual/expected equality に加えて、accept では `block_align == channels * bytes_per_sample` と `byte_rate == sample_rate * block_align`、reject では precedence 付き complement が成立することを確認する。`byte_rate` product が u32 に表現できない入力を accept しないことも明示する。helper 呼出し自体に arithmetic overflow/underflow がないことは Kani の標準 assertion で検出する。

## 6. mutation plan

primary mutation は byte_rate 比較を壊す変更とする。具体的には production helper の byte_rate equality 判定を反転させる。期待結果は `wav-pcm-layout` lane exit 1、runner verdict `fail`、raw log `kani-wav_pcm_layout_validation_exact.txt` が `VERIFICATION:- FAILED` を示すことである。compile error、runner error、diagnostic-only mutation は検出証拠にしない。

確認後は保存した byte-for-byte copy で完全 revert し、SHA256/cmp を記録して canonical lane を再実行する。revert 後の Pass だけを canonical verdict とし、mutation lane は検出能力 evidence として分離する。

## 7. production integration と未証明領域

proof が示すのは scalar input domain 全域での supported/unsupported/malformed accept-reject exact complement、widening arithmetic に基づく block/byte rate validation、error precedence、accept 側 exact matrix である。production `sample_layout` が同じ helper を呼ぶこと、既存の error kind/message/precedence が変わらないことは、コード review、unit regression、対象 crate の regression test で補完する。

この slice で証明しない残余領域は次である。

- RIFF chunk scan、fmt/data presence/order/duplicate、parser integration、実ファイル I/O、seek/read failure。
- `data` chunk length、frame alignment、Vec allocation、PCM byte-to-f64 conversion、sample loop ordering/interleaving。
- diagnostic formatting、message 文言の symbolic proof、allocation failure、公開 API 全体 no-panic。
- writer parameter/header/backpatch、writer/reader round-trip、corruption/truncation 全般。
- WAV-FMT-005、WAV-PCM-CONV-007、WAV-WRITER-009、MP4/AVI residual。

local proof Pass をこれらの未証明領域や公開 API 全体 no-panic へ転用しない。

## 8. runner group と予算

runner には `wav-pcm-layout` group を追加し、1 proof `wav_pcm_layout_validation_exact` を登録する。registry 総数は 70 件、canonical local proof は 51 件、legacy inventory は 19 件となる。coverage matrix、validator、`mise.toml`、formal spec、verify skill の件数・group名・再実行方法をこの構成へ同期する。

目標予算は matrix の WAV-PCM-LAYOUT-006 行どおり 1 proof 5 分以内・peak RSS 4 GiB 未満とし、少なくとも共通予算の 10 分以内・4 GiB 未満を満たす。timeout、resource abort、environment missing は Pass にしない。scalar proofで予算を超える場合は入力や oracle を弱めず、Required NotRun evidenceとして止めて Coordinator へ報告する。

## 9. 検証レーン

Required verification は次である。

- `mise run fmt`
- `mise run check al-media`
- `mise run lint al-media`
- `mise run test al-media`
- `mise run test-formal`
- `AL_KANI_HARNESS_GROUP=wav-pcm-layout AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-pcm-layout-proof/kani-canonical mise run test-formal-kani`
- production mutation 後の `AL_KANI_HARNESS_GROUP=wav-pcm-layout AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-pcm-layout-proof/kani-mutation mise run test-formal-kani`（fail を期待）
- 完全 revert 後の canonical lane 再実行
- 近傍 regression として `wav-riff`、`wav-chunk-scan`、`wav-range`
- `mise exec -- node --check tools/run-formal-kani.mjs`
- `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`
- `mise exec -- prek run --all-files`

`mise run test-formal-kani` が正規実行入口である。cargo 単独実行は canonical evidence にしない。

## 10. 実測に基づく boundary 確定

preferred 1 proof exact complement を採用した。`AL_KANI_HARNESS_GROUP=wav-pcm-layout` の canonical lane は `wav_pcm_layout_validation_exact` 1/1 verified、`VERIFICATION:- SUCCESSFUL`、12.699 秒、peak RSS 259,864 KiB（post-revert）であり、5 分・4 GiB 未満の目標予算を満たした。valid/invalid split、format-width split、`kani::assume` は不要であり、input domain は full `u16/u16/u16/u32/u32/u16` scalar domain のままである。

mutation では production helper の byte_rate equality 判定を反転した。mutation lane は exit 1、runner verdict `fail`、0/1 verified、raw log が byte_rate mismatch assertion failure の後に `VERIFICATION:- FAILED` を示した。11.205 秒、peak RSS 260,188 KiB であり、proof が意図した semantic bug を検出した。revert は保存 copy の byte-for-byte 復元であり、両者の SHA256 は `1340a08034dafcb28c4a0a82a0862f2d4ad322e82e75be0fa716d55423d2b6d3`、`cmp` exit 0 で一致した。post-revert canonical lane が再 Pass した。

近傍 regression は `wav-riff` 1/1 pass（14.907 秒、peak RSS 311,200 KiB）、`wav-chunk-scan` 2/2 pass（39.254 秒、peak RSS 330,124 KiB）、`wav-range` 2/2 pass（21.797 秒、peak RSS 315,432 KiB）であった。`mise run fmt`、`check al-media`、`lint al-media`、`test al-media`、`test-formal`、runner `node --check`、coverage matrix validator はすべて exit 0 であった。

本 slice で残る NotRun/未証明領域は第 7 節のとおりであり、local proof Pass を公開 API 全体 no-panic、data length/frame alignment、PCM conversion、Vec decode、chunk scan、parser integration、diagnostics、I/O、allocation へ転用しない。scalar proof の実行条件と異なる旧 whole-call timeout との厳密な同条件比較は行わず、coverage matrix の group rerun cost と本 slice の mutation/revert/post-revert cost を residual 付きで記録する。
