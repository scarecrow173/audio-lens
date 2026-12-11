# WAV PCM decode_samples stream-order selective exact proof の検証境界

対象は Issue #274 の WAV-PCM-CONV-007 のうち、production `decode_samples`
（`crates/al-media/src/wav.rs`）が PCM data bytes を `Vec<f64>` samples へ
展開する合成 seam である。本書は実装前に確定した境界である。chunk scan、
fmt/data layout、range plan、writer encode、公開 API whole-call、parser
integration、AVI、MP4 はこの slice の保証に含めない。

## 0. slice 選定の経緯

coverage matrix 監査の結果、残 Required/NotRun のうち C6（MP4-PCM-EXTRACT-007）
以外で budget 内に前進できる最小 coherent slice として、WAV `decode_samples`
の stream-order 合成を選んだ。根拠は次の通り。

- WAV-PCM-CONV-007 の scalar proof（`wav_pcm_integer_sample_width8/16/24/32_exact`、
  `wav_pcm_float32/64_sample_exact`）は per-sample 変換 helper の全 bit pattern
  正しさを所有するが、それらを `chunks_exact(bytes_per_sample)` loop と
  `bytes_per_sample`/`format_tag` dispatch で連結する `decode_samples` 合成には
  local proof がなかった。出力 `samples[i]` が wire 上の `i * bytes_per_sample`
  バイト位置の独立 oracle と一致すること、frame 境界（`block_align` 倍数）を
  満たさない入力が mid-frame error になることは未検査だった。
- MP4 側では同型の合成として `mp4_decode_pcm_*_stream_order_*` 6 proof が
  `mp4-pcm-decode` group で Pass 済みであり、WAV 側の対応 coverage が欠けて
  いた。MP4 と同じ stereo 2 frame（4 samples）の bounded shape を採用する。
- AVI-PCM-005 の残件（float conversion 全域・任意 channel/frame 一般化）や
  WAV-ROUNDTRIP-010 の残件（公開無変換転送 API）は任意長・動的 Vec・未実装
  API を要し、C6 len65+ と同じく現 proof shape/budget では証明不能な領域で
  ある。これらは NotRun のまま正直に記録し、本 slice では手を付けない。
- coverage ledger 上の残り Required/NotRun を全件再監査した結果、budget 内で
  独立 oracle と照合できる bounded 合成は本件が最小の coherent 単位である。

## 1. Property と製品リスク

WAV PCM decode は `decode_wav`/`read_wav_range` が構築する `samples: Vec<f64>`
の唯一の production 生成経路である。`decode_samples` の合成を誤ると、sample
順序の入れ替わり、frame/channel の interleave ずれ、width dispatch の取り違え
（例: `format_tag==1` と `3` の width4 分岐）、mid-frame 受理が起き、解析結果の
全 sample 値が壊れる。scalar helper が正しくても合成層で順序・境界を誤れば
出力は誤るため、この層は独立した検査対象である。

この slice が所有する Property は次の 1 つである。

**WAV-PCM-CONV-007 decode stream-order。** 固定 stereo（channels=2）・
2 frame（4 samples）の symbolic PCM stream について、production
`decode_samples` が返す `samples[i]` が、wire の `i * bytes_per_sample`
バイト位置を独立 oracle（`expected_wav_pcm_*` 系、scalar proof と共有する
proof-local oracle）で復号した値と一致し、`sample_format`/`codec` が宣言
layout と一致し、frame 境界を 1 バイト欠いた入力が `Err` になる。

具体的には次を 6 layout で証明する。

- PCM u8（format_tag=1, bits=8, 1 byte/sample）
- PCM s16le（format_tag=1, bits=16, 2 bytes/sample）
- PCM s24le（format_tag=1, bits=24, 3 bytes/sample）
- PCM s32le（format_tag=1, bits=32, 4 bytes/sample）
- IEEE float32（format_tag=3, bits=32, 4 bytes/sample、f64 へ widen）
- IEEE float64（format_tag=3, bits=64, 8 bytes/sample、bitcast）

