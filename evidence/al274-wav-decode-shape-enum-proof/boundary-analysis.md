# WAV decode shape enum boundary analysis

Issue #274 slice: `wav-decode-shape-enum` group (8 Kani proofs) extending
`decode_samples` coverage to a bounded channel/frame shape grid.

## 1. 対象 seam

`crates/al-media/src/wav.rs` の `decode_samples(fmt, data)`:

1. `sample_layout(fmt)` → `validate_wav_sample_layout` で
   format_tag/bits_per_sample/channels/sample_rate/block_align/byte_rate
   の受理判定（error 優先順位: unsupported → zero channels →
   block_align → byte_rate → mid-frame）
2. `data.len().is_multiple_of(block_align)` で frame alignment 検査
3. `chunks_exact(bytes_per_sample)` で width/format_tag dispatch
   （u8 / s16le / s24le / s32le / f32le / f64le）
4. per-sample oracle 変換 → `Vec<f64>` 組立、`DecodedAudio` 相当の
   `sample_format`/`codec` metadata

本 slice はこの seam を **channels×frames の bounded shape 列挙**で
閉じる。fmt field は全て concrete であり、symbolic なのは data byte
（8 値 alphabet）のみ。

## 2. symbolic fmt を断念した経緯（timeout 実測）

当初 slice は symbolic fmt field を持つ `decode_samples` を対象に
設計したが、以下の 4 構成 + 2 solver variant の全てが 600 秒
（最後の 2 件は 300 秒 cap）budget 内に完走しなかった:

| 構成 | domain | 結果 |
| --- | --- | --- |
| v1 accept+fault 2 proof | layout 8 variant × ch{1,2} × fr{1,2} × rate 4値、symbolic data_len | 600s timeout ×2（~5.3GiB RSS） |
| v2 8 proof | per-layout concrete tag/bits/width × ch{1,2} × fr{1,2} × rate 4値、symbolic data_len | u8 600s timeout（~4.4GiB RSS） |
| v3 8 proof | per-layout concrete layout × ch{1,2} × rate 4値、**concrete data_len=4×width** | u8 600s timeout（~4.4GiB RSS） |
| v3 + bitwuzla | v3 と同 domain、`#[kani::solver(bitwuzla)]` | 300s timeout |
| v3 + bitwuzla + assume | v3 domain + `kani::assume` で channels≠0・block_align=ch・byte_rate=rate×ba を仮定 | 300s timeout |

共通する blocker は `is_multiple_of(block_align)` の **symbolic
除数**である。fmt の channels/sample_rate を symbolic にすると導出
block_align/byte_rate も symbolic となり、Ok 経路上の除算そのものが
solver の分岐爆発を起こす。`kani::assume` で整合条件を与えても
除算は Ok 経路に残るため error 分岐の刈り込みだけでは不足し、
cadical・bitwuzla の双方で timeout した。symbolic fmt field による
`decode_samples` 統合の全域化は現行 budget では infeasible と判断
した。

## 3. 採用 domain: bounded shape 列挙（layout-major）

fmt は全て concrete（format_tag/bits_per_sample/channels/
sample_rate=48000、block_align=channels×width、byte_rate=48000×
block_align を整合導出）。symbolic なのは 32 byte storage の data
byte のみ（`symbolic_wav_stream_storage`、8 値 alphabet）。

shape grid: channels{1,2,3,4} × frames{1,2,3,4} のうち
channels×frames≤4 の 7 shape を 2 群に分割

- le3 群（channels×frames≤3、計 11 sample decode）:
  (1,1) / (1,2) / (2,1) / (1,3) / (3,1)
- eq4 群（channels×frames=4、計 8 sample decode）:
  (1,4) / (4,1)

（(2,2) は `wav-pcm-stream-order` group の 6 proof が既に所有する
ため本 group では除外）

上限 channels×frames≤4 の根拠: 最大 layout width=8 byte のため
data_len=channels×frames×width≤32 byte が必要であり、手動展開の
32 byte symbolic storage に収まる範囲がこの grid である。
channels×frames>4 の shape（例: 2ch×3frame、3ch×2frame、
3ch×3frame）は f64 layout で 32 byte を超えるため本 slice の
residual とする。

### shape-major → layout-major への再転換（RSS 実測）

第 1 形態は shape-major 8 proof（1 proof が `SHAPE` を固定し
`SYMBOLIC_SUPPORTED_LAYOUTS` 全 6 layout を `enumerate` で直列
decode）だった。canary/post-revert とも全 proof が 600 秒以内に
`VERIFICATION:- SUCCESSFUL` を返したが、peak RSS が 4 GiB 予算を
超過した:

| shape-major proof | channels×frames | peak RSS |
| --- | ---: | ---: |
| mono_frames1 | 1 | 4 083 612 KiB（約 3.89 GiB、予算内） |
| stereo_frames1 | 2 | 5 505 852 KiB（約 5.25 GiB） |
| mono_frames3 / 3ch_frames1 | 3 | 約 6.93 GiB |
| mono_frames4 / 4ch_frames1 | 4 | 約 8.42 GiB |
| fault（reject のみ） | - | 766 352 KiB（約 0.73 GiB） |

`docs/specs/formal-verification-boundary.md` の Required local
proof 予算（1 proof 10 分以内・peak memory 4 GiB 未満）に従い、
shape-major 形態は採用せず layout-major へ再設計した。RSS は
1 proof あたりの decode 呼出 sample 数（channels×frames）に
ほぼ線形で、6 layout 直列が固定費と乗算項を積み上げることが
実測で確認できた。

