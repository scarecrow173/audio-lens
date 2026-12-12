# WAV decode_samples shape enum wide domain boundary analysis

Issue #274 slice: `wav-decode-shape-enum-wide` group（6 Kani
proofs）で `decode_samples` の bounded channel/frame shape 列挙を
`channels×frames≤4` grid から `channels×frames≤6` grid へ拡張する。
slice19（`evidence/al274-wav-decode-shape-enum-proof/`、PR #430）が
residual として明示した「channels×frames>4 の shape・channels≥5・
frames≥5」を対象にする。merge 済みの MP4 同型 slice
`mp4-pcm-decode-shape-enum-wide`（`evidence/al274-mp4-pcm-decode-
shape-enum-wide/`、PR #434）と同じ wide shape 群・同じ layout-major
構造を WAV seam へ適用する。

## 1. slice 選定の経緯

coverage matrix の残 Required/NotRun を走査した。WAV-PCM-CONV-007
の残件のうち bounded/enumerated で成立するのは shape enum の
product>4 領域だけである。根拠:

- `wav-decode-shape-enum`（13 proof、PR #430）の post-revert 実測は
  計 438642 ms・max RSS 764776 KiB で、4 GiB budget に対して
  約 18% の余裕がある。shape proof 個別は約 19〜58 秒・約
  0.63〜0.73 GiB で、同じ proof 形状のまま shape 数を増やす拡張は
  cost 的に最も成立しやすい残件である。
- MP4 側の同型拡張 `mp4-pcm-decode-shape-enum-wide`（6 proof）は
  post-revert 計 605869 ms・max RSS 1609856 KiB（budget の約
  38%）で成立済みであり、product 5..=6 の 6 shape が実用予算内に
  収まることが実測で確認されている。
- 対照的に symbolic fmt field を持つ `decode_samples` 全域化は
  slice19 が 5 構成で 600 秒 budget 超過を実測し
  （`is_multiple_of(block_align)` の symbolic 除数が根本原因）、
  unsupported fmt の decode_samples 統合拒否も `into_media_error`
  の format!-構築 String reason が solver budget を超えることを
  2 構成で実測済みである。いずれも再挑戦しない。
- 任意長/大容量 stream・parser whole-call integration・writer/
  round-trip・diagnostics/I/O/allocation・公開 API 全体 no-panic・
  fmt 全 bit pattern・symbolic data length・全 byte domain は
  設計境界外または measured-infeasible residual。
- WAV-ROUNDTRIP-010 の残件（任意 channel/frame 数・任意長・
  symbolic fmt・whole-call）は別 Property の seam であり、
  1 slice 1 seam の既存粒度に倣い本 slice は WAV-PCM-CONV-007 の
  decode shape enum のみを対象にする。

## 2. 対象 seam（slice19 と同一）

`crates/al-media/src/wav.rs` の production `decode_samples(fmt,
data)`（proof-only 置換なし）:

1. `sample_layout(fmt)` → `validate_wav_sample_layout` で
   format_tag/bits_per_sample から `WavSampleLayoutKind` を解決し、
   channels/sample_rate/block_align/byte_rate の整合を検査
   （非零 channels・`block_align == channels × bytes_per_sample`・
   `byte_rate == sample_rate × block_align`。channels の上限は
   なく、channels=5/6 は整合 fmt で受理される）
2. `data.len().is_multiple_of(frame_bytes)`（frame_bytes =
   block_align）で mid-frame 拒否
3. `data.chunks_exact(bytes_per_sample)` で wire 順の sample 列を
   `Vec<f64>` へ生成し、width/format_tag dispatch で
   `decode_wav_pcm_*_sample` helper を呼ぶ
4. `(SampleFormat, codec, samples)` を返す

本 slice が所有するのは Ok 経路の bounded shape 列挙である。
mid-frame 拒否の fault proof は `wav-decode-shape-enum` group が
所有し、受理判定単体の全域は `wav_pcm_layout_validation_exact`
が所有する。本 group は production `decode_samples` を直接呼び、
独立 oracle と照合する（oracle 契約は slice19 で確立済み）。

## 3. 採用 domain: bounded shape 列挙 wide 群（layout-major）