proptest は引き続き executable production oracle/regression lane であり、
local proof の代替にも local proof の重複証明にもしない。proof は chunk scan、
fmt/data layout 導出、range plan、writer encode、公開 API whole-call、
diagnostics、I/O、allocation 一般、任意長 stream を証明済みとみなさない。

## 2. exact input domain

入力は production `FmtChunk` の fixed scalar field と data byte 列だけである。

- `fmt`: 各 proof で 1 layout に固定した valid declaration。
  `channels=2`、`sample_rate=48_000`、`block_align = 2 * bytes_per_sample`、
  `byte_rate = 48_000 * block_align`、`format_tag`/`bits_per_sample` は layout
  対応値（上記 6 組）。`validate_wav_sample_layout` の受理条件を満たす
  representative であり、fmt field の symbolic 化は `wav_pcm_layout_validation_exact`
  が所有するため本 slice では行わない。
- `data`: `4 * bytes_per_sample` バイト（stereo 2 frame = 4 samples）の
  symbolic byte 列。各バイトは 8 要素 alphabet
  `[0x00, 0x01, 0x7f, 0x80, 0xfe, 0xff, 0x55, 0xaa]` への `selector & 7` 写像で
  生成する。alphabet は `mp4_decode_pcm_*_stream_order_*` と同一で、stream-order
  合成の位置対応を bounded cost で検査するための domain である。per-sample の
  全 bit pattern 正しさは scalar proof が所有し、本 slice はそれを再証明しない。

storage は最大 32 byte（f64 layout の data_len）の symbolic 配列を 1 本生成し、
各 proof は先頭 `4 * bytes_per_sample` バイトを slice として使う。使用しない
末尾 byte は symbolic だが decode 経路から読まれない dead variable であり、
MP4 stream-order proof の shared storage と同じ構成である。

## 3. 証明する性質

各 proof は次を `assert_eq!`/`assert!` で証明する。

1. `decode_samples(&fmt, data)` が `Ok` を返し、`sample_format` が宣言 layout の
   `SampleFormat`、`codec` が `kind.codec()` の文字列と一致する。
2. `samples.len() == 4`。
3. 各 `i in 0..4` について、`data[i*WIDTH..(i+1)*WIDTH]` を独立 oracle で復号した
   期待値と `samples[i]` が一致する。
   - 整数 layout: `Some(expected_f64.to_bits())` を返す oracle。
     `expected_wav_pcm_u8_sample`（u8）または `expected_wav_pcm_signed_le_sample`
     （s16/s24/s32）の f64 値の bit 表現と `samples[i].to_bits()` を照合する。
   - float32: non-NaN 入力は `expected_wav_pcm_f32_widened_non_nan_bits` の
     f64 bit と一致、NaN 入力は `wav_pcm_f64_bits_are_nan` で NaN class を照合
     （scalar proof と同じ分類）。
   - float64: `expected_wav_pcm_f64_wire_bits` と `samples[i].to_bits()` の
     完全一致（`f64::from_le_bytes` は bitcast で NaN payload も保存される）。
4. `decode_samples(&fmt, &data[..data.len()-1])` が `Err` を返す。
   `4*WIDTH - 1` は `block_align = 2*WIDTH` の倍数でないため mid-frame error
   になることを確認する（frame 境界 guard の production 接続）。

`expected_*` oracle は既存 scalar proof と共有する proof-local 実装であり、
production truth を迂回する proof-only implementation ではない。比較は
`f64` 値ではなく `to_bits()` で行い、float の NaN class は専用判定に分ける
（MP4 float stream-order proof と同じ構成）。

## 4. production への接続条件

1. production `decode_samples`・`sample_layout`・`validate_wav_sample_layout`・
   per-width decode helper が唯一の seam であり、harness は `decode_samples` を
   直接呼ぶ。fmt 構築は `validate_wav_sample_layout` 受理条件を満たす固定値で、
   layout 分類 logic を proof 内へ複製しない。