最終形は 1 proof = 1 layout × shape 群とし、oracle dispatch を
layout_idx で monomorphic に固定する（`wav-pcm-stream-order` と
同じ構造）。le3 群は 1 decode あたり最大 3 sample、eq4 群は
最大 4 sample で、いずれも stream-order proof（4 sample・約
0.6 GiB）と同程度の cost に収まる設計である。

## 4. proof 一覧（13 harness）

| proof | domain | 期待 |
| --- | --- | --- |
| `wav_decode_samples_shape_{width8,width16,width24,width32,float32,float64}_le3_bounded_exact` | 1 layout × le3 5 shape（(1,1)(1,2)(2,1)(1,3)(3,1)） | Ok、per-bit oracle |
| `wav_decode_samples_shape_{width8,width16,width24,width32,float32,float64}_eq4_bounded_exact` | 1 layout × eq4 2 shape（(1,4)(4,1)） | Ok、per-bit oracle |
| `wav_decode_samples_shape_fault_bounded_exact` | ch3×fr1 × 6 layout × 1 byte truncate（3×width−1 byte） | `Malformed("data chunk ends mid-frame")` reason exact |

unwind: shape proof は 24（f32 widen oracle の bit loop 22 iter が
上限）、fault proof は 32（mid-frame reason の `assert_eq!(String,
&str)` が呼ぶ memcmp が 25 byte を byte-wise に走査するため
26 iter 以上が必要）。

fault proof の新規 edge: block_align=3×width の**奇数 frame サイズ**
で 1 byte truncate が必ず mid-frame になることを全 6 layout で照合
する。stream-order の stereo ba=2×width（偶数）とは異なる剰余構造。
同 shape の full data 受理は shape proof が同一 domain で所有する
ため、fault proof は reject 経路のみに絞り oracle 評価を含まない
（初版は full+truncate の 12 decode 呼出で peak RSS 約 7.65 GiB を
実測し、accept 側を shape proof へ委譲して slim 化した）。

unsupported fmt の decode_samples 統合拒否を proof 化しようとした
経緯: production の `into_media_error` が `format!("unsupported WAV
encoding: format_tag={} bits={}")` で String reason を構築するため、
`decode_samples` の呼出自体が fmt 機構を必ず踏む。当初は 2 variant
（(1,12)/(6,16)）合算の 1 proof で reason exact 照合を試み 600 秒
budget を超過（peak RSS 約 4.6 GiB）。variant ごとの 2 proof +
variant レベル照合へ分割しても単独 proof が 600 秒で timeout した
（production format! が irreducible cost）。unsupported fmt の
decode_samples 統合拒否は現行 budget では infeasible と判断し、
本 group から外して residual/NotRun とした。受理判定の全域は
`wav_pcm_layout_validation_exact` が所有し、reason text は native
test `sample_layout_preserves_error_precedence_and_text` が所有する。

## 5. oracle

- `assert_decode_samples_layout_shapes(layout_idx, shapes)`:
  `SHAPE_LE3`/`SHAPE_EQ4` の (channels, frames) を回し、各
  iteration で `SYMBOLIC_SUPPORTED_LAYOUTS[layout_idx]` の concrete
  (tag,bits,width) から fmt を構成して `decode_samples` を呼ぶ。
- `assert_shape_layout_decode(layout_idx, format_tag, width, data,
  decoded, expected_samples)`: `shape_layout_expectation` で
  `SampleFormat` と codec 文字列を layout_idx から導出し、
  `expected_shape_layout_sample_bits` で sample ごとの期待 bit
  pattern を独立 oracle から計算、`decoded.samples[i]` の f64 bit
  pattern と照合。f32 NaN は payload/sign residual を許容し
  `wav_pcm_f64_bits_are_nan` で判定。u8/s16/s24/s32/f64 は
  `wav_stream_byte`/`expected_wav_pcm_*` helper を使用。

## 6. mutation 検証計画

`s16` dispatch の byte order を `[raw[0], raw[1]]` → `[raw[1], raw[0]]`
へ反転する production mutation を加え、s16 layout を decode する
`width16_le3`/`width16_eq4` の 2 proof が `VERIFICATION:- FAILED`
で検出することを確認する（他 layout の proof は dispatch arm が
無変更のため Pass のまま）。byte-for-byte revert 後に 13/13 Pass
を再確認。

## 7. residual（正直な境界）

- unsupported fmt の decode_samples 統合拒否（`into_media_error`
  の format!-構築 String reason が solver budget 超過を 2 構成で
  実測。受理判定は validation_exact、reason text は native test が
  所有）
- fmt 全 bit pattern（`wav_pcm_layout_validation_exact` が受理判定
  単体の全域を所有済みだが、decode_samples 統合の全域は未証明）
- channels×frames>4 の shape、channels≥5、frames≥5
- symbolic fmt field（§2 の timeout 実測により現行 budget では
  infeasible）
- symbolic/arbitrary-length data、全 256 値 byte domain
  （alphabet 8 値に限定）
- decode_wav/read_wav_range の parser whole-call integration
- writer encode/round-trip、diagnostics、I/O、allocation、
  public API no-panic

WAV-PCM-CONV-007 の overall verdict は NotRun のまま。