既存 grid は channels{1,2,3,4}×frames{1,2,3,4} のうち
channels×frames≤4 の 8 shape をカバーする（le3 群 5 shape +
eq4 群 2 shape + (2,2) は `wav-pcm-stream-order` が所有）。
本 slice は product 5..=6 の 6 shape を新群 `wide` として追加する:

- wide 群（channels×frames ∈ {5,6}、1 decode あたり最大 6
  sample）: (1,5) / (5,1) / (1,6) / (6,1) / (2,3) / (3,2)

この 6 shape と既存 8 shape の合併は、channels≤6・frames≤6・
channels×frames≤6 を満たす全 14 (channels,frames) 組を網羅する
（product≤6 の格子が完結する）。channels≥7 または frames≥7 は
product≥7 を要求するため residual に残る。product>6 の内部形状
（例: (2,4)=8・(3,3)=9・(4,2)=8）は channels≤6・frames≤6 の
範囲内でも未証明のままである。

fmt は slice19 と同じく全て concrete（format_tag/bits_per_sample
は layout ごとに固定、channels/frames は shape ごとに concrete、
sample_rate=48000、block_align=channels×width・byte_rate=
48000×block_align を整合導出）。channels≤6・width≤8 のため
block_align≤48・byte_rate≤2,304,000 で u16/u32 に収まる。
validate_wav_sample_layout に channels 上限はなく、整合する
concrete fmt は全 shape で受理される。data は 8 値 alphabet の
symbolic byte 列で、channels×frames×width（最大 48 byte）を
slice する。symbolic fmt field・symbolic data length は
slice19 が measured-infeasible を確定したため対象外のまま。

storage 制約: 既存 `symbolic_wav_stream_storage`（32 byte）は
product≤4 の最大需要 f64×4 sample=32 byte に合わせたサイズで、
wide の f64×6 sample=48 byte を収められない。wide 専用に
`symbolic_wav_stream_storage_wide`（24 byte、layouts 0..=4 の
最大需要 width≤4×6 sample=24 byte を収める）と
`symbolic_wav_stream_storage_wide_f64`（48 byte、layout 5 の
8×6=48 byte 需要）の 2 関数を追加する。いずれも既存と同じ
8 値 alphabet selector を明示要素展開で構成し、初期化 loop を
持たない（`for` による selector→byte 変換 loop は unwind 予算を
消費するため使わない）。上限は task 契約の 48 byte を超えない。
既存 proof の storage・domain・unwind は一切変更しない（既存
proof の symbolic 入力を増やすと記録済み cost が変わるため）。
helper は `assert_decode_samples_layout_shapes` の本体を
`storage: &[u8]` を取る `_in_storage` variant へ移し、既存
wrapper は 32 byte storage を渡す薄い委譲として残す — 既存
12 shape proof + fault proof の harness 本体は無変更。

layout-major 構造（1 proof = 1 layout × wide shape 群、shape を
proof 内で直列 decode）は slice19 と同一であり、shape-major は
slice19 の RSS 実測（channels×frames=4 で peak RSS 約 8.4 GiB、
channels×frames=2 で約 5.5 GiB）で 4 GiB 予算超過が確認済みの
ため採用しない。

## 4. proof 一覧（6 harness、新規 group
`wav-decode-shape-enum-wide`）

| proof | domain | 期待 |
| --- | --- | --- |
| `wav_decode_samples_shape_wide_width8_bounded_exact` | layout 0（PcmU8, width1）× wide 6 shape | Ok、per-sample oracle、SampleFormat/codec label |
| `wav_decode_samples_shape_wide_width16_bounded_exact` | layout 1（PcmS16, width2）× wide 6 shape | 同上 |
| `wav_decode_samples_shape_wide_width24_bounded_exact` | layout 2（PcmS24, width3）× wide 6 shape | 同上 |
| `wav_decode_samples_shape_wide_width32_bounded_exact` | layout 3（PcmS32, width4）× wide 6 shape | 同上 |
| `wav_decode_samples_shape_wide_float32_bounded_exact` | layout 4（Float32, width4）× wide 6 shape | 同上（NaN は分類のみ） |
| `wav_decode_samples_shape_wide_float64_bounded_exact` | layout 5（Float64, width8）× wide 6 shape | 同上 |