2. `decode_samples` の呼び出し側（`decoded()` → `decode_wav`/`read_wav_range`）
   の chunk 走査・data slice 抽出・range plan は本 proof の対象外であり、
   それらの接続は既存の range/chunk-scan proof と parser oracle が担う。
3. `cfg(kani)` による製品置換、fmt/alloc/IO stub、proof 専用の不自然な抽象化、
   任意の `kani::assume` input narrowing は使わない。unwinding assertions は
   有効のままとし、loop bound を外さない。

## 5. 検証しない領域

この slice の local proof は次を証明しない。

- 任意長・任意 channel 数・任意 frame 数の stream（bounded stereo 2 frame のみ）。
- data byte の全 256 値 domain（alphabet 8 値に限定。全 bit pattern は scalar proof の領域）。
- fmt field の symbolic 化・不正 layout・error precedence（`wav_pcm_layout_validation_exact` の領域）。
- `decode_wav`/`read_wav_range`/`decoded()` の whole-call、chunk scan、RIFF/fmt/data
  chunk layout、range plan、WAV writer encode/decode round-trip。
- diagnostics、I/O、allocation 一般、公開 API 全体 no-panic。
- MP4/AVI の対応 seam、WAV-ROUNDTRIP-010 の公開無変換転送 API（未実装）。

これらは residual NotRun scope として ledger と PR に残す。

## 6. runtime/proptest 接続

既存 WAV proptest（`formal_wav.rs`）と deterministic test は弱めない。
`decode_samples` の per-layout 変換は既に `decode_samples_uses_*_helpers_*`
deterministic test が固定値で観測しており、本 proof はその bounded exhaustive
層を追加する。lease 外 test file は変更しない。

## 7. runner と予算

runner に `wav-pcm-stream-order` group を追加し、6 proof を漏れなく選択する。
既存 env-detect、WSL mirror、per-harness sequential execution、timeout
semantics、elapsed ms、raw log、`/usr/bin/time -v` max RSS、verdict schema、
fail-closed、group/subset 排他、既定全件挙動は変えない。

`AL_KANI_TIMEOUT_MS=600000` を canonical budget とし、1 proof 10 分以内・
ピーク RSS 4 GiB 未満を設計予算とする。timeout/Fail の場合は、solver 設定
だけで帳尻を合わせず、exact decomposition または Required NotRun/Fail の
事実を記録する。legacy timeout proof を含む全件 lane はこの slice の必須
検証にしない。

## 8. mutation plan

Able to Fail 証拠として、semantic mutation を 1 つ入れる。採用したのは
production `decode_samples` の s16 dispatch を
`decode_wav_pcm_s16_sample([raw[0], raw[1]])` から
`decode_wav_pcm_s16_sample([raw[1], raw[0]])` へ変える byte-order 反転
mutation である。scalar width16 proof は helper を直接呼ぶため検出できず、
本 slice の stream-order width16 proof だけが `samples[i]` の位置対応の
崩れを検出する設計である。期待は `wav-pcm-stream-order` lane が exit 1 /
verdict `fail` / 対象 harness `VERIFICATION:- FAILED` になることである。
診断的 mutation、runner error、harness compile error、別 proof だけの失敗は
検出証拠にしない。確認後は保存した byte-for-byte copy で復元し、hash が
一致することを確認して post-revert canonical lane を再実行する。

## 9. RF 還元判定

WAV PCM decode の sample ordering/interleave contract は汎用化候補である。
ただし現行契約には AudioLens の `Vec<f64>` native-scale samples、u8 offset
binary、24bit sign extension、float32→float64 widening、frame 境界 guard が
結び付く。本 slice では Ruviform 側ファイルや Issue を変更せず、候補と理由を
PR 本文へ記録する。ruviform#1015 の重複起票はしない。