各 proof は既存 `assert_decode_samples_layout_shapes_in_storage`
を wide storage と `SHAPE_WIDE` で呼び、oracle ロジックは既存
shape proof と同一経路を共有する（`shape_layout_expectation`・
`expected_shape_layout_sample_bits`・`assert_shape_layout_decode`
は無変更）。

unwind は proof ごとに 24 を維持する。支配的 loop は shape 反復
6・decode 内 `chunks_exact` sample 反復 ≤6・assert 照合 loop ≤6・
oracle 内 bit loop（整数は position≤4×bit 8、f32 widen oracle は
`for bit in 1..23` の 22 反復）で、いずれも 24 未満。canary で
unwinding assertion の非発火を実測して確定する。

## 5. cost 見積もりと計測計画

slice19 post-revert 実測: 13 proof 合計 438642 ms・max RSS
764776 KiB（最遅は width8_eq4 の 58338 ms、最大 RSS は fault の
764776 KiB）。shape proof は 1 proof あたりの decode sample 数が
le3 群 11・eq4 群 8 に対し、wide 群は 6 shape の product 合計
34 で約 3〜4 倍。oracle は既存と同一で、f64 は wire bit 組立の
み（bit loop なし）、f32 は widen oracle の 22 反復 bit loop を
sample ごとに持つ。error 系の reason memcmp（fault proof の
unwind 32 根拠）を持たない shape 群のため、MP4 wide と同様に
cost 構造は別系統である。

storage の symbolic byte 数は alphabet selector u8 数に比例し、
layouts 0..=4 は 24 byte・layout 5 は 48 byte に留まる
（既存 shape proof は全 layout で 32 byte を使用）。

計測計画: まず最重量候補 3 proof（`width32`・`float32`・
`float64` — 整数最大 width・f32 widen oracle・最大 storage の
3 系統をカバー）を `AL_KANI_HARNESSES` subset で canary 実行し、
RSS/時間を実測する。4 GiB budget・600 秒 per-harness budget を
超える場合は domain を縮小（例: product 5..=6 の部分集合、または
layout 分割の再設計）して再 canary し、実測値を証拠化する。
feasible と判明した場合のみ全 6 proof の pre-mutation lane・
mutation lane・post-revert canonical lane を実行する。

## 6. mutation 検証（計画）

slice19 と同じ semantic mutation（production `decode_samples`
の s16 dispatch byte order 反転、`[raw[0], raw[1]]` →
`[raw[1], raw[0]]`）を適用する。wire byte の位置対応を直接反転
させる composition-layer mutation であり、wide domain でも
oracle が機能することを実証する。検出は s16 を decode する
`wav_decode_samples_shape_wide_width16_bounded_exact` のみが
担い、他 5 proof（u8/s24/s32/f32/f64 は当該 dispatch arm を
通らない）は Pass のまま — slice19 と同じ検出パターンを期待
する。byte-for-byte revert を sha256 で検証する。

## 7. residual（正直な境界）

- channels×frames>6 の shape（channels≥7・frames≥7 を含む。
  product≤6 grid は本 slice で完結するが、(2,4)=8・(3,3)=9・
  (4,2)=8 等の product>6 内部形状は未証明）
- fmt 全 bit pattern・unsupported fmt の decode_samples 統合
  拒否（format! 構築 reason が solver budget 超過を slice19 で
  実測）・symbolic fmt field（is_multiple_of の symbolic
  block_align 除数で solver timeout を実測）・symbolic data
  length・任意長/大容量 stream への一般化
- data byte の全 256 値 domain（alphabet 8 値に限定）
- wide shape における mid-frame/truncate 拒否の個別網羅
  （fault proof は 3ch frames1 奇数 block_align の 1 byte
  truncate のみを所有。任意 shape の truncation reject は
  `data length/frame alignment の任意長・任意 shape への
  一般化` の residual に含まれる）
- decode_wav/read_wav_range の parser whole-call integration・
  chunk scan/parser integration whole-call
- writer encode/round-trip・diagnostics・I/O・allocation・
  公開 API 全体 no-panic・f32 NaN の符号・payload・quiet bit
  同一性
- WAV-ROUNDTRIP-010 の同型 shape 拡張は別 Property・別 slice の
  対象

WAV-PCM-CONV-007 の overall verdict は Required/NotRun のまま。
