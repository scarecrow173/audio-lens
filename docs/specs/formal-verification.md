---
id: "SPEC-034FormalVerification256"
type: "spec"
status: "proposed"
title: "formal verification (D 層) 導入: Property 起点の手法選択と WAV codec / MP4・AVI container 標的 (Issue #256)"
created: "2026-11-20"
updated: "2026-12-04"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/256"
  changes:
    added:
      - type: "file"
        path: "crates/al-media/tests/formal_wav.rs"
      - type: "file"
        path: "crates/al-media/tests/formal_containers.rs"
      - type: "file"
        path: "tools/run-formal-kani.mjs"
      - type: "doc"
        path: "docs/specs/formal-verification.md"
      - type: "dir"
        path: "evidence/al256/"
    modified:
      - type: "file"
        path: "crates/al-media/Cargo.toml"
      - type: "file"
        path: "mise.toml"
      - type: "file"
        path: ".agents/skills/verify-audio-lens/SKILL.md"
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on: []
  blocks: []
  supersedes: []
  superseded-by: []
  related: []
  refines: []
  refined-by: []
  derives-from: []
  derived-by: []
  verifies: []
  verified-by: []
  references: []
  defers: []
  deferred-by: []
---

# formal verification (D 層) 導入: Property 起点の手法選択と WAV codec / MP4・AVI container 標的

Issue #256。検証環境の理想形(`.devin/verify-env-survey/synthesis.md`
§1)が置く 7 層のうち、D 層は「高コストバグ領域への形式的検証」
を担う。本文書は D 層の設計(器の選択規則)と、第 1 標的
WAV codec・第 2 標的 MP4/AVI container parse の現行検証構成・bounds・
assumptions・coverage 記録をまとめた正本である。実行記録
(コマンド・exit code・verdict 表・変異 fail 証拠)は
`evidence/al256/` の台帳が持つ。

なお、POLICIES.md §6 が採用する Property 起点の方針では、proptest、
Kani、TLA+、Lean は固定された昇格路ではなく、Property・保証種別・
実行予算に応じて選ぶ補完的な手法である。Issue #274 における検証境界の
正本は `docs/specs/formal-verification-boundary.md`、現行 registry と
Property/cost の照合正本は `evidence/al274-kani-coverage-matrix/` である。
現行の canonical harness は 125 件、その内訳は 106 local proof
(Pass evidence)と 19 legacy inventory、spike excluded は 12 件、正規
proptest は 14 件、WAV/MP4/AVI parser oracle を含む deterministic regression は 22 件である。
本文書は Property ごとの詳細な旧来仕様と設計経緯を保持するが、実行分類、
保証種別、未証明 scope、cost comparability は boundary spec と coverage
matrix に従う。文書責務の全面再構成は audio-lens#278 に残す。

## WAV-FMT-005 / WAV-WRITER-009 selective local boundary

`wav-fmt` は production の `wav_chunk_role` と `wav_required_chunks` を検証する。
全 tag/presence/body length と、固定 16 byte fmt prefix・全 u64 data extent が対象である。
重複、fmt size 下限/上限、presence、zero channel/rate、固定 prefix の全 field を含む。
data extent/frame alignment は既存 `WavDataLayout` の別境界であり、この proof へ含めない。
fmt/data の両順序は role の相手側 presence 非依存と公開 parser oracle で確認する。

`wav-writer-structure` は全 5 encoding・全 u16 channels・全 u32 sample rate の
parameter/header と、全 u64 data length の finish/padding を検証する。
固定 44 byte header の wire fields、placeholder、overflow、backpatch size を含む。
patch offset 4/40 と実際の出力 bytes の接続は native wire oracle で補完する。

両 Property の Required selective local assurance はこの境界で判断する。
whole-call/end-to-end symbolic proof、dynamic arbitrary length、任意回数の loop、
diagnostics、I/O、allocation、公開 API 全体 no-panic は Deferred/未証明領域である。
WAV-PCM-CONV-007 overall と MP4/AVI の判断へ転用しない。
再実行、bound、mutation、cost、Sync Commit は
[WAV slice 証跡](../../evidence/al274-wav-selective-closure/verification.md)を参照する。
現行 106 member controlled pack は `controlled-assurance-pack-2026-12-09T19-34-42-250Z` で実測済みである。106/106 Pass、lane wall time 3119.432 s、observed attempt elapsed 3117.062 s、max observed proof RSS 4215860 KiB。過去の 85 member 測定とは集合と cache/lane 条件が違い、wall time の速度比には使わない。

## PCM の処理境界と assurance 判定

2026-12-04 の[境界判断](../../evidence/al274-assurance-boundary-decision/decision.md)では、
MP4-PCM-EXTRACT-007 の documented induction + parser oracle だけで overall Pass としない。
C1/C2/C5 の任意長合成の machine-checked theorem と production 対応を Required とし、
C1/C2 の独立モデルの帰納義務と C5 の整数算術サブ境界は Pass。任意長の production 合成が未取得のため overall NotRun を維持する。
既存 bounded proof と oracle の Pass はその宣言領域だけの保証である。

WAV・MP4・AVI には共通の処理契約を適用する。同一 PCM 形式の無変換転送ではサンプル語の全ビットを保存する。浮動小数点の精度変換では、signaling と quiet の両方を NaN として扱い、変換の各方向で NaN → NaN と既存の非 NaN 精度を要求する。精度変換で NaN の符号・payload・quiet bit の完全保存は Accepted residual とする。DSP・解析・再生の非有限値処理は各製品境界で規定する。[PCM の処理境界と NaN 契約](./formal-verification-boundary.md#pcm-の処理境界と-nan-契約)

WAV の本番 reader/range reader と writer の観測値 `0x7f800001 → 0x7ff8000020000000 → 0x7fc00001` は、二度の精度変換を経ても NaN を維持している。この値の変化を精度変換では許容し、無変換転送で起きた場合は不具合と判定する。旧 bit 同一性 assertion の Fail を保持し、WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 の現行 overall は Required/NotRun とする。既存 scalar proof と非 NaN proptest の Pass は宣言範囲に限る。CBMC の固定 NaN 表現による bit 一致は native の保証から除外する。[native 反例](../../evidence/al274-wav-nan-bits-proof/verification.md)・[Kani 診断](../../evidence/al274-native-kani-float-semantics/verification.md)

MP4 C2 の sample byte copy と AVI の first-audio `wb` 連結では、局所 proof が扱う形状で選択した PCM payload を照合する。現行の公開 WAV/MP4/AVI PCM 経路は数値サンプルを返すため、公開無変換転送は設計・接続検証ともに Required/NotRun である。[処理境界別 coverage matrix](../../evidence/al274-kani-coverage-matrix/coverage-matrix.md)

公開 WAV reader/range reader と Float32 writer、MP4 `fpcm` の両エンディアン、AVI の WAVEFORMATEX と複数 `wb` を固定ステレオ入力で照合する。正負の sNaN/qNaN と複数 payload に対し、整数ワイヤ語の指数部 all-one・仮数部 nonzero を変換ごとに確認する。非 NaN は ±0、subnormal、有限境界値、代表値、±∞ を期待ビットと照合し、WAV 縮小では ties-to-even・underflow・overflow を加える。この固定例の結果と、AVI の bounded proof の対象・実行結果は証跡に記録する。[NaN 分類の統合検証](../../evidence/al274-nan-classification-integration/verification.md)

## 器の選択規則

採用する規則は pstack `create-formal-verification-skill` の
「問いが器を選ぶ」である。テストは書いたケースだけを調べ、
形式的検証は宣言した範囲の全ケースを調べる。器はその範囲の形で
決まる。

| 問いの種類 | 器 | 本リポジトリでの使いどころ |
| --- | --- | --- |
| 実コードを生成入力で広く打つ(サンプリング+shrink) | proptest | parser/codec の round-trip・不変量のランダム検査。`cargo test` に載り追加 toolchain 不要 |
| 実コードが任意入力で性質を保つか(bounded 網羅) | Kani | parser/codec の任意入力安全・round-trip・算術の不変量。`cargo kani` でコードに直接かかる |
| 手順・イベントの悪い順序がありうるか(設計モデル) | TLA+ | job resume/cancel・staged publish の順序検査 |
| 全サイズで成立する証明が要る性質 | Lean 4 | 解析数学の不変量・baseline compare の決定性 — 文書化された promise に限る |
| 並行 interleaving(実コード・共有状態) | loom | RT 境界の lock-free 構造があれば。現状候補少なめ |

proptest、Kani、TLA+、Lean の間に固定の昇格順は設けない。proptest
は toolchain 追加なしに常時 `cargo test` で回る統計的 property
検査として残し、Kani は宣言した bound 内の網羅が必要で実行予算に
収まる Property に使う。状態機械やイベント順序は TLA+、全サイズの
数学的性質は Lean を検討する。各 Property の必要保証・粒度・境界・
実行予算は POLICIES.md §6 と Issue #274 の ledger に従って決める。

## 第 1 標的: WAV codec (`crates/al-media/src/wav.rs`)

第 1 標的には「破損がユーザーに届き、テストが届きにくい」契約を
持つ最強の対象を選ぶ。WAV codec は decode(`decode_wav`・
`wav_frame_count`・`read_wav_range`)と write(`WavWriter`)の双方
があり、同 encoding の再 encode が lossless という明示の往復契約
(wav.rs `WavEncoding` doc)まで揃う。layout 走査 `wav_layout` は
checked_add・範囲照合で任意入力への耐性を意図して書かれており、
その意図を検証対象として固定できる。`al-media` に `unsafe` は
存在しない。

### 検証する property(coverage 記録)

`crates/al-media/tests/formal_wav.rs` 一ファイルに proptest suite
と `#[cfg(kani)]` bounded proof harness を同居させる。

| property | 検証する契約 |
| --- | --- |
| `decode_wav_never_panics_on_arbitrary_bytes` | 任意 `&[u8]`(0..=4096B)で panic しない。返り値は `Ok` または `Err(MediaError)` のみ |
| `frame_count_and_range_reads_hold_the_contract` | `wav_frame_count`/`read_wav_range` も同じ no-panic 契約を持つ。layout 失敗なら全 read が失敗し、countable かつ decodable なら全 decode と frame 数・sample slice が一致する。countable だが decodable でない入力では全 read が失敗する |
| `writer_output_round_trips_losslessly` | 5 encoding × channels 1..=8 × 任意 rate × frames について、`WavWriter`→`decode_wav` が metadata(channels/rate/bits/sample_format/codec)と samples を正確に往復する(1..=3 分割 write 含む)。`wav_frame_count` と `read_wav_range` が書き出し layout と一致する |
| `writer_new_rejects_exactly_the_documented_invalid_params` | `WavWriter::new` が channels==0・rate==0・block_align/byte_rate overflow のときに限り失敗する |
| `write_samples_rejects_exactly_unaligned_lengths` | `write_samples` が frame 境界でない長さに限り失敗する |
| `mutated_or_truncated_headers_never_panic` | 有効 WAV の header field 上書き・任意位置 truncate で 3 read 入口が panic しない |
| `kani_proofs::decode_wav_never_panics_signed` | RIFF/WAVE signature を持つ 48B 入力で `decode_wav` が panic しない(al#274 で entry point × signature class に分割) |
| `kani_proofs::wav_frame_count_never_panics_signed` | 同入力で `wav_frame_count` が panic しない |
| `kani_proofs::read_wav_range_never_panics_signed` | 同入力 + u8 由来の任意 start/end で `read_wav_range` が panic しない |
| `kani_proofs::wav_reads_never_panics_unsigned` | signature を持たない入力で 3 read 入口が panic せず早期 reject する — signed 3 proof と合わせて全入力領域を網羅 |
| `kani_proofs::writer_round_trip_pcm_s16` / `_pcm_s24` / `_pcm_s32` / `_float32` / `_float64` | symbolic params の writer 出力が正確に往復する — encoding 別に 1 proof ずつ(al#274 で 5 択 symbolic encoding を分割) |
| `wav_riff_size_file_len_exact` | full u32 RIFF size/full u64 file length について、minimum header length、checked subtraction、accept 時の `riff_size == file_len - 8`、reject 側 exact complement、算術安全性を検証する。input narrowing assume は置かない |
| `wav_range_plan_valid_ranges_exact` | constructor-admitted WAV data layout 全域と valid public u64 frame index について、受理・frame count・byte offset/byte length/exclusive byte end・data extent containment・算術安全性を検証する。input は start/frame_count/tail constructive decomposition で exact に表す |
| `wav_range_plan_invalid_ranges_error` | invalid exact complement(`start>=end` または `end>total`)を full u64 frame index で全件拒否し、compact error payload の total frames が一致することを検証する。valid proof と分岐空間が exact complement である |
| `wav_pcm_layout_validation_exact` | full u16/u16/u16/u32/u32/u16 scalar domain について、supported matrix、非零 gate、block_align/byte_rate equality、error precedence、accept 側 exact matrix、u32 に表現できない byte_rate product の拒否を独立 oracle と照合する。input narrowing assume は置かない |
| `wav_chunk_boundary_step_exact` | full u64 の chunk offset/file length と full u32 の chunk size について、boundary helper が全入力を valid/invalid/terminal の exact complement へ写すこと、`body_start`/`body_end`/pad/next offset/file length containment/少なくとも 8 byte の進行/残余量減少/算術安全性を検証する |
| `wav_chunk_scan_progress_bounded_exact` | 初期 offset 12・`file_len>=12` の scan model で、terminal exact end と trailing bytes、valid step の単調増加と残余量減少、invalid 終端を検証する。small scan bound は高々 3 valid chunk で、full u64 file length と full u32 size 列を保ち、4 valid chunk 以上は未証明領域に残す |

proptest 側が覆うのは統計的サンプリング(既定 case 数)の範囲で
あり、Kani 側は宣言した bound 内の網羅を検証する。両者は同じ
property 言語を別の保証種別で検査する補完関係であり、proptest の
Pass を Kani の bounded exhaustive proof と同値に扱わない。

### bounds・assumptions・model/product の区別

- **入力 bound**: proptest の任意 byte 列は 0..=4096B。Kani の
  decode 入力は 48B 固定(最小 RIFF/WAVE header 44B + data 数 B を
  覆い、全 `wav_layout` 分岐と数回の sample loop を通せる最小の
  実用 bound)。いずれも「任意入力の安全性」を bound 内で述べる
  もので、より大きな入力への主張は持たない。
- **writer パラメータ bound**: Kani 側は channels 1..=4・rate
  1..=192_000・1 frame と、writer の有効空間内に制約する
  (symbolic `f64` 変換が支配的な検証コストであり、1 frame で
  write → decode → slice の全経路を通せる)。proptest 側は
  channels 1..=8・rate <= u32::MAX/64・frames 0..=72 の
  ランダム範囲。
- **unwind bound**: al#274 で proof を単一責務へ分割し、unwind
  は各 proof が実際に辿る最悪 loop trip 数に合わせた。
  no-panic 系は `decode_wav`/`read_wav_range`(signed)が
  `#[kani::unwind(40)]`(layout walk + data body の sample loop)、
  `wav_frame_count`(signed)と unsigned 系が
  `#[kani::unwind(16)]`(layout walk / signature reject のみ)。
  writer round-trip・header 系は `#[kani::unwind(32)]`。
  初版のより大きな bound([u8;128]+unwind160 / 2 frames+unwind64)
  および al#256 の 3 入口結合 proof(unwind 56)はこの環境で
  45min cap を超過した — trade-off の実測は
  `evidence/al256/`・`evidence/al274/` に記録する。unwind
  assertions は有効のままなので、bound 不足は黙って網羅を
  欠くのではなく FAILED として表れる。
- **sample の表現可能性**: 整数 encoding は範囲内の整値 f64、
  Float32 は f32 表現値、Float64 は非 NaN 値だけを往復対象にする
  (doc 契約は clamp+round / cast を約束し、任意値の厳密往復は
  約束しない)。現行 generator は NaN のみを除外し、Infinity を
  除外しない。NaN は `!=` が成立しないため除外する。
- **model/product 区別**: 検証が写すのは wav.rs の文書化契約で
  あり、product 意味論が正本である。fail が出たとき、
  counterexample が文書化契約に反すれば product defect、検証側が
  契約を強く読みすぎていれば model error と見分ける。具体例と
  して、`wav_frame_count` は layout 走査だけで計数するため
  「countable だが decodable でない」ファイルが存在しうる —
  これは不具合ではなく契約の形であり、suite はその区別を
  property として固定している。
- **WAV-RIFF-002 exact proof**: `crates/al-media/src/wav.rs` の
  production pure helper `riff_size_matches_file_len` を symbolic scalar
  だけで検査する。input narrowing assume は置かず、RIFF size は full
  u32、file length は full u64 を対象にする。`file_len < 12` の reject、
  header がある場合の checked subtraction、accept 時の
  `riff_size == file_len - 8`、reject 側 exact complement を独立 oracle
  と照合する。production `wav_layout` は signature 確認後に同じ helper
  を呼び、error kind/message、chunk scan、fmt/data semantic を shell に
  残す。I/O、allocation、PCM decode、diagnostic formatting、公開 API
  全体 no-panic は保証外である。詳細な境界と coverage は
  `evidence/al274-wav-riff-proof/boundary-analysis.md` を正本とする。
- **WAV-RANGE-008 exact proof**: `crates/al-media/src/wav.rs` の
  production pure helper `WavDataLayout::range_plan` を symbolic
  scalar だけで検査する。input domain は decode 可能 encoding に
  絞らない constructor-admitted layout 全体である。valid proof は
  `end = start + frame_count`、`total = end + tail`、
  `data_len = start*block_align + frame_count*block_align + tail*block_align`
  という exact constructive decomposition を使う。I/O、allocation、
  PCM decode、diagnostic formatting、公開 API 全体 no-panic は
  この local proof の保証外である。writer fixture を使う旧
  `header_reads_valid_ranges_slice_exact` / `header_reads_invalid_ranges_error`
  は exact replacement が Pass した後に retire した。
- **WAV-PCM-LAYOUT-006 exact proof**: `crates/al-media/src/wav.rs` の
  production scalar helper `validate_wav_sample_layout` を full symbolic
  scalar domain で検査する。input narrowing assume は置かず、format tag、
  bits、channels、sample_rate、byte_rate、block_align の全ビット幅を対象に
  supported matrix、非零 gate、block_align/byte_rate equality、error
  precedence、accept 側 exact matrix を独立 oracle と照合する。byte_rate
  product は widened arithmetic で判定し、u32 に表現できない product を
  accept しない。`sample_layout` は compact error reason を既存の
  `MediaError` message へ写像し、public error の種別・文言・優先順位を
  変えない。data length/frame alignment、PCM conversion、Vec decode、
  chunk scan、parser integration、diagnostics、I/O、allocation、公開 API
  全体 no-panic は保証外である。詳細な境界と coverage は
  `evidence/al274-wav-pcm-layout-proof/boundary-analysis.md` を正本とする。
- **WAV-PCM-CONV-007 integer conversion exact proof**: `crates/al-media/src/wav.rs`
  の production scalar helper `decode_wav_pcm_u8_sample` /
  `decode_wav_pcm_s16_sample` / `decode_wav_pcm_s24_sample` /
  `decode_wav_pcm_s32_sample` を width ごとの fixed symbolic byte storage
  で検査する。input narrowing assume は置かず、u8 unsigned offset binary
  と s16/s24/s32 little-endian signed integer conversion の全 bit pattern を
  bit/weight 演算で構成した独立 oracle と exact `f64` equality で照合する。
  `decode_samples` は layout validation、frame alignment、`Vec` 収集、
  public error 写像を shell に残し、integer arm から同じ production helper
  を呼ぶ。float32/float64 conversion、writer encode、data length/frame
  alignment、frame interleaving、sample loop ordering、Vec decode、chunk
  scan、parser integration、diagnostics、I/O、allocation、公開 API 全体
  no-panic は保証外であり、WAV-PCM-CONV-007 Property 全体の Pass ではない。
  詳細な境界と coverage は
  `evidence/al274-wav-pcm-conversion-proof/boundary-analysis.md` を正本とする。
- **WAV-PCM-CONV-007 float conversion exact/classification proof**: `crates/al-media/src/wav.rs`
  の production scalar helper `decode_wav_pcm_f32_sample` /
  `decode_wav_pcm_f64_sample` を fixed symbolic byte storage `[u8;4]` /
  `[u8;8]` の全 bit pattern で検査する。input narrowing assume は置かない。
  float64 は `{from,to}_bytes` の bit 保存意味論により NaN payload を含む
  wire bit exactness を independent oracle と照合する。float32 は非 NaN
  input で exact widening 後の output bits を integer oracle と照合し、
  NaN input では NaN classification のみを照合する。Rust の float widening は
  NaN sign/quiet bit/payload を exact に固定しないため、その bit 保存は
  証明範囲に含めない。`decode_samples` は float arm から同じ production
  helper を呼び、layout validation、frame alignment、`Vec` 収集、public
  error 写像を shell に残す。writer encode、data length/frame alignment、
  frame interleaving、sample loop ordering、Vec decode、chunk scan、parser
  integration、diagnostics、I/O、allocation、公開 API 全体 no-panic は保証外
  であり、WAV-PCM-CONV-007 Property 全体の Pass ではない。詳細な境界と
  coverage は `evidence/al274-wav-float-conversion-proof/boundary-analysis.md`
  を正本とする。
- **WAV-PCM-CONV-007 writer integer encode exact proof**: `WavEncoding::encode_sample`
  の整数分岐が呼ぶ `encode_pcm_s16` / `encode_pcm_s24` / `encode_pcm_s32`
  について、native-scale `f64` の全 bit pattern を assume なしで検査する。
  binary64 の指数・仮数から期待値を求め、実際の little-endian byte を
  符号付きの重みで再構成して照合する。半整数をゼロから遠い方に丸め、
  幅別端点に飽和させる。±Inf は対応する端点、NaN・±0・subnormal は
  整数 0 になる。Pass はこの scalar subboundary に限り、float writer
  encode、writer parameter/header/backpatch/padding、Vec/sample loop、
  frame interleaving、round-trip 全体、parser、診断、I/O、allocation、
  公開 API 全体 no-panic は含まない。境界・mutation・コストは
  `evidence/al274-wav-writer-integer-encode-proof/` を参照する。
- **WAV-PCM-CONV-007 writer float encode proof**: `WavEncoding::encode_sample`
  の Float32 / Float64 分岐が呼ぶ `encode_pcm_f32` / `encode_pcm_f64` を、
  native-scale `f64` の全 bit pattern で assume なしに検査する。Float64 は
  算術変換をしない局所ワイヤ同一性を、Float32 は非 NaN の roundTiesToEven
  （overflow、subnormal、符号付きゼロを含む）と little-endian byte の同一性を
  証明する。Float32 の NaN は分類のみで、符号・ペイロード・quiet bit の
  同一性を主張しない。writer 全体の NaN ビット保存、WAV-WRITER-009、
  frame interleaving、Vec/sample loop、round-trip 合成、parser、診断、I/O、
  allocation、公開 API 全体 no-panic は対象外で、Property 全体は NotRun。
  境界・mutation・コストは `evidence/al274-wav-writer-float-encode-proof/` を参照する。
- **WAV-CHUNK-003/WAV-SCAN-004 exact proof**: `crates/al-media/src/wav.rs`
  の production pure helper `wav_scan_position` / `wav_chunk_step` を
  symbolic scalar だけで検査する。boundary proof は input narrowing
  assume を置かず、full u64 offset/file length と full u32 size の
  全数値領域を対象にする。`offset > file_len` は production 到達外の
  total extension であり、terminal trailing 側へ分類する。scan proof
  の `file_len>=12` は RIFF/WAVE header 確認後に scan へ入る exact
  constructor precondition、高々 3 valid chunk は small scan model の
  明示 bound である。bounded model の成功を unbounded scan termination
  と読み替えず、one-step measure decrease と finite unrolled model の
  役割を分ける。I/O、allocation、PCM decode、diagnostic formatting、
  fmt/data semantic、duplicate 判定、公開 API 全体 no-panic は保証外
  である。詳細な境界と coverage は
  `evidence/al274-chunk-scan-proof/boundary-analysis.md` を正本とする。
- **coverage の残り**: `WavEncoding` は PcmU8/PcmS8 を emit でき
  ない(decode-only)ため、writer 起点の round-trip は 5 encoding
  に限る。PcmU8 の decode は mutated/structured 入力側の
  no-panic 契約と、`read_wav_range` 経路の一部として間接に覆う。

## 第 2 標的: MP4/AVI container parse (`mp4.rs`/`avi.rs`/`format.rs`)

第 2 標的は第 1 標的と同じ hardened-layout 形を持つ
`decode_mp4`/`decode_avi`/`detect_format`(いずれも純粋 `&[u8]`
入口)である。demux 契約は codec 契約より広い: container 破損は
`Malformed`、compressed/missing audio はエラーではなく integrity
observation(partial ingest)、declared facts(brands・track 宣言・
skipped_boxes・stts/ctts timing)と PCM 抽出が「最初に復号できる
`soun`」の規則で決まる。`al-testkit` の `write_mp4`/`write_avi`
が writer 側の正本となり、spec → bytes → decode → facts の
round-trip を生成検査できる。

`crates/al-media/tests/formal_containers.rs` 一ファイルに proptest
suite と `#[cfg(kani)]` bounded proof harness を同居させる。

### 検証する property(coverage 記録)

| property | 検証する契約 |
| --- | --- |
| `container_decoders_never_panics_on_arbitrary_bytes` | 任意 `&[u8]`(0..=4096B)で `decode_mp4`/`decode_avi`/`detect_format` が panic しない。返り値は `Ok`/`Err(MediaError)`/`Option` のみ |
| `mp4_writer_output_round_trips_through_decode` | `write_mp4` 出力を必ず受理し、ftyp/mvhd facts・track 宣言(handler/codec/timescale/duration/language/sample_count/sync_samples/audio dims/video dims)・`skipped_boxes`・stts DTS と ctts PTS の timing・`packet_lengths`・`pcm_tracks`・先頭 decodable `soun` の PCM 復号・残り `soun` の `decode_unavailable` observation が spec と一致する |
| `avi_writer_output_round_trips_through_decode` | `write_avi` 出力を必ず受理し、先頭 `vids` の metadata(rawvideo codec・寸法・bpp・frames/fps/duration)+features、先頭 `auds` の PCM 復号または `audio_unavailable`、両 stream の `movi_order` packet timing(`dwStart*dwScale` 起点・`dwSampleSize` remainder 則・独立 clock)が spec と一致する |
| `compressed_audio_is_an_observation_not_an_error` | compressed のみの `soun`(`mp4a`/`ac-3`/`alac`/`ec-3`)を含む MP4 が `Err` にならず、`audio` None + `soun` 個数分の capability observation になる(partial ingest) |
| `missing_or_undecodable_auds_is_audio_unavailable` | `auds` なし・非 PCM `auds`・`wb` を持たない `auds` の AVI が `Err` にならず、`audio` None + `audio_unavailable`(capability)+video/timing は健在 |
| `detect_format_follows_signature_rules` | `RIFF`+`WAVE`/`AVI `・offset 4 `ftyp`→`Mp4`・それ以外/短い入力→`None` の署名規則が doc 契約 model と一致(切り詰め view 含む) |
| `mutated_or_truncated_containers_never_panic` | writer 生成物への byte 上書き+truncate が panic しない |
| `kani_proofs::mp4_never_panics_ftyp_signed` / `avi_never_panics_riff_signed` | `ftyp`/`RIFF`+`AVI ` signature を持つ 64B 入力で `decode_mp4`/`decode_avi` が panic しない(bounded 網羅・al#274 で entry point × signature class に分割。`detect_format` は先頭 <=12B のみ読む近似無料の入口として各 proof に同乗) |
| `kani_proofs::containers_never_panics_unsigned` | いずれの signature も持たない入力で 3 入口が panic せず早期 reject する — signed 2 proof と合わせて全入力領域を網羅 |
| `kani_proofs::detect_format_signature_rules` | len<8/8/12 の境界長で署名規則を網羅(RIFF 優先の順序を含む)。legacy inventory として残し、この slice では retire しない |
| `format_signature_detection_bounded_exact` | full `usize` length と symbolic fixed 12-byte prefix について、production decision helper が len `<8`/`8..11`/`>=12`、exact `RIFF`/`WAVE`/`AVI `/`ftyp`、RIFF precedence、unknown RIFF form non-fallback、`None` complement を exact に写すこと。同じ harness で len 0,7,8,11,12,13 の public `detect_format` shell matrix と len 12/13 trailing non-dependence を接続する |
| `kani_proofs::mp4_writer_output_decodes` | symbolic `soun` パラメータ(channels 1..=2・rate 1..=192000・4 frame s16)の write_mp4 出力が復号+PCM 往復する |
| `kani_proofs::avi_writer_output_decodes` | concrete video(4x2・2 frame)+symbolic PCM `auds` の write_avi 出力が復号+PCM 往復+両 stream の timing 一致 |
| `kani_proofs::mutated_mp4_never_panics` / `mutated_avi_never_panics` | writer 生成物への 1 byte 上書き(任意位置・任意値)で panic しない |
| `kani_proofs::truncated_mp4_never_panics` / `truncated_avi_never_panics` | writer 生成物の任意長 truncate で panic しない — al#274 で mutate と分離。mutate+truncate の結合入力は proptest `mutated_or_truncated_containers_never_panic`(最大 16 箇所編集+truncate)が担保する |
| `mp4_box_header_step_exact` | full u64 の box offset/region limit、full u32 size field、full u64 largesize field について、production pure helper が size32/size64(size==1)/size0、truncated header、size/largesize minimum、checked arithmetic、region limit を exact complement へ写すこと。valid box の body_start/body_end/end containment、少なくとも header 分の進行、残余量減少を検証する |
| `mp4_box_scan_progress_bounded_exact` | `start<=end` の constructor precondition を持つ full u64 region と、高々 4 回分の full u32 size32/full u64 largesize 列について、terminal exact end・1..7 byte trailing・valid step の strict progress/残余量減少・first invalid 終端を検証する。small scan bound は高々 3 valid box で、4 valid box 以上は未証明領域に残す |
| `mp4_pcm_declaration_classification_exact` | full symbolic `[u8; 4]` codec、u16 channels/bits、u32 sample_rate、`Option<u32>` lpcm flags、`Option<(u8,u8)>` pcmC について、production `pcm_layout` が legacy PCM、ISO `ipcm`/`fpcm`、`lpcm` flags/defaults、unknown/compressed complement を exact に分類し、layout field を独立 oracle と一致させる |
| `mp4_pcm_capability_width_exact` | production capability helper が zero channels/sample rate gate と supported integer/float sample width matrix を exact に合成し、declaration から capability への composition を独立 oracle と一致させる |
| `avi_chunk_step_exact` | full u64 の region-relative offset/region length と full u32 chunk size について、production pure helper が empty/exact end、1..7 byte trailing、valid chunk、invalid chunk を exact complement へ写すこと。body_start/body_end/pad-inclusive next offset、region limit、少なくとも 8 byte の進行、残余量減少を検証する |

### bounds・assumptions・model/product の区別

- **入力 bound**: proptest の任意 byte 列は 0..=4096B。Kani の
  decode 入力は 64B 固定 — ISO-BMFF は `stsd` 到達まで約 60B の
  入れ子を要するため、top-level box 走査と早期 header 検証を覆う
  bound(全 size の主張ではない)。
- **生成範囲**: MP4 は track 1..=3・`soun`/`vide` 混在。
  `soun` entry は decodable 系(sowt/twos 16bit、sowt/twos 8bit、
  `raw ` unsigned、lpcm v2 signed+packed LE/BE、ipcm+pcmC LE/BE)
  と unavailable 系(compressed fourcc・ipcm pcmC 無・lpcm
  unpacked・12bit sowt・mid-frame・0ch/0rate)を網羅する。mdhd
  timescale は 1..=192000(0 は Malformed なので対象外)。
  AVI は vids BGR24 width {4,8,16,32,64}(word-align)×height
  1..=16・fps 1..=60・frames 0..=4、auds は PCM s16 1..=4ch・
  非 PCM(tag 0x55)・absent を網羅、`dwStart` 0..=8、mux は
  hdrl 順序差と packet interleave の双方。
- **16.16 fixed rate の wrap**: v0/v1 `soun` entry の sample rate
  は 16.16 fixed-point で書かれ、rate > 65535 は下位 16bit に
  折り返す(65536/131072 → declared rate 0 → malformed
  observation)。model は emitted field でなく decoder が見る
  declared rate を写す — container の表現限界であり不具合では
  ない。
- **unwind bound**: al#274 で decode/format 系 8–48、writer
  round-trip 系 48–64、mutation/truncation 系 64–80。WAV 同様、
  この環境の 45min cap 内に収めるための最小実用 bound で、
  unwind assertions 有効のため不足は FAILED として表れる。
- **model/product 区別**: `skipped_boxes`(minf の非 stbl 子と
  top-level extras が path 記録される)、`pcm_tracks` 所属(宣言
  capability であり復号成功とは独立)、secondary `soun` の
  capability observation、上記 rate wrap は doc 契約として model
  が写す。counterexample が文書化契約に反すれば product defect、
  model が強く読みすぎていれば model error と見分ける方針は
  第 1 標的と同じ。
- **MP4-BOX-002/AVI-CHUNK-001 exact proof**: `crates/al-media/src/mp4.rs`
  の production pure helper `mp4_box_boundary_step` と
  `crates/al-media/src/avi.rs` の production pure helper
  `avi_chunk_step` を symbolic scalar だけで検査する。input narrowing
  assume は置かず、MP4 は full u64 offset/limit・full u32 size32・
  full u64 largesize、AVI は full u64 region-relative offset/region
  length・full u32 size を対象にする。`at > limit` と
  `offset > region_len` は production 到達外の total extension であり、
  それぞれ truncated/trailing 側へ分類する。production `box_header`
  と `Chunks::next` が同じ helper を呼び、tag/id 解釈と error 文言
  生成だけを shell に残す。I/O、allocation、`Vec` decode、PCM/video
  decode、diagnostic formatting、MP4 semantic/sample table、AVI
  LIST/movi/timing、公開 API 全体 no-panic は保証外である。one-step
  measure decrease を無制限 scan termination の機械証明と読み替えない。
  詳細な境界と coverage は
  `evidence/al274-mp4-avi-proof/boundary-analysis.md` を正本とする。
- **MP4-SCAN-003 exact proof**: `crates/al-media/src/mp4.rs` の
  production scan helper `mp4_scan_position` / `mp4_box_scan_next_offset`
  と production pure helper `mp4_box_boundary_step` を symbolic scalar
  だけで検査する。input domain は `start<=end` の constructor/caller
  precondition を持つ full u64 region と、高々 4 回分の full u32
  size32/full u64 largesize 列である。`largesize` は size32==1 の
  branch でだけ観測される exact reparameterization であり、
  size32!=1 への coverage 制限ではない。small scan model は terminal
  または invalid に達するまでに高々 3 valid box を受理する入力列を
  exact に覆い、4 valid box 以上を受理する列は未証明領域に残す。
  production top-level scan と nested `child_boxes` は同じ scan
  position/transition helper を使い、tag 解釈・error 文言生成・
  `Vec<BoxHeader>` 収集だけを shell に残す。I/O、allocation、`Vec`
  decode、PCM decode、diagnostic formatting、MP4 semantic/sample table、
  deep nesting/多数 box scan、writer round-trip、AVI、公開 API 全体
  no-panic は保証外である。bounded model の成功を無制限 scan
  termination の機械証明と読み替えない。詳細な境界と coverage は
  `evidence/al274-mp4-scan-proof/boundary-analysis.md` を正本とする。
- **MP4-PCM-DECL-006 exact proof**: `crates/al-media/src/mp4.rs` の
  production declaration seam `pcm_layout`、capability helper
  `pcm_supported_width`、width matrix `pcm_sample_width_value` を fixed
  scalar sound-entry declaration domain で検査する。input narrowing
  assume は置かず、codec fourcc は full `[u8; 4]`、channels/bits は
  full u16、sample_rate は full u32、`lpcm_flags` は presence bit +
  full u32、`pcmC` は presence bit + full u8 flags/sample size の exact
  reparameterizationである。legacy PCM fourcc、ISO `ipcm`/`fpcm` の
  `pcmC` presence/endianness/sample size、`lpcm` flags/default、
  unknown/compressed complement、zero channels/sample rate capability
  gate、integer 8/16/24/32 bit と float 32/64 bit の width matrixを
  independent oracle と比較する。`pcm_tracks` と最初の PCM extraction
  selection は production `first_pcm_declaration` を共有し、sample
  table、payload byte extraction、endian conversion、PCM decode
  semantics、parser integration、diagnostics、I/O、allocation、
  writer round-trip、公開 API 全体 no-panic は保証外である。詳細な
  境界と coverage は
  `evidence/al274-mp4-pcm-declaration-proof/boundary-analysis.md` を正本とする。
- **MP4-PCM-EXTRACT-007 scalar subboundary exact proof**:
  `crates/al-media/src/mp4.rs` の production seam `mp4_sample_byte_range`
  と `decode_pcm_integer_sample` を fixed scalar input domain で検査する。
  byte range proof は full u64 sample offset、full u32 sample size、full usize
  data length を入力に、u64 checked end overflow、`end <= data.len`、usize
  range 写像の exact accept/reject complement を widened integer oracle と
  比較する。integer conversion proof は 8/16/24/32 bit、LE/BE、
  signed/unsigned-offset の各組合せについて、fixed symbolic byte storage
  から production seam が返す native-scale f64 を、符号拡張と unsigned
  centering を独立に計算する oracle と bit-exact に比較する。input narrowing
  assume、fmt/alloc/IO stub、proof-only production 置換は使わない。
  dynamic Vec concatenation、複数 sample ordering/copy、float32/float64
  conversion、frame alignment/interleaving、parser integration、compressed
  codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic は
  保証外である。詳細な境界と coverage は
  `evidence/al274-mp4-pcm-extraction-proof/boundary-analysis.md` を正本とする。
- **MP4-PCM-EXTRACT-007 stream-copy subboundary exact proof**:
  `crates/al-media/src/mp4.rs` の production `extract_sample_bytes` を、
  3 entry、10 byte data、選択ごと最大 2 byte、合計最大 6 byte output の
  bounded representative stream で検査する。copy-order proof は valid range
  のみを持つ入力について、sample-description filtering、decode-order、
  zero-length entry、overlapping/out-of-order file range、byte 値そのものの
  copy を独立 oracle と比較する。first-error proof は valid/overflow/past-end
  representative range を持つ入力について、選択された最初の不正 entry の
  `"sample offset overflows"` / `"sample extends past end of file"` precedence、
  未選択の不正 entry の無視、error がない場合の copy exactness を検査する。
  input narrowing assume、fmt/alloc/IO stub、proof-only production 置換は
  使わない。4 entry 以上、任意長/大容量 stream、multi-chunk table
  construction、float conversion、frame alignment/interleaving、parser
  integration、compressed codec semantics、diagnostics、I/O、allocation、
  公開 API 全体 no-panic は保証外である。詳細な境界と coverage は
  `evidence/al274-mp4-pcm-stream-copy-proof/boundary-analysis.md` を正本とする。
- **MP4-PCM-EXTRACT-007 decode validation/ordering subboundary exact proof**:
  `crates/al-media/src/mp4.rs` の production `decode_pcm_bytes` が呼ぶ private
  pure seam `pcm_decode_validation` と、同じ production decode path の fixed small
  integer stream ordering/interleaving を検査する。validation proof は full bool
  `float`、full u16 `bits`/`channels`、width/channels から構成する 8 個の
  structural representative data length を使い、unsupported width、mid-sample、
  mid-frame、accept の exact complement と precedence を u128 arithmetic の
  independent oracle と比較する。zero channel の zero length accept/positive length
  mid-frame は private seam の現行契約として独立 oracleへ明示する。stream ordering
  proof は 2 channel/2 frame/4 sample、8/16/24/32-bit integer、representative byte
  alphabet で production `decode_pcm_bytes` を直接呼び、output sample index
  `frame * channels + channel`、wire byte offset、endianness、signed/unsigned-offset
  を independent oracle と照合する。input narrowing assume、fmt/alloc/IO stub、
  proof-only production 置換は使わない。mono/3+ channel、1/3+ frame、任意長 stream、
  float conversion、multi-chunk、parser integration、compressed codec semantics、
  diagnostics、I/O、allocation、公開 API 全体 no-panic は保証外である。詳細な
  境界と coverage は `evidence/al274-mp4-pcm-decode-proof/boundary-analysis.md`
  を正本とする。
- **MP4-PCM-EXTRACT-007 float scalar conversion**: `decode_pcm_bytes` が呼ぶ
  `decode_pcm_f32_sample` / `decode_pcm_f64_sample` を、幅別の全固定長バイト列と
  全 `bool` endian で検査する。独立整数 oracle により、f64 は NaN を含む
  wire bit 同一性、f32 は非 NaN の widened bit 同一性と NaN 分類を確認する。
  f32 NaN の sign/payload/quiet bit は保証しない。assume・stub・入力分割なし。
  この 2 local proof の Pass は float frame/interleaving や parser integration、
  Property 全体の Pass を意味しない。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-float-conversion-proof/verification.md)。
- **MP4-PCM-EXTRACT-007 C4/C5 fixed small float stream ordering**:
  幅別の 2 proof が production `decode_pcm_bytes` を直接呼ぶ。2 channel × 2 frame
  の Float32 16 byte / Float64 32 byte について、各バイトが独立な
  `{00, 01, 7f, 80, fe, ff, 55, aa}` の全組合せと両 endian を検査する。
  受理、4 sample、幅に対応する format、各 `i = frame * 2 + channel` の
  wire offset `i * width` に由来する値を独立整数 oracle と照合する。
  非 NaN は bit 同一性、NaN は位置ごとの分類までを要求する。固定幅全 wire bits の
  scalar correctness は既存 `mp4_pcm_float32_sample_exact` /
  `mp4_pcm_float64_sample_exact` が担う。assume・stub・production 置換なし。
  別形状、alphabet 外の stream、任意長 Vec/stream、multi-chunk、C1/C2 任意長接続、
  parser integration whole-call symbolic proof、compressed codec semantics、diagnostics、I/O、allocation、
  公開 API 全体 no-panic は未証明で、Property 全体は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-float-order-proof/verification.md)。
- **MP4-PCM-EXTRACT-007 C6 fixed 2-entry first PCM selection**:
  production `first_pcm_declaration` を fixed 2 entry の full scalar declaration domain で検査する。
  entry 0 の first-match、entry 0 を skip した entry 1 の選択、両方非 PCM の complement、
  および unsupported capability が declaration selection を後退させないことを独立 oracle と照合する。
  `kani::assume`、stub、proof-only production 置換は使わない。parser oracle は実 `decode_mp4` の
  multi-description selection、unsupported/mid-sample 後の後続 track、空 PCM の最初の `Ok` での固定、
  secondary observation、missing/incomplete table の分類を検査する。長さ 5 以降、任意長 Vec、
  parser whole-call symbolic proof、compressed codec semantics、diagnostics、I/O、allocation、
  公開 API 全体 no-panic は未証明で、Property 全体は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-first-selection-proof/verification.md)。
- **MP4-PCM-EXTRACT-007 C6 fixed 3-entry first PCM selection**:
  production `first_pcm_declaration` を fixed 3 entry の full scalar declaration domain で検査する。
  first-match、skip-first、skip-first-two、no-match complementを独立 oracle と照合し、
  len2 proofだけでは検出できない先頭 2 entry への scan 制限 mutationを検出する。
  `kani::assume`、stub、proof-only production 置換は使わない。parser oracleは実 `decode_mp4` の
  description-index 3 payload選択と最初の decoded track固定を検査する。長さ 5 以降、任意長 Vec、
  parser whole-call symbolic proof、compressed codec semantics、diagnostics、I/O、allocation、
  公開 API 全体 no-panic は未証明で、Property 全体は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-first-selection-len3/verification.md)。
- **MP4-PCM-EXTRACT-007 C6 bounded-length first PCM selection**:
  production `first_pcm_declaration` を固定 4 entry の full scalar declaration domain の任意 prefix
  （長さ 0..=4、symbolic length の exact reparameterization）で検査する。first-match、
  skip-first、no-match complement を位置条件として独立 oracle と照合し、len2/len3 proof では
  検出できない先頭 3 entry への scan 制限 mutationを長さ 4 prefix で検出する。
  `kani::assume`、stub、proof-only production 置換は使わない。本 slice は新規 parser oracle を
  追加せず、既存 len2/len3 parser oracle の固定長接続を維持する。長さ 5 以降、任意長 Vec、
  parser whole-call symbolic proof、compressed codec semantics、diagnostics、I/O、allocation、
  公開 API 全体 no-panic は未証明で、Property 全体は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-first-selection-bounded-len/verification.md)。
- **MP4-PCM-EXTRACT-007 C6 bounded-length-6 first PCM selection**:
  production `first_pcm_declaration` を固定 6 entry の full scalar declaration domain の任意 prefix
  （長さ 0..=6、symbolic length の exact reparameterization）で検査する。first-match、
  skip-first、no-match complement を位置条件として独立 oracle と照合し、bounded-length proof の
  prefix 0..=4 では検出できない先頭 5 entry への scan 制限 mutation を長さ 6 prefix で検出する。
  `kani::assume`、stub、proof-only production 置換は使わない。本 slice は新規 parser oracle を
  追加せず、既存 len2/len3 parser oracle の固定長接続を維持する。長さ 7 以降、任意長 Vec、
  parser whole-call symbolic proof、compressed codec semantics、diagnostics、I/O、allocation、
  公開 API 全体 no-panic は未証明で、Property 全体は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-first-selection-bounded-len6/verification.md)。
- **MP4-PCM-EXTRACT-007 C6 bounded-length-8 first PCM selection**:
  production `first_pcm_declaration` を固定 8 entry の full scalar declaration domain の任意 prefix
  （長さ 0..=8、symbolic length の exact reparameterization）で検査する。first-match、
  skip-first、no-match complement を位置条件として独立 oracle と照合し、bounded-length-6 proof の
  prefix 0..=6 では検出できない先頭 7 entry への scan 制限 mutation を長さ 8 prefix で検出する。
  `kani::assume`、stub、proof-only production 置換は使わない。本 slice は新規 parser oracle を
  追加せず、既存 len2/len3 parser oracle の固定長接続を維持する。長さ 9 以降、任意長 Vec、
  parser whole-call symbolic proof、compressed codec semantics、diagnostics、I/O、allocation、
  公開 API 全体 no-panic は未証明で、Property 全体は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-first-selection-bounded-len8/verification.md)。
- **MP4-PCM-EXTRACT-007 C6 bounded-length-12 tail-window first PCM selection**:
  production `first_pcm_declaration` を固定 12 entry 配列（positions 0..=7 は concrete な非
  PCM filler、positions 8..=11 は full scalar declaration domain）の prefix 長 9..=12
  （`9 + u8 % 4` の exact reparameterization）で検査する。first-match、
  no-match complement を位置条件として独立 oracle と照合し、bounded-length-8 proof では
  検出できない先頭 8 entry への scan 制限 mutation を len 9..=12 prefix の positions 8..=11
  で検出する。scan 出力は first PCM position までの entry のみの関数であり、
  prefix 長 0..=8 と first-match positions 0..=7 の witness は bounded-length-8 proof が
  所有するため、両 proof の union は固定 12 entry 配列の任意 prefix（長さ 0..=12）の
  全振る舞いを覆う（Input Domain 分割、POLICIES §6.2）。len を 9..=12 へ絞る分割は
  memory/solver cost が scan iteration 数 × symbolic len case 数に支配されるという実測に
  基づく（evidence の cost 記録を参照）。`kani::assume`、stub、proof-only production 置換は
  使わない。本 slice は新規 parser oracle を追加せず、既存 len2/len3 parser oracle の固定長接続を
  維持する。長さ 13 以降、任意長 Vec、動的 Vec 表現、parser whole-call symbolic proof、
  compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic は未証明で、
  Property 全体は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-first-selection-bounded-len12/verification.md)。
- **MP4-PCM-EXTRACT-007 C6 bounded-length-16 tail-window first PCM selection**:
  production `first_pcm_declaration` を固定 16 entry 配列（positions 0..=11 は concrete な非
  PCM filler、positions 12..=15 は full scalar declaration domain）の prefix 長 13..=16
  （`13 + u8 % 4` の exact reparameterization）で検査する。first-match、
  no-match complement を位置条件として独立 oracle と照合し、bounded-length-8 /
  bounded-length-12 tail-window proof では検出できない先頭 12 entry への scan 制限 mutation を
  len 13..=16 prefix の positions 12..=15 で検出する。scan 出力は first PCM position までの
  entry のみの関数であり、prefix 長 0..=12 と first-match positions 0..=11 の witness は
  既存 proof が所有するため、3 proof の union は固定 16 entry 配列の任意 prefix
  （長さ 0..=16）の全振る舞いを覆う（Input Domain 分割、POLICIES §6.2）。len を 13..=16 へ
  絞る分割は memory/solver cost が scan iteration 数 × symbolic len case 数に支配される
  という実測に基づく（evidence の cost 記録を参照）。`kani::assume`、stub、proof-only
  production 置換は使わない。本 slice は新規 parser oracle を追加せず、既存 len2/len3
  parser oracle の固定長接続を維持する。長さ 17 以降、任意長 Vec、動的 Vec 表現、
  parser whole-call symbolic proof、compressed codec semantics、diagnostics、I/O、
  allocation、公開 API 全体 no-panic は未証明で、Property 全体は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-first-selection-bounded-len16/verification.md)。
- **MP4-PCM-EXTRACT-007 C6 bounded-length-18/19/20 tail-window first PCM selection**:
  production `first_pcm_declaration` を 3 proof で検査する。len18 proof は固定 18 entry
  配列（positions 0..=15 は concrete な非 PCM filler、positions 16..=17 は full scalar
  declaration domain）の prefix 長 17..=18（`17 + u8 % 2` の exact reparameterization）、
  len19 proof は固定 19 entry 配列（positions 0..=17 は concrete な非 PCM filler、
  position 18 は full scalar declaration domain）の prefix 長 19（singleton domain）、
  len20 proof は固定 20 entry 配列（positions 0..=18 は concrete な非 PCM filler、
  position 19 は full scalar declaration domain）の prefix 長 20（singleton domain）を
  対象とする。first-match、no-match complement を位置条件として独立 oracle と照合し、
  bounded-length-16 tail-window proof では検出できない先頭 16 entry への scan 制限
  mutation を 3 proof の symbolic tail positions で検出する。scan 出力は first PCM
  position までの entry のみの関数であり、prefix 長 0..=16 と first-match positions
  0..=15 の witness は既存 proof が所有するため、proof 群の union は固定 20 entry
  配列の任意 prefix（長さ 0..=20）の全振る舞いを覆う（Input Domain 分割、
  POLICIES §6.2）。len16-tail proof の実測 peak RSS が 4 GiB 予算の約 94% に達し、
  len 17..=20 を 1 proof（長さ 4 case × symbolic position 4、scan 高々 20 iteration）に
  すると peak RSS 約 4.9 MKiB と推定されるため、len domain を len18（len case 2 ×
  symbolic position 2）と len19/len20 の singleton len × symbolic position 1 へ再分割
  した。初回の len19..=20 統合 1 proof（len case 2 × symbolic position 2）は検証自体は
  SUCCESSFUL だったが peak RSS 4436856 KiB で 4 GiB 予算を超過したため、本分割へ
  修正した（memory/solver cost が scan iteration 数 × symbolic len case 数に支配される
  実測に基づく。evidence の cost 記録を参照）。`kani::assume`、stub、proof-only
  production 置換は使わない。本 slice は新規 parser oracle を追加せず、既存 len2/len3
  parser oracle の固定長接続を維持する。長さ 21 以降、任意長 Vec、動的 Vec 表現、
  parser whole-call symbolic proof、compressed codec semantics、diagnostics、I/O、
  allocation、公開 API 全体 no-panic は未証明で、Property 全体は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-first-selection-bounded-len20/verification.md)。
- **MP4-PCM-EXTRACT-007 の完了条件**: sample table/chunk-map、抽出・コピー、
  decode validation、整数・浮動小数点変換、frame/channel 順序、
  parser による先頭 PCM 選択の各接続で、前段の事後条件が後段の事前条件を
  満たし、合成結果が要求された保証を満たすことを示す。
  有限モデル、生成テスト、統合テストは、それぞれが検証した領域に限って
  記録する。f32 → f64 精度変換での NaN sign/payload/quiet bit の同一性は
  Accepted residual であり、NaN 分類と非 NaN 精度を要求する。f64 のワイヤ同一性と
  C2 の byte copy は無変換転送の規則を適用する。
  C1/C2/C5 は production seam の prefix-transition proof、documented induction、parser oracle で接続し、
  C3/C4/C6 は既存 proof/oracle に接続する。C1 では `append_chunk_samples` の finite-prefix refinement、
  2 chunk × 1 sample composition refinement、missing-size first-error seam、production caller の first-error/trailing finite witness が machine-checked Pass になったが、C1/C2/C5 の production 任意長接続は
  Required / NotRun とし、Property overall NotRun を維持する。
  [接続条件と手法の分担](../../evidence/al274-mp4-pcm-extract-boundary/boundary-analysis.md)と
  [C1/C2/C5 connection の実測](../../evidence/al274-mp4-pcm-connection-proof/verification.md)。
- **MP4-PCM-EXTRACT-007 C1/C2/C5 prefix-transition connection**:
  production `append_chunk_samples`、`append_mp4_sample_bytes`、`append_decoded_pcm_sample` を直接呼ぶ 4 proof。
  C1 は既処理 prefix 保持と 1 chunk/2 sample の offset/size/sd 追加、count/overflow 失敗を full scalar append domain で検査する。
  C2 は sample-description filter、unselected invalid skip、selected valid copy、selected invalid first error、prefix 非破壊を
  1 entry transition で検査する。C5 は integer width16 の 3ch×2frameと float width32 の 2ch×2frameで、
  `sample_index = frame * channels + channel` に対応する wire window、output index、prefix 保持を検査する。
  `kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。任意長は documented induction、
  4+ entries/multi-chunk/3ch/float stream は deterministic parser oracle で補完し、machine-checked arbitrary-length theorem とは分類しない。
  [境界・mutation・実測](../../evidence/al274-mp4-pcm-connection-proof/verification.md)。
- **MP4-PCM-EXTRACT-007 C1 append finite-prefix production refinement**:
  production `append_chunk_samples` を直接呼ぶ 1 proof。既処理 2 tuple prefix、spc=2、残り sizes len=2/1、
  full u64 chunk base、full u32 current size/sd を対象に、accept/reject exact complement、prefix 保存、
  sample offset `chunk_base + consumed`、missing size、checked-add overflow 時の partial push と idx 非進行を
  proof-local independent oracle と照合する。`kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。
  この Pass は 1 chunk/2 sample finite-prefix subboundary に限り、任意長 chunk loop composition、
  size exhaustion、capacity/usize/allocation、SMT artifact と Rust oracle の cross-language machine proof は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-c1-production-seam/verification.md)。
- **MP4-PCM-EXTRACT-007 C1 two-chunk append composition refinement**:
  production `append_chunk_samples` を proof-local shell で 2 回 `?` 合成する 1 proof。empty prefix、idx=0、exact sizes len=2、
  spc 1+1、full u32 size 2 件、full u64 chunk base 2 件を対象に、cross-chunk `idx`/prefix carry、tuple ordering/content、
  overflow を含む first-error stop、accept 時 exact consumption を proof-local independent oracle と照合する。
  sd は control-flow に影響しない data payload のため固定 distinct nonzero representative `[1,2]` に限る。
  `kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。
  この Pass は 2 chunk × 1 sample の finite composition subboundary に限り、production `build_chunk_map` loop 全体、
  3+ chunk、spc!=1、nonempty prefix、missing/trailing size exhaustion、full symbolic sd、capacity/usize/allocation、
  arbitrary-length production connection、SMT artifact と Rust oracle の cross-language machine proof は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-c1-chunk-loop/verification.md)。
- **MP4-PCM-EXTRACT-007 C1 size-exhaustion / first-error ordering refinement**:
  production `append_chunk_samples` を proof-local shell で 2 回 `?` 合成する 1 proof。empty prefix、idx=0、exact sizes len=1、
  spc 1+1、full u32 size 1 件、full u64 chunk base 2 件を対象に、第 2 chunk の missing size、overflow 時の idx 非進行、
  caller の first-error stop、tuple 非追加を proof-local independent oracle と照合する。
  sd は control-flow に影響しない data payload のため固定 distinct nonzero representative `[1,2]` に限る。
  `kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。
  この Pass は sizes len=1 の 2 chunk × 1 sample finite seam に限り、第 1 chunk missing、trailing size exhaustion、
  production `build_chunk_map` loop 全体、3+ chunk、spc!=1、nonempty prefix、full symbolic sd、capacity/usize/allocation、
  arbitrary-length production connection、SMT artifact と Rust oracle の cross-language machine proof は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-c1-size-exhaustion/verification.md)。
- **MP4-PCM-EXTRACT-007 C1 caller-loop finite connection witnesses**:
  production `build_chunk_map` を直接呼ぶ 2 proof。first-error witness は sizes len=1、spc 1+1、第 1 chunk base `u64::MAX`、size 1..=256、第 2 chunk base 0..=255 で、最初の checked-add overflow 後に caller の `?` が後続 chunk を止め map を返さないことを検査する。
  trailing witness は sizes len=2、spc 1、size/base とも `u8` 由来で append 成功後の `idx != sizes.len()` による map non-return を分離する。
  `kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。この Pass は isolated finite witness に限り、
  accepted ordered concatenation/index correspondence の独立 seam、任意長 caller loop、B2b/B2c、arbitrary trailing、
  cross-language oracle equivalence、capacity/usize/allocation、parser whole-call、Property overall は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-c1-caller-loop/verification.md)。
- **MP4-PCM-EXTRACT-007 C1 caller accepted ordered concatenation finite refinement**:
  production `build_chunk_map` を直接呼ぶ 1 proof。sizes len=3、2 chunk、fixed valid stsc `(1,2,1),(2,1,2)`、size/base とも `u8` 由来の finite scalarで、
  accepted path が `chunk_offsets[chunk_i]` に対応し、chunk 内・cross-chunk tuple列が独立 oracleの ordered concatenationと一致し、exact consumptionで map を返すことを検査する。
  sd は固定 distinct nonzero representative。`kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。
  この Pass は fixed 2 chunk/3 sample finite seam に限り、任意長 caller loop、3+ chunk、他の spc/stsc shape、full scalar domain、
  error/accept complement の任意順序合成、cross-language oracle equivalence、capacity/usize/allocation、parser whole-call、Property overall は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-c1-caller-success/verification.md)。
- **MP4-PCM-EXTRACT-007 C1 arbitrary-prefix unit append transition refinement**:
  production `append_chunk_samples` を直接呼ぶ 1 proof。Kani allocation model 上の任意長・任意内容 prefix、
  `idx <= sizes.len()` の全位置、任意長/任意 u32 `sizes`、full u64 chunk base/full u32 sd を対象に、
  spc=1 の append tuple、missing/exact complement、checked-add overflow 時の partial push と idx 非進行、
  no-overflow時の idx 進行、任意 witness位置の prefix 保存を照合する。len は object layout boundary `2^40` 以下で、
  allocation/reallocation 自体は含まない。cvc5 の unit-chunk arbitrary finite list induction artifact を補助証拠として接続するが、
  cross-language oracle equivalence、spc!=1、production caller loop 全体、Property overall は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-c1-arbitrary-caller/verification.md)。
- **MP4-PCM-EXTRACT-007 C1 spc=1 caller-loop result induction model**:
  independent cvc5 artifact が任意 finite zipped unit-chunk input について、accepted/error exact complement、
  missing size/end overflow/trailing rejection、ordered concatenation/index correspondence、exact consumption を
  structural induction で検査する。model artifact は Required / Pass。production `build_chunk_map` outer loop、
  mutable `idx`、Vec growth/reallocation への direct refinement、spc!=1、cross-language oracle equivalence、
  Property overall は Required / NotRun のまま。Kani loop contract prototype の bottleneck 分解と counterexample
  injection/revert を evidence に記録する。
  [境界・counterexample injection・実測](../../evidence/al274-mp4-c1-caller-loop-induction/verification.md)。
- **MP4-PCM-EXTRACT-007 C1 production caller adapter refinement**:
  production `build_chunk_map` の mutable prefix/idx、`?` first-error collapse、trailing finish を
  `append_chunk_map_entry` / `finish_chunk_map` seam 経由で直接検査する 2 proof。step proof は任意長・任意内容 prefix、任意 idx/size/scalar で
  spc=1 transition、accepted/rejected exact complement、tuple append、idx 進行、prefix 保存を照合する。terminal proof は
  overflow error の direct first-error Result と partial append、accepted exact finish、trailing rejection、empty success、representative nonzero index seam witnessに加え、
  already-expanded `per_chunk` 長1..=4・全 entry `spc=1` の finite shapeを exhaustive case splitし、各 shape の symbolic `chunk_i` について
  production outer-loop seam `append_chunk_map_entry` の index pairing、exactly one append、direct first-error Result を distinct `sd`/offset scalar で照合する。
  この Pass は adapter の 1 transition、finite terminal contract、finite expanded input上の symbolic index quantificationに限り、
  arbitrary prefix と index pairing の合成、outer loop 全体の arbitrary-length composition、spc!=1、stsc expansion、direct loop frame contract、
  allocation/Vec frame、sentinel conversion、cross-language oracle equivalence、Property overall は NotRun。
  [adapter refinement](../../evidence/al274-mp4-c1-production-caller-refinement/verification.md)と
  [OL1b の境界・mutation・実測](../../evidence/al274-mp4-c1-symbolic-index/verification.md)。proof-cost decomposition 後の現行 regression は [finite-shape cost evidence](../../evidence/al274-mp4-finite-shape-cost/verification.md)。
- **MP4-PCM-EXTRACT-007 C1 spc=2 outer-loop seam composition**:
  production `append_chunk_map_entry`、`append_chunk_samples`、`finish_chunk_map` を直接呼ぶ 4 proof。
  already-expanded `per_chunk` 長4を固定し、position 0..3 を exhaustive finite case splitで覆う。target entry は `spc=2`、
  decoy entry は `spc=1` の distinct `sd`/offset、`sizes` は len2 exact/full u32、target base は full u64、初期 state は empty samples/idx。
  same-index pairing、accepted 2 tuple の ordered concatenation/cursor arithmetic/exact consumption、first/second end overflow の
  accepted/rejected exact complement を independent scalar oracle で照合する。
  `kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。
  この Pass は len4 fixed/constant position case splitの 1 iteration seam に限り、arbitrary prefix composition、outer loop 全体、
  Vec frame/allocation、arbitrary spc/spc>=3、missing/trailing synthesis、stsc expansion、sentinel conversion、cross-language oracle equivalence、
  parser whole-call、Property overall は NotRun。
  [境界・mutation・実測](../../evidence/al274-mp4-c1-spc2-outer-seam/verification.md)。proof-cost decomposition 後の現行 regression は [finite-shape cost evidence](../../evidence/al274-mp4-finite-shape-cost/verification.md)。
- **MP4-PCM-EXTRACT-007 C1 table→map モデル**:
  任意有限 run/chunk/sample、u64 chunk base、u32 size/spc/sd、任意の既処理 prefix を対象に、stsc run 展開と sample append の空の base/任意の 1 step、table exhaustion を Z3 で検査した。
  frontier/cursor の進行、checked offset、prefix 保存、size 0 の cursor 進行、最終 sample の overflow 拒否、残余 size の拒否を検査する。
  数学的整数と位置関数の独立モデルは Required / Pass（Model）。帰納の合成は文書に記す。
  Rust の `chunk_samples`/`build_chunk_map`/`append_chunk_samples`、Vec、usize/u32 変換、invalid run の任意長 exact complement、最初の error での停止への接続は Required / NotRun。
  4+ entries や multi-chunk の production Kani 網羅、parser whole-call、allocation はモデルの範囲外。
  [境界・Sync Commit・実測](../../evidence/al274-mp4-c1-table-map-arbitrary/verification.md)。
- **MP4-PCM-EXTRACT-007 C2 の選択 entry 連結モデル**:
  u64 offset/入力長、u32 size/description、任意有限 entry 数と位置関数の全 byte 値を対象に、空の base と任意の 1 step を Z3 で検査した。
  skip/append での処理件数の進行、順序と累積長、prefix 保存、overflow を優先する最初の error を検査する。
  数学的整数と位置関数の独立モデルは Required / Pass（Model）。帰納の合成は文書に記す。
  `extract_sample_bytes` → `append_mp4_sample_bytes` の任意長接続、累積長と `Vec` capacity の事前条件充足は Required / NotRun。
  4+ entries や全 byte alphabet の production Kani 網羅、parser whole-call、allocation はモデルの範囲外。
  [境界・Sync Commit・実測](../../evidence/al274-mp4-c1-c2-arbitrary-theorem/verification.md)。
- **MP4-PCM-EXTRACT-007 C5 の整数算術サブ境界**:
  受理済みの完全 frame、幅 1/2/3/4/8、channel 1..=65535、u64 で表現可能な byte 長に対し、
  sample index と frame/channel の全単射、wire window の一致、offset の表現可能性と進行を独立モデルで検査した。
  WSL2 の既存 Z3 による補助実験でモデルは Required / Pass。
  Rust caller・固定幅算術への機械検査済み接続と、C5 の出力 prefix 保存の任意長合成は Required / NotRun。
  parser whole-call の symbolic proof は Deferred を維持する。
  [境界と実測](../../evidence/al274-mp4-arbitrary-length-theorem/boundary-analysis.md)。
- **AVI-MOVI-003 tag identity exact proof**: `crates/al-media/src/avi.rs`
  の production pure helper `avi_movi_packet_tag` を symbolic full
  `[u8; 4]` chunk id だけで検査する。input narrowing assume は置かず、
  digit prefix、kind byte、unknown/opaque suffix、non-digit prefix を
  全 2^32 bit pattern で扱う。先頭 2 byte が両方 ASCII digit のとき
  だけ受理し、`stream_no=(id[0]-b'0')*10+(id[1]-b'0')`、stream number
  0..=99、kind byte の順序保持、受理/非受理の exact complement、
  overflow/underflow/panic の不存在を検査する。production `movi` loop
  は `Chunks::next` が返した同じ inner chunk id をこの helper へ渡し、
  digit 判定・stream number 計算・kind 抽出を複製しない。packet body
  boundary と padding は PR #284 の `avi_chunk_step` proof が担う別層
  であり、nested `movi` LIST/`rec ` semantics、stream declaration、
  stream existence、kind validity matrix、timing accumulation、PCM/video
  decode、I/O、allocation、`Vec` decode、diagnostic formatting、公開
  API 全体 no-panic、writer round-trip、MP4 は保証外である。tag proof
  Pass を AVI-MOVI-003 全体や AVI-TIME-004 の機械証明と読み替えない。
  詳細な境界と coverage は
  `evidence/al274-avi-movi-tag-proof/boundary-analysis.md` を正本とする。
- **AVI-MOVI-003 movi entry composition exact proof**: `crates/al-media/src/avi.rs`
  の production pure helper `avi_movi_entry_decision` を symbolic full
  `[u8; 4]` chunk id と exact list-type view `Option<[u8; 4]>` だけで
  検査する。`None` は direct child LIST body length 4 未満、
  `Some(bytes)` は body length 4 以上の先頭 4 byte を表す exact
  reparameterization であり、input narrowing assume は置かない。
  exact `LIST` かつ list type 不在なら short-list reject、exact `rec `
  なら rec-list reject、`rec ` の byte complement なら ignore、
  `LIST` 以外なら list-type view に依存せず digit tag 受理時だけ
  packet、それ以外は ignore とする。packet/ignore/short-list reject/
  rec-list reject の exact complement、stream number 0..=99、kind byte
  preservation、overflow/underflow/panic の不存在を検査する。
  production `movi` loop は `Chunks::next` が返した同じ inner chunk id
  と、`LIST` のときだけ body から作った list-type viewをこの helper
  へ渡し、short/rec/packet/ignore 判定を複製しない。loop shell は
  現行どおり `MediaError` 文言へ写像し、boundary/offset 計算、body
  slice、padding、iterator error precedence、`Vec<MoviPacket>` 収集を
  残す。finite iteration、entry ordering、`Vec` accumulation、body
  slice/lifetime、outer RIFF/LIST walker、stream declaration、stream
  existence、kind validity matrix、packet body payload、timing
  accumulation、PCM/video decode、I/O、allocation、diagnostic
  formatting、公開 API 全体 no-panic、writer round-trip、MP4 は保証外
  である。entry composition proof Pass を AVI-MOVI-003 全体や
  AVI-TIME-004 の機械証明と読み替えない。詳細な境界と coverage は
  `evidence/al274-avi-movi-composition-proof/boundary-analysis.md` を正本とする。
- **AVI-MOVI-003 movi scan collection bounded exact proof**: `crates/al-media/src/avi.rs`
  の production `avi_movi_entry_decision` と production scan-step helper
  `avi_movi_scan_step` を、固定 3 件の symbolic direct child entry 列へ合成する
  pure accumulation model で検査する。各 entry は full `[u8; 4]` chunk id と
  exact list-type view `Option<[u8; 4]>` を独立に取り、input narrowing assume
  は置かない。N=3 固定は bounded model の明示的 scope であり、N+1 件以上の
  entry 列と unbounded iteration termination は未証明領域に残す。proof は
  first reject より前の packet tag が入力順にだけ収集されること、first reject
  が reject 種別と停止位置を決めること、複数 reject で最も早い index が
  precedence を持つこと、ignore が収集へ寄与しないこと、reject 無し列で全
  packet が順序を保つこと、packet/ignore/reject の per-entry exact complement、
  overflow/underflow/panic の不存在を検査する。expected oracle は production
  decision/helper を呼ばず raw id/list-type view から独立に分類し、production
  composition の collect/skip/stop 写像と比較する。production `movi` loop は
  `avi_movi_scan_step` を通して decision を collect/skip/stop へ写像し、
  `MediaError` 文言、body slice、padding、iterator error precedence、実
  `Vec<MoviPacket>` 収集を shell に残す。`Chunks` iterator、outer RIFF/LIST
  walker、body slice/lifetime、stream declaration、stream existence、kind
  validity matrix、packet body payload、timing accumulation、PCM/video decode、
  I/O、allocation、diagnostic formatting、公開 API 全体 no-panic、writer
  round-trip、MP4 は保証外である。scan collection proof Pass を AVI-MOVI-003
  全体や AVI-TIME-004 の機械証明と読み替えない。詳細な境界と coverage は
  `evidence/al274-avi-movi-scan-proof/boundary-analysis.md` を正本とする。
- **AVI stream existence/kind classification bounded exact proof**: `crates/al-media/src/avi.rs`
  の production stream type/kind classification helper/predicate 群を、固定 3 件の
  symbolic declared stream type table、full `usize` stream number、full `[u8; 2]`
  kind で検査する。input narrowing assume は置かず、各 stream type は全 2^32 bit
  pattern、kind は全 2^16 bit pattern を取る。N=3 固定は bounded model scopeで、
  longer stream table、任意長 `Vec<StreamHead>`、strl ordering/missing `strh` を
  含む declaration correspondence は未証明領域に残す。proof は lookup existence、
  type byte preservation、`auds`/`vids`/other complement、first stream selection
  ordering/absence、`wb` only audio payload、`db`/`dc` only video frame、timeline
  ownership、selected-stream attribution、overflow/underflow/panic の不存在を検査する。
  production では `packet_ticks`、`stream_timings`、first `auds`/`vids` selection、
  audio PCM filter、video frame count/extraction filter が同じ helper/predicate 群を
  使う。unknown kind の opaque 保持、`pc` の timeline slot/non-frame 区別、
  nonexistent stream packet の非 fatal 扱いを変えない。`Chunks` iterator、scan
  collection、body slice/lifetime、packet body payload、`strh`/`strf` byte layout、
  timing accumulation、PCM/video decode、I/O、allocation、diagnostic formatting、
  公開 API 全体 no-panic、writer round-trip、MP4 は保証外である。stream kind proof
  Pass を AVI-MOVI-003 全体、AVI-STREAM-002、AVI-TIME-004 の機械証明と読み替えない。
  詳細な境界と coverage は
  `evidence/al274-avi-stream-kind-proof/boundary-analysis.md` を正本とする。
- **AVI-STREAM-002 `strh` declaration field extraction/validation bounded exact proof**:
  `crates/al-media/src/avi.rs` の production length predicateと fixed-prefix
  extraction helperを、full `usize` body length scalarと fixed `[u8; 48]`
  symbolic prefixで検査する。input narrowing assumeは置かない。fixed prefixは
  受理 bodyの先頭 48 byteが取りうる全 bit patternを覆い、48 byte以降の
  trailing payloadは helperが型上観測しない exact reparameterizationで除外する。
  proof は `body_len < 48` reject / `body_len >= 48` accept の exact complement、
  `fcc_type` byte順序保持、offset 20/24/28/32/44 の little-endian u32 decode、
  declaration field viewの completeness、overflow/underflow/panic の不存在を検査する。
  production `avi_layout` の `strl` loopは `parse_strh` を呼び、`parse_strh` は
  同じ length predicateと extraction helperを使って `StreamHead` へ写す。
  `strf` bodyの `Vec` 複製、`has_strh`、body slice/lifetime、iterator/error
  precedenceは shellに残す。`Chunks` iterator、`strl` ordering/missing `strh`を
  含む declaration correspondence、`strf` parsing、WAVEFORMATEX/BITMAPINFOHEADER
  validation、任意長 body slice composition、実 `Vec<StreamHead>`、timing
  accumulation、PCM/video decode、I/O、allocation、diagnostic formatting、公開 API
  全体 no-panic、MP4は保証外である。strh declaration proof Passを AVI-STREAM-002
  全体や AVI-TIME-004 の機械証明と読み替えない。詳細な境界と coverageは
  `evidence/al274-avi-strh-declaration-proof/boundary-analysis.md` を正本とする。
- **AVI-STREAM-002 video `strf` BITMAPINFOHEADER declaration field extraction/validation bounded exact proof**:
  `crates/al-media/src/avi.rs` の production length predicateと fixed-prefix
  extraction helperを、full `usize` body length scalarと fixed `[u8; 40]`
  symbolic prefixで検査する。input narrowing assumeは置かない。fixed prefixは
  受理 bodyの先頭 40 byteが取りうる全 bit patternを覆い、40 byte以降の
  trailing payloadは helperが型上観測しない exact reparameterizationで除外する。
  proof は `body_len < 40` local rejection / `body_len >= 40` extraction の
  exact complement、width offset 4..8、height bit pattern offset 8..12、
  bits per pixel offset 14..16、compression offset 16..20 の little-endian decode、
  height の signed/`unsigned_abs` metadata semantics、declaration field viewの
  completeness、overflow/underflow/panic の不存在を検査する。production `avi_layout`
  は `strf` bodyを `StreamHead.format` へ opaque copyし、first `vids` metadata use site
  の `video_info` は同じ length predicateと extraction helperを使って `VideoInfo` へ写す。
  `strf` presence/existence/copy/ordering、missing `strf` と empty `strf` の区別、
  `strl` ordering/missing `strh`を含む declaration correspondence、audio
  WAVEFORMATEX parsing/validation、BITMAPINFOHEADER decode suitability validation、
  codec string rendering、任意長 body slice composition、実 `Vec<StreamHead>`、timing
  accumulation、PCM/video decode、I/O、allocation、diagnostic formatting、公開 API
  全体 no-panic、MP4は保証外である。strf declaration proof Passを AVI-STREAM-002
  全体や AVI-TIME-004 の機械証明と読み替えない。詳細な境界と coverageは
  `evidence/al274-avi-strf-declaration-proof2/boundary-analysis.md` を正本とする。
- **AVI-STREAM-002 audio `strf` WAVEFORMATEX declaration field extraction/validation bounded exact proof**:
  `crates/al-media/src/wav.rs` の production length predicateと fixed-prefix
  extraction helperを、full `usize` body length scalarと fixed `[u8; 16]`
  symbolic prefixで検査する。input narrowing assumeは置かない。fixed prefixは
  受理 bodyの先頭 16 byteが取りうる全 bit patternを覆い、16 byte以降の
  trailing payload（`cbSize`やextensionを含む）は helperが型上観測しない
  exact reparameterizationで除外する。proofは `body_len < 16` structural
  rejection / `body_len >= 16` extractionの exact complement、format tag
  offset 0..2、channels offset 2..4、sample rate offset 4..8、byte rate
  offset 8..12、block align offset 12..14、bits per sample offset 14..16の
  little-endian decode、declaration field viewとしての `FmtChunk` の
  completeness、overflow/underflow/panicの不存在を検査する。production
  `avi_layout` は audio `strf` bodyを `StreamHead.format` へ opaque copyし、
  first `auds` decode pathは `decode_waveformatex` → `parse_fmt`、probeは
  `parse_fmt`を通して同じ length predicateと extraction helperを使う。
  unsupported format tag、zero channels/sample rate/block align、inconsistent
  block align/byte rateを structural extraction段階で新たに拒否しない。
  `strf` presence/existence/copy/ordering、missing `strf`と empty `strf`の
  区別、`strl` ordering/missing `strh`を含む declaration correspondence、
  first `auds` selection、`wb` packet scan/concatenation、WAVEFORMATEX
  codec/layout semantic validation、PCM sample decode、任意長 body slice
  composition、実 `Vec<StreamHead>`、timing accumulation、partial ingest、
  I/O、allocation、diagnostic formatting、公開 API全体 no-panic、MP4は保証外である。
  audio strf declaration proof Passを AVI-STREAM-002全体や AVI-TIME-004、
  AVI-PCMの機械証明と読み替えない。詳細な境界と coverageは
  `evidence/al274-avi-strf-audio-proof/boundary-analysis.md` を正本とする。
- **AVI-STREAM-002 `strf` capture presence/copy/ordering bounded exact proof**:
  `crates/al-media/src/avi.rs` の production entry classification/capture/
  materialize helperを、full id classification proof、固定 3 件の symbolic
  class selector付き entry列の ordering proof、presence/payloadの materialize proofで検査する。
  各 payloadは full `u8` length selector、
  full `[u8; 2]` payload storageを独立に取り、selectorの剰余写像で
  payload length `{0,1,2}` を作る。length/id/order/byteを制限する
  input narrowing assumeは置かない。proofは exact `strh`/exact `strf`/otherの
  disjoint exhaustive分類、exact `strf`だけの capture更新、no `strf`の
  absence、empty bodyを含む presence、複数 `strf` の last-write-wins、
  non-`strf` non-interference、materialize後の length/content/byte order保存、
  overflow/underflow/panicの不存在を検査する。production `avi_layout` の
  inner loopは全 entryを scan orderで同じ capture helperへ通し、loop外で
  `head.format` を一度だけ materializeする。capture seam内部では missingと
  empty `strf`を区別できるが、materialize後は現行どおりどちらも empty `Vec`
  であり、missing-vs-empty product semanticsは未証明の設計残件である。
  4件以上の entry列、len 3以上の copy、任意長 body slice、実 `Vec` growth、
  `Chunks` iterator、error precedence、missing `strh` filter、実
  `Vec<StreamHead>` accumulation、full declaration correspondence、decode
  correctness、first stream selection、`wb` scan/concatenation、PCM、timing、
  I/O、allocation、diagnostic formatting、公開 API全体 no-panic、MP4は保証外である。
  capture proof Passを AVI-STREAM-002全体や AVI parser correctnessの機械証明と
  読み替えない。詳細な境界と coverageは
  `evidence/al274-avi-strf-capture-proof/boundary-analysis.md` を正本とする。
- **AVI first-audio `wb` selection/order/copy bounded exact proof**:
  固定 3 stream と固定 3 packet に対し、最初の `auds` の exact `wb`
  だけから mux 順に byte 列を作る。各 body の長さは `{0,1,2}`、
  実在 byte は全 bit pattern を取る。PR #289 の既証明 predicate に基づき、
  type class、index 0/1/2/out-of-range、`wb`/non-`wb` を全射で符号化する。
  `kani::assume` や stub は使わない。proof は `decode_layout` が使う
  first selection と `avi_selected_audio_pcm` を呼び、独立 oracle で
  出力長と全 byte の順序・内容を照合する。
  PR #295/#296 の `strf` capture は format、ここでの連結は PCM body の契約。
  非空出力は `decode_waveformatex` から `IngestResult.audio` に反映され、
  空の場合の availability/provenance は従来の shell が扱う。
  runtime fixture は別 stream・non-`wb`・空 `wb` の混在と request bypass
  を確認する。4 件以上の table/packet、3 byte 以上の body、任意長 slice、
  一般の `Vec` growth、動的 table/packet 収集、walker、missing `strh`・
  error precedence、full AVI-STREAM-002、missing-vs-empty の製品意味論、
  first `vids`/映像 extraction、timing、PCM、MP4、writer、corruption、
  公開 API 全体の no-panic は未証明。詳細は
  [境界分析](../../evidence/al274-avi-wb-concatenation-proof/boundary-analysis.md)。
- **AVI-PCM-005 WAVEFORMATEX 接続の bounded proof**:
  `decode_layout` が使う `decode_first_avi_audio` に固定の stream/packet 列を
  渡す。2 stream・4 packet の成功領域では、最初の `auds` の16 byte
  `strf` と先頭1 byteで分割した1 sampleを実 `decode_waveformatex` に
  接続し、mono 8 kHz の宣言と sample 値を独立 oracle で照合する。
  整数4幅の各有効 byteは全 bit pattern、float32/64は両符号のゼロと
  正負の通常値を選ぶ。異常領域は1 stream・最大1 packet で、音声
  streamなし、`wb`なし、空`wb`、空の`strf`が同時にある場合の
  優先を照合する。assume・stubなし。非空 payload を伴う短い `strf`、
  未対応 codec、layout 不正と mid-frame は実パーサーの固定ケースで照合する。
  予算は各 proof 600 秒、ピーク RSS 4 GiB 未満。実パーサー経由の
  部分 ingest と表示文言は deterministic test で確認する。
  未実行の領域は任意 format/packet/PCM 長、全 float 値、一般の
  Vec growth と parser/whole-call symbolic proof。Property overall は
  NotRun を維持する。入力分割と再実行証跡は
  [境界分析](../../evidence/al274-avi-pcm-conversion-proof/boundary-analysis.md)を参照。
- **AVI-PCM-005 Float32 NaN の stereo 接続**:
  固定の 8 kHz stereo `strf` と 2 個の `wb` を
  `decode_first_avi_audio` に渡す。最初の左 channel に全 Float32 NaN 語を
  置き、残りの位置は −0、+1.5、−∞ を照合する。NaN の仮数部 nonzero
  のみを assume し、正負の signaling/quiet の到達を確認する。
  unwind 18、stub なし、予算は 600 秒・ピーク RSS 4 GiB 未満。
  任意形状や別位置の NaN の形式的網羅はこの proof の範囲外とする。
  [実行証跡](../../evidence/al274-nan-classification-integration/verification.md)
- **AVI-STREAM-002 `strh` presence と最初の不正 entry の位置**:
  Required の bounded exhaustive proof。固定 3 entry の各位置に
  `Other`（空の `strf` または `JUNK`）、正常な 48 byte の `strh`、
  不正な 47 byte の `strh` を独立に割り当てる。production の tag
  分類と `parse_strh` を含む presence step の合成を使い、最初の不正
  entry で止まることと、失敗しない場合に正常な `strh` の有無が
  presence に一致することを独立 oracle で照合する。assume・Stub は
  なく、unwinding assertions は有効とする。実パーサーテストは
  stream table への追加の有無、短い `strh` の既存エラー、後続の
  構造エラーより先に返ることを確認する。任意の tag、長さ、payload、
  実 walker、任意個数の `strl`、全宣言対応、timing、PCM、公開 API
  全体の no-panic には拡張しない。詳細は
  [境界分析](../../evidence/al274-avi-strh-presence-proof/boundary-analysis.md)。
- **AVI-TIME-004 ストリーム開始 tick**:
  Required の局所算術 proof。`dwStart` と `dwScale` の全 `u32` 入力対で
  `avi_stream_start_tick` が `i64::MAX` 以下の積を正確に返し、
  超過を拒否することを照合する。oracle は幅拡張した `u64` の積を使う。
  `assume`・stub・反復 bound はない。実 `packet_ticks` の回帰テストは
  非ゼロの初回 tick と、開始 tick の overflow に対する既存の `Malformed`
  を確認する。remainder、packet 増分・累積、stream 間の分離、PCM、
  parser 全体は証明対象外。詳細は
  [境界分析](../../evidence/al274-avi-clock-start-proof/boundary-analysis.md)。
- **AVI-TIME-004 packet clock advance**:
  Required の局所算術 proof 2 件。`dwSampleSize != 0` では、全 `u32` の
  `dwScale`/`dwSampleSize`/payload length と、caller が 0 初期化し毎回
  正規化する事前条件を満たす remainder に対して、`tick_advance` が
  Euclidean division の商を正確な tick 増分として返し、剰余を次の
  packet へ引き継ぎ、`i64` に表現できる商の受理と表現できない商の
  拒否が exact complement であることを照合する。`dwSampleSize == 0`
  では `dwScale` だけを返し remainder を変えないことを照合し、
  分割の合計で全 case を覆う。payload length は AVI chunk size 由来の
  `u32` 全域で、到達不能な全 `usize` には広げない。assume は
  remainder の事前条件だけで、stub・反復 bound はない。
  変数除数の全 symbolic 除算は bit-blast CDCL SAT では実用予算に
  収まらない(600 秒 timeout、停滞は solver 段)ため、boundary 確定後の
  実行技術として sampled proof は `#[kani::solver(bitwuzla)]` を宣言する。
  solver は証明技術であり入力領域・oracle・境界を変えない。
  bitwuzla 0.9.1 のない環境では fail-closed の not_run になる。
  複数 packet の累積、stream 間の分離、開始 tick との合成、PCM、
  parser 全体は証明対象外。詳細は
  [境界分析](../../evidence/al274-avi-clock-advance-proof/boundary-analysis.md)。
- **AVI-TIME-004 stream clock state composition**:
  Required の局所 state proof 3 件。production `packet_ticks` が使う
  scalar seam `avi_stream_clock_initial` / `avi_stream_clock_step` を対象に、
  全 `u32` `dwStart`/`dwScale` の初期 tick 受理/拒否と初期 remainder 0、
  `dwSampleSize != 0` / `== 0` exact complement の 1 packet step を照合する。
  step 側は full `u32 scale`/`sample_size`/payload length、full `i64` current
  tick、sampled の内部 state 事前条件 `remainder < dwSampleSize` を使い、
  返却 pre-tick、post-state `checked_add`、remainder 受け渡し、商 overflow
  と加算 overflow の拒否 complement を独立 oracle と照合する。payload
  length は AVI chunk size 由来の `u32` 全域で、current tick を非負へ
  narrow しない。error は allocation のない scalar variant で検証し、
  `packet_ticks` が既存の `Malformed` 文言へ 1 箇所で写像する。
  sampled step は clock advance と同じ全 symbolic 変数除数除算を含むため
  `#[kani::solver(bitwuzla)]` を宣言する。solver は証明技術であり入力
  領域・oracle・境界を変えない。複数 packet の累積 invariant、任意長
  packet 列、stream separation/interleaving、PCM、parser 全体は証明対象外。
  詳細は
  [境界分析](../../evidence/al274-avi-clock-composition-proof/boundary-analysis.md)。
- **coverage の残り**: sample table は単一 chunk の uniform 形のみ
  (multi-chunk `stsc`・複数 `stts` run・`elst`/`edts`・配列形
  `stsz` は未生成)。`fpcm`/`fl32`/`fl64` の PCM
  復号は未生成。`in24`/`in32` と unsigned `lpcm` の integer decode は
  deterministic integration matrix に追加済みだが、multi-channel/frame
  interleaving と float の container integration は残る。AVI は先頭 `vids`/`auds`
  各 1 本(`dc`/`pc` kind・`idx1`・非 DIB 圧縮・`dwLength` ずれは
  未生成)。free/mdat 先頭 MP4 の `detect_format` 非認識は
  signature-rule property の分岐に依存する。

## 手法適合候補: 第 2 標的以降(固定昇格路ではない)

| 器 | 候補標的 | 根拠 |
| --- | --- | --- |
| Kani | MP4 `decode_mp4`(`mp4.rs:1187`、純粋 `&[u8]` 入口)・AVI `decode_avi`(`avi.rs:370`、`VideoFeatureConfig` 併用)の任意入力安全+round-trip | **第 2 標的として proptest+Kani harness を導入済み**(本書 §第 2 標的)。WAV と同型の hardened layout を持ち、第 1 標的の harness 形がそのまま移植できる |
| Kani | `al-job` job 状態遷移関数・tolerance compare 算術 | 単位の小さい決定的関数で bounded 化しやすい |
| TLA+ | `al-job` `runner.rs` の resume/cancel、`fsutil` staged publish の順序 | 順序・設計レベルの問いであり、設計モデルとして写す。pstack `statechart` skill で結果を解釈する |
| Lean 4 | `al-locate`/`al-analysis` の解析数学不変量(spectral/feature 恒等式)・baseline compare の決定性 | 全サイズで成立する性質で、文書化された promise に限る |

synthesis.md §4.3 の Kani 標的表には `RevisionedStore` 不変量
(revision 単調・CAS 意味) が挙がるが、実体は `ui/src/view-state.ts`
の TypeScript 実装であり Rust Kani の標的に載らない。Rust D 層
では対象外として扱い、検証が要るなら TypeScript 側の property
test(fast-check 等)で別途扱う — 同じ property 名を勝手に
Rust 標的へ読み替えないのが、model/product 区別の約束である。

## Kani 実行環境と provision runbook

`cargo kani` は Windows native では動かず、Linux/macOS が対象。
本 lane は `tools/run-formal-kani.mjs` が実行環境を検出する形に
なっている(`mise run test-formal-kani` が入口)。

1. native(Linux/macOS)で `cargo kani` が使えればそのまま実行。
2. Windows では `wsl.exe -l -q` の distro を列挙し、WSL 内の
   `cargo kani --version` が通る distro を使う。`/mnt` 経由の
   ビルド I/O を避けるため、cargo が必要とする source tree
   (Cargo.toml/Cargo.lock/.cargo/crates/dictionaries —
   al-core/build.rs の lockfile 走査と al-media lib test の
   crate 外 include_str! が要る最小集合)を
   `~/.cache/al-formal-kani/src` へ mirror してから実行する。
   cargo の target-dir 設定・env 変数は変更せず、build 出力は
   mirror 内の既定 `./target` に収まり、Windows 側 repo の
   `target/` には異 OS の artifact を書き込まない。mirror 更新は
   `target/` だけ保持して source を再展開するため、dep build
   cache は再実行間で持続する。
3. 環境不在・未 provision では verdict `not_run`/`unsupported` +
   理由 + provision 手順を出力して exit 0。環境不在は lane
   失敗ではない(POLICIES §3)。実走して verification 結果が
   出れば `pass`/`fail` で exit 0/1。kani-driver は harness ごとの
   結果を process 終了まで flush しないため、lane は各
   `kani_proofs` proof を `cargo kani -p al-media --tests
   --harness <name>` で逐次実行し、完了した proof の verdict を
   個別に保持する(`#[test]` proptest は対象外)。
   `AL_KANI_LOG_DIR` を指定すると、各 harness の raw 出力と最終
   JSON verdict がその dir に残る(証拠記録用の env-gated 機能)。
   `AL_KANI_HARNESSES="a,b,c"` で登録名の subset だけを実行できる
   (al#274 で追加した env-gated 機能 — 未指定は全件で既定挙動
   不変、未登録名は fail-closed で not_run)。

provision 手順(WSL2 Ubuntu 内):

```bash
cargo install --locked kani-verifier
cargo kani setup    # CBMC toolchain を ~/.kani に展開する
```

## verdict の実測(2026-11-24 residual run)

WSL2 `Ubuntu`(kani-verifier 0.68.0 + CBMC 6.11.0、envelope
RAM 31GiB + swap 8GiB・16 vCPU、無競合)で sync commit `342aea7`
に対して本 lane を実走した(各 harness 45min budget)。verdict
は `not_run` — **1/9 verified**、fail-closed exit 0。

- `detect_format_signature_rules`(unwind 8)のみ
  `VERIFICATION: SUCCESSFUL`(169 checks、0.63s)。
- `decode_never_panics_on_bounded_input` は envelope-bound:
  cbmc RSS が ~1GiB/min で増大し ~30.4GiB / free 0GiB で budget
  切れ。31GiB 物理 envelope が原因なので、時間を増やしても
  この box では verdict が取れない。
- 残り 7 件は solver-bound: RSS 3.3–11.4GiB で頭打ちの SAT
  grind で 45min 未収束。メモリ余力が残るため、より大きな
  budget または専用 runner では verdict が取れる見込みが残る。
- `VERIFICATION: FAILED` + counterexample は 0 件 —
  環境起因 fail でも反例 fail でもなく budget 未収束。

各 harness の raw 出力・lane verdict・環境記録は
`evidence/al256/residual/`、実行台帳は
`evidence/al256/verification.md` §residual が持つ。上記 8 件の
未収束は al#274 で支配要因分析・proof 分割を行った —
再構成後の harness 構成・verdict は `evidence/al274/` と次節の
記録を参照。

## stub モデル化の判断記録(al#274、2026-11-25)

al#274 の solver 固定床に対し、test-only の `#[kani::stub]` を代表
3 proof で計測した。product `crates/al-media/src/` は変更せず、stub
model は `crates/al-media/tests/kani_stub_models/mod.rs` に閉じる。
Kani 0.68.0 ではこの attribute が unstable なため、lane runner は
`cargo kani` に常時 `-Z stubbing` を渡す。これは属性機構を有効化
するだけで、stub attribute を持たない harness の検証意味論は変えない。

### 採用した stub

- `std::fmt::format -> kani_stub_models::fmt_format_empty` を
  `wav_reads_never_panics_unsigned` と
  `read_wav_range_never_panics_signed` に適用した。replacement は
  空文字列を返すだけで、formatting loop・`PadAdapter`・memchr scan を
  proof から外す。
- 採用根拠: 両 proof は decode/read の `Result` を捨て、panic しない
  ことだけを検証し、`MediaError::reason` の人間向け文字列・error
  message の内容・formatting 自体の panic/alloc 挙動を property に
  使わない。したがって診断文字列を空にしても、これらの proof が
  検証する契約は変わらない。
- 検証外になるもの: error message の内容、formatting 自体の
  panic/alloc 挙動、message 長に依存する allocation 挙動。これらは
  product の parse/write/memory-safety 契約ではなく診断表現の挙動と
  して分離する。

### 採用しなかった stub

- `std::alloc::handle_alloc_error` を infeasible にする replacement は
  semantic 上 `--no-malloc-may-fail` と整合するが、ablation では
  failure endpoint の `rt_error` event を消せただけで、代表 proof の
  wall-clock・peak RSS・product 側到達を有意に改善しなかった。
  Layout 計算・capacity overflow・`TryReserveError` 分岐・RawVec grow・
  pointer validity 計装は残るため採用しない。
- `mp4_writer_output_decodes` への fmt stub は contract-equivalent
  ではない。decode 結果の `a.codec == "pcm_s16le"` は `format!` で
  作られる文字列を直接 assert するため、空文字列化は proof 自体を
  壊す。
- `std::fmt::write` fallback は測定・採用しない。compile smoke で
  `std::fmt::format` 指定が `format!` lowering 先へ実際に解決し、
  verbose 上 target 経路が消えることを確認できたためである。
- pointer/slice validity instrumentation(`to_isize`・
  `same_allocation`)、`memcmp`、tag/codec 文字列、Vec/RawVec private
  internals は stub しない。これらは memory-safety や parse/write の
  検証意味論そのものであり、no-op 化は等価モデル化ではなく検証弱化に
  なる。

### ablation の実測要約

600s cap の baseline/fmt-only/alloc-only/combined matrix(補助証拠)
では、fmt stub は WAV 2 proof で `memchr`/`PadAdapter` event を 0 にし、
no-stub control が product/testkit function event 0 件で stdlib 計装内に
留まったのに対し、`wav_layout` iteration 16–19 まで到達した。一方で
verdict は 600s では得られず、wall-clock は cap で同じ、unsigned の
peak RSS は増えた。range では peak RSS が 8471→6744MiB に下がった。
したがって fmt stub は「診断 formatting の人工的な床」を除去して次の
支配因へ進めるが、それだけで代表 proof の verdict を取れるほど
solver 時間を下げるものではない。

採用後の canonical 代表 subset(1500s/proof、2026-11-25)でもこの解釈が
確認された。fmt stub を採用した WAV 2 proof では `Stub:` 解決と
`memchr`/`PadAdapter` 0 件が残り、range は `wav_layout` iteration 29、
unsigned は `decode_samples` まで到達した。しかし両者とも timeout で、
peak RSS は range 10324MiB・unsigned 13762MiB だった。fmt stub を採用
しない `mp4_writer_output_decodes` も timeout(peak RSS 7150MiB、
`write_mp4` 到達)であり、3 件とも `VERIFICATION: SUCCESSFUL` / `FAILED`
は得られなかった。したがって canonical でも「床は浅い診断経路から
product 側へ移ったが、verdict が取れるほど solver 時間は下がらない」
という結論を維持する。

残る支配因は pointer/slice validity instrumentation(`to_isize`・
`same_allocation`)、slice bounds panic machinery、parser の分岐、
RawVec/Layout/capacity 計算である。これらは検証対象の安全性・parse
意味論に属し、等価性を保ったまま `#[kani::stub]` で除去できる候補
ではない。詳細な計測表・raw log・canonical verdict は
`evidence/al274/stub-spike/` を参照する。

## 検証と再実行

正規入口は mise task である。

- `mise run test-formal`: native の proptest と決定的接続テストを
  `formal_wav`、`formal_containers`、`pcm_nan_classification` で再実行する。
- `mise run test-formal-kani`: Kani lane。env-detect の結果に
  応じて pass/fail/not_run/unsupported を JSON verdict で返す。
  登録 harness は 125 件(canonical local 106 + legacy inventory 19)。
  canonical local の内訳は WAV local 21 + MP4/AVI/format local 85。group 単位の正本は
  runner registry と coverage matrix であり、legacy inventory は WAV/container/format whole-call 19。
  `AL_KANI_HARNESS_GROUP="wav-fmt"` は WAV-FMT-005 の 2 proof、
  `"wav-writer-structure"` は WAV-WRITER-009 の 2 proof、
  `"wav-riff"` は WAV-RIFF-002 の
  1 proof、`"wav-chunk-scan"` は
  WAV-CHUNK-003/WAV-SCAN-004 の 2 proof、`"wav-range"` は
  WAV-RANGE-008 の 2 proof、`"wav-pcm-layout"` は
  WAV-PCM-LAYOUT-006 scalar validation の 1 proof、`"wav-pcm-conversion"` は
  WAV-PCM-CONV-007 integer conversion subboundary の 4 proof、`"wav-pcm-float-conversion"` は
  WAV-PCM-CONV-007 float conversion subboundary の 2 proof、
  `"wav-writer-integer-encode"` は同 Property の writer integer encode scalar
  subboundary の 3 proof、`"wav-writer-float-encode"` は同 Property の writer
  float encode scalar subboundary の 2 proof、`"mp4-avi-boundary"` は
  MP4-BOX-002/AVI-CHUNK-001 の 2 proof、`"mp4-scan"` は MP4-SCAN-003
  の 1 proof、`"mp4-table-chunk-map"` は MP4-TABLE-005 stsc expansion/chunk-map
  materialization subboundary の compositional split 14 proof、`"mp4-table-time"` は stts/ctts/PTS time accumulation finite-shape subboundary の 3 proof、`"mp4-table-finite-shape"` は spc 3/4・sizes len 3/4・multi-chunk end-to-end finite-shape subboundary の 6 proof、`"mp4-pcm-declaration"` は MP4-PCM-DECL-006 declaration/capability
  の 2 proof、`"mp4-pcm-first-selection"` は MP4-PCM-EXTRACT-007 C6 fixed 2-entry
  first PCM selection の 1 proof、`"mp4-pcm-first-selection-len3"` は同 C6 fixed 3-entry
  first PCM selection の 1 proof、`"mp4-pcm-first-selection-bounded-len"` は同 C6
  bounded-length（prefix 長 0..=4）first PCM selection の 1 proof、
  `"mp4-pcm-first-selection-bounded-len6"` は同 C6 bounded-length-6
  （prefix 長 0..=6）first PCM selection の 1 proof、
  `"mp4-pcm-first-selection-bounded-len8"` は同 C6 bounded-length-8
  （prefix 長 0..=8）first PCM selection の 1 proof、
  `"mp4-pcm-first-selection-bounded-len12"` は同 C6 bounded-length-12 tail-window
  （len 9..=12、positions 8..=11 symbolic、len8 との union で prefix 長 0..=12）
  first PCM selection の 1 proof、
  `"mp4-pcm-first-selection-bounded-len16"` は同 C6 bounded-length-16 tail-window
  （len 13..=16、positions 12..=15 symbolic、len8/len12-tail との union で prefix 長 0..=16）
  first PCM selection の 1 proof、
  `"mp4-pcm-first-selection-bounded-len18"` は同 C6 bounded-length-18 tail-window
  （len 17..=18、positions 16..=17 symbolic、union で prefix 長 0..=18）
  first PCM selection の 1 proof、
  `"mp4-pcm-first-selection-bounded-len19"` は同 C6 bounded-length-19 tail-window
  （len 19、position 18 symbolic、union で prefix 長 0..=19）
  first PCM selection の 1 proof、
  `"mp4-pcm-first-selection-bounded-len20"` は同 C6 bounded-length-20 tail-window
  （len 20、position 19 symbolic、union で prefix 長 0..=20）
  first PCM selection の 1 proof、
  `"mp4-pcm-connection"` は MP4-PCM-EXTRACT-007 C1/C2/C5 prefix-transition connection
  の 4 proof、`"mp4-c1-production-seam"` は C1 append finite-prefix production refinement の 1 proof、
  `"mp4-c1-chunk-loop"` は C1 two-chunk append composition refinement の 1 proof、
  `"mp4-c1-size-exhaustion"` は C1 size-exhaustion / first-error ordering refinement の 1 proof、
  `"mp4-c1-caller-loop"` は production `build_chunk_map` の first-error stop / trailing rejection finite witness の 2 proof、
  `"mp4-c1-caller-success"` は production `build_chunk_map` の accepted ordered concatenation/index correspondence finite refinement の 1 proof、
  `"mp4-c1-arbitrary-caller"` は production `append_chunk_samples` の arbitrary-prefix unit append transition refinement の 1 proof、
  `"mp4-c1-caller-adapter"` は production `append_chunk_map_entry` / `finish_chunk_map` seam の arbitrary-prefix step / terminal contract refinement、C1-PC-OL1a representative outer-loop seam witness、C1-PC-OL1b symbolic index quantification の 2 proof、
  `"mp4-c1-spc2-outer-seam"` は C1-PC-SPC2-OL1 spc=2 outer-loop seam composition の 4 proof、
  `"mp4-pcm-extraction"` は MP4-PCM-EXTRACT-007 scalar subboundary
  の 5 proof、`"mp4-pcm-stream-copy"` は MP4-PCM-EXTRACT-007 stream-copy subboundary
  の 2 proof、`"mp4-pcm-decode"` は MP4-PCM-EXTRACT-007 decode validation composition
  と fixed stereo/two-frame integer/float stream ordering/interleaving の 7 proof、
  `"mp4-pcm-float-conversion"` は MP4-PCM-EXTRACT-007 float scalar conversion の 2 proof、
  `"avi-movi-tag"` は AVI-MOVI-003 tag identity の 1 proof、
  `"avi-movi-composition"` は AVI-MOVI-003 movi entry composition の 1 proof、
  `"avi-movi-scan"` は AVI-MOVI-003 movi scan collection の 1 proof、
  `"avi-stream-kind"` は AVI stream existence/kind classification の 1 proof、
  `"avi-strh-declaration"` は AVI `strh` declaration field extraction/validation
  の 1 proof、`"avi-strf-declaration"` は AVI video `strf` BITMAPINFOHEADER
  declaration field extraction/validation の 1 proof、
  `"avi-strf-audio-declaration"` は AVI audio `strf` WAVEFORMATEX declaration
  field extraction/validation の 1 proof、`"format-signature"` は container
  format signature detection の 1 proof、`"avi-strf-capture"` は AVI `strf` capture
  presence/copy/ordering の 3 proof、`"avi-wb-concatenation"` は AVI
  first-audio `wb` selection/order/copy の 1 proof、`"avi-pcm-nan"` は
  Float32 NaN stereo 接続の 1 proof、`"avi-strh-presence"` は
  AVI `strh` presence と最初の不正 entry の位置の 1 proof、
  `"avi-clock-start"` は AVI-TIME-004 の開始 tick の 1 proof、`"avi-clock-advance"` は
  AVI-TIME-004 の packet clock advance の 2 proof、`"avi-clock-composition"` は
  AVI-TIME-004 の stream clock state composition の 3 proof を選択する。group と subset
  指定は排他で、未指定は全件の既定挙動である。lane verdict は
  per-harness detail に加え、選択 proof 数・verified proof 数・
  total elapsed ms・max observed RSS KiB・計測可否を持つ additive
  `cost_summary` を返す。
- `AL_KANI_HARNESS_GROUP=wav-riff AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  WAV RIFF size/input length の scalar exact complement を再実行する。
  raw log の `VERIFICATION:- SUCCESSFUL`、300 秒以内、ピーク RSS 4 GiB 未満を確認する。
  変更時は `wav-chunk-scan`、`wav-range` と `al-media` の回帰テストも実行する。
- `AL_KANI_HARNESS_GROUP=wav-pcm-conversion AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  WAV integer PCM byte-to-f64 conversion の scalar exactness を再実行する。
  raw log の `VERIFICATION:- SUCCESSFUL`、300 秒以内、ピーク RSS 4 GiB 未満を確認する。
  変更時は `wav-pcm-layout`、`wav-range` と `al-media` の回帰テストも実行する。
- `AL_KANI_HARNESS_GROUP=wav-pcm-float-conversion AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  WAV float PCM byte-to-f64 conversion の scalar exactness/classification を再実行する。
  raw log の `VERIFICATION:- SUCCESSFUL`、300 秒以内、ピーク RSS 4 GiB 未満を確認する。
  f32 NaN payload/sign exactness は証明範囲外である。変更時は `wav-pcm-conversion`、
  `wav-pcm-layout` と `al-media` の回帰テストも実行する。
- `AL_KANI_HARNESS_GROUP=wav-writer-integer-encode AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  WAV S16/S24/S32 sample encode の exact proof を再実行する。
  lane verdict と各 raw log の `VERIFICATION:- SUCCESSFUL` を照合し、
  目標 300 秒/proof、上限 600 秒/proof、peak RSS 4 GiB 未満を確認する。
  変更時は `wav-pcm-conversion`、`wav-pcm-float-conversion`、`wav-pcm-layout`
  と `mise run test al-media`、`mise run test-formal` も実行する。
- `AL_KANI_HARNESS_GROUP=wav-writer-float-encode AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  Float32 / Float64 の writer スカラーを再検証する。lane `pass` と各 raw
  `VERIFICATION:- SUCCESSFUL`、目標 300 秒/proof・上限 600 秒/proof・
  peak RSS 4 GiB 未満を確認する。変更時は `wav-writer-integer-encode`、
  `wav-pcm-float-conversion`、`wav-pcm-layout`、`mise run test al-media`、
  `mise run test-formal` も実行する。
- `AL_KANI_HARNESS_GROUP=mp4-table-chunk-map AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 sample table の stsc expansion/chunk-map materialization 局所契約を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  変更時は `mp4-scan`、`mp4-avi-boundary`、`mp4-pcm-declaration` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-table-time AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 stts/ctts/PTS time accumulation finite-shape proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  変更時は `mp4-table-chunk-map`、`mp4-table-finite-shape` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-table-finite-shape AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 spc 3/4・sizes len 3/4・multi-chunk end-to-end finite-shape proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  end-to-end composition は u8 bounded scalar であり、full-width overflow exactness は append seam の証拠と合成して読む。
  current fresh verdict は proof-cost decomposition 後に Pass で、historical pre-refactor Pass/cost を current assurance へ転用しない。原因分析・cost profile・mutation/revert 証拠は `evidence/al274-mp4-finite-shape-cost/` を参照する。
  変更時は `mp4-table-chunk-map`、`mp4-table-time` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 fixed 2-entry first PCM selection の first-match/skip-first/complement を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  変更時は `mp4-pcm-declaration`、`mp4-pcm-decode` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-pcm-connection AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 C1/C2/C5 prefix-transition connection の 4 proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  任意長は documented induction、4+ entries/multi-chunk/3ch/float stream は parser oracle の補完であり、
  この lane の Pass を任意長 machine-checked theorem へ転用しない。変更時は関連する既存 group と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-c1-production-seam AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 C1 append finite-prefix production refinement の 1 proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  この lane は 1 chunk/2 sample の seam だけを検査し、任意長 production connection や chunk loop composition の
  Pass へ転用しない。変更時は `mp4-pcm-connection`、`mp4-table-chunk-map` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-c1-chunk-loop AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 C1 two-chunk append composition refinement の 1 proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  この lane は exact sizes len=2、spc 1+1、固定 sd representative の proof shell だけを検査し、production loop 全体や
  arbitrary-length production connection の Pass へ転用しない。変更時は `mp4-c1-production-seam`、`mp4-pcm-connection`、`mp4-table-chunk-map` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-c1-size-exhaustion AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 C1 size-exhaustion / first-error ordering refinement の 1 proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  この lane は exact sizes len=1、spc 1+1、固定 sd representative の proof shell だけを検査し、production loop 全体、trailing exhaustion、
  arbitrary-length production connection の Pass へ転用しない。変更時は `mp4-c1-production-seam`、`mp4-c1-chunk-loop`、`mp4-pcm-connection`、`mp4-table-chunk-map` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-c1-caller-loop AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 C1 production caller loop の first-error stop / trailing rejection finite witness 2 proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  この lane は isolated finite witness だけを検査し、production caller loop 全体、accepted ordered concatenation/index refinement、
  arbitrary-length production connection の Pass へ転用しない。変更時は `mp4-c1-size-exhaustion`、`mp4-c1-chunk-loop`、`mp4-c1-production-seam`、`mp4-pcm-connection`、`mp4-table-chunk-map` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-c1-caller-success AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 C1 production caller accepted ordered concatenation/index correspondence finite refinement の 1 proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  この lane は fixed 2 chunk/3 sample finite seam だけを検査し、production caller loop 全体や arbitrary-length production connection の Pass へ転用しない。
  変更時は `mp4-c1-caller-loop`、`mp4-c1-size-exhaustion`、`mp4-c1-chunk-loop`、`mp4-c1-production-seam`、`mp4-pcm-connection`、`mp4-table-chunk-map` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-c1-arbitrary-caller AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 C1 production append の arbitrary-prefix unit transition refinement 1 proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、実測 cost を確認する。
  この lane は spc=1 の append 1 transition と `2^40` 以下の allocation-model prefix だけを検査し、production caller loop 全体、spc!=1、cross-language oracle equivalence、Property overall の Pass へ転用しない。
  変更時は `mp4-c1-caller-success`、`mp4-c1-caller-loop`、`mp4-c1-size-exhaustion`、`mp4-c1-chunk-loop`、`mp4-c1-production-seam`、`mp4-pcm-connection`、`mp4-table-chunk-map` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-c1-caller-adapter AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 C1 production caller adapter の arbitrary-prefix step / terminal contract refinement、C1-PC-OL1a representative outer-loop seam witness、C1-PC-OL1b symbolic index quantification の 2 proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、実測 cost を確認する。
  この lane は spc=1 の adapter 1 transition、finite terminal witness、非零代表 index seam、長1..=4 finite expanded input上の symbolic index quantification だけを検査し、production outer loop 全体、arbitrary prefix と index pairing の合成、spc!=1、allocation/Vec frame、sentinel conversion、cross-language oracle equivalence、Property overall の Pass へ転用しない。
  変更時は `mp4-c1-arbitrary-caller`、`mp4-c1-caller-success`、`mp4-c1-caller-loop`、`mp4-c1-size-exhaustion`、`mp4-c1-chunk-loop`、`mp4-c1-production-seam`、`mp4-pcm-connection`、`mp4-table-chunk-map` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-c1-spc2-outer-seam AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 C1 spc=2 outer-loop seam composition の 4 proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、実測 cost を確認する。
  この lane は len4 fixed/position 0..3 finite case split・empty initial stateの 1 iteration seam だけを検査し、production outer loop 全体、arbitrary prefix composition、Vec frame/allocation、arbitrary spc/spc>=3、missing/trailing synthesis、stsc expansion、sentinel conversion、cross-language oracle equivalence、Property overall の Pass へ転用しない。
  変更時は `mp4-c1-caller-adapter`、`mp4-c1-arbitrary-caller`、`mp4-c1-caller-success`、`mp4-c1-caller-loop`、`mp4-c1-size-exhaustion`、`mp4-c1-chunk-loop`、`mp4-c1-production-seam`、`mp4-pcm-connection`、`mp4-table-chunk-map` と native parser test も確認する。
- `sh evidence/al274-mp4-c1-caller-loop-induction/check-c1-caller-loop-induction.sh`（WSL）:
  MP4 C1 spc=1 caller-loop result induction model を再実行する。exact output と post-revert SHA-256、0.12 s 級の実測 cost を確認する。
  この artifact は independent model であり、production caller loop 全体や Property overall の Pass へ転用しない。
- `AL_KANI_HARNESS_GROUP=mp4-pcm-extraction AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 sample byte range / integer PCM scalar conversion の局所契約を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  変更時は `mp4-table-chunk-map`、`mp4-scan`、`mp4-avi-boundary`、`mp4-pcm-declaration` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-pcm-stream-copy AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 bounded sample-stream materialization/copy composition の局所契約を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  変更時は `mp4-pcm-extraction`、`mp4-table-chunk-map`、`mp4-scan`、`mp4-avi-boundary`、`mp4-pcm-declaration` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-pcm-decode AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 decode validation composition と fixed small integer/float stream ordering/interleaving の 7 proof を再実行する。
  raw log の proof 結果、unwinding assertion、600 秒以内、ピーク RSS 4 GiB 未満を確認する。
  変更時は `mp4-pcm-float-conversion`、`mp4-pcm-extraction` および変更範囲に応じた `mp4-pcm-stream-copy`、`mp4-table-chunk-map`、`mp4-pcm-declaration` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=mp4-pcm-float-conversion AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  MP4 float scalar conversion の 2 proof を再実行する。raw success と
  lane `pass`、600 秒以内・peak RSS 4 GiB 未満を確認する。
  変更時は `mp4-pcm-decode`、`mp4-pcm-extraction`、`mise run test al-media`、
  `mise run test-formal` も実行する。
- `AL_KANI_HARNESS_GROUP=avi-wb-concatenation AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  この局所契約の再実行。`AL_KANI_LOG_DIR` で raw log と verdict を保持し、
  exit 0 だけでなく `pass` と `VERIFICATION:- SUCCESSFUL` を確認する。
- `AL_KANI_HARNESS_GROUP=avi-pcm-integration AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  AVI から実 PCM decoder への接続と優先順位を再実行する。関連変更時は
  `avi-wb-concatenation`、`avi-strf-audio-declaration` と
  `mise run test-formal` も実行する。
- `AL_KANI_HARNESS_GROUP=avi-pcm-nan AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  WAVEFORMATEX の固定 Float32 stereo 接続の 1 proof。`mise run test-formal` で公開経路も確認する。
- `AL_KANI_HARNESS_GROUP=avi-strh-presence AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  `strh` presence の局所契約を再実行する。変更時は `avi-strh-declaration`、
  `avi-strf-capture`、`avi-wb-concatenation` と native parser test も確認する。
- `AL_KANI_HARNESS_GROUP=avi-clock-start AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  開始 tick の全域 proof を再実行する。raw log の proof 結果、600 秒以内、
  ピーク RSS 4 GiB 未満を確認する。開始 tick の変更時は
  `avi-strh-presence`、`avi-strh-declaration`、`avi-stream-kind` と
  `al-media` の回帰テストも実行する。
- `AL_KANI_HARNESS_GROUP=avi-clock-advance AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  packet clock advance の 2 proof を再実行する。raw log の proof 結果、
  600 秒以内、ピーク RSS 4 GiB 未満を確認する。sampled proof は
  `#[kani::solver(bitwuzla)]` を宣言しており、bitwuzla binary が
  PATH にない環境では fail-closed の not_run になる。
  advance 算術の変更時は `avi-clock-start` と `al-media` の回帰テストも
  実行する。複数 packet 累積・stream 分離・parser 全体へは拡張しない。
- `AL_KANI_HARNESS_GROUP=avi-clock-composition AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`:
  stream clock state composition の 3 proof を再実行する。raw log の proof
  結果、600 秒以内、ピーク RSS 4 GiB 未満を確認する。sampled step proof は
  `#[kani::solver(bitwuzla)]` を宣言しており、bitwuzla binary が PATH に
  ない環境では fail-closed の not_run になる。state composition の変更時は
  `avi-clock-start`、`avi-clock-advance` と `al-media` の回帰テストも実行する。
  複数 packet 累積・stream 分離・parser 全体へは拡張しない。
- 変異 fail 証拠・実行環境・sync commit SHA・verdict 表は
  `evidence/al256/verification.md` と `actions.jsonl`、al#274
  の分析・分割・再実走記録は `evidence/al274/` が持つ。

## Sources and Relations

- Issue: <https://github.com/scarecrow173/audio-lens/issues/256>
- 継続 Issue: <https://github.com/scarecrow173/audio-lens/issues/274>(solver-bound 原因調査・budget 削減)
- 設計正本: `G:/repositry/audio-products/.devin/verify-env-survey/synthesis.md` §4.3
- 対象コード: `crates/al-media/src/wav.rs`・`crates/al-media/src/mp4.rs`・
  `crates/al-media/src/avi.rs`・`crates/al-media/src/format.rs`・
  `crates/al-media/tests/formal_wav.rs`・
  `crates/al-media/tests/formal_containers.rs`
- lane runner: `tools/run-formal-kani.mjs`
- 証拠台帳: `evidence/al256/`・`evidence/al274/`・
  `evidence/al274-proof-redesign/`・`evidence/al274-chunk-scan-proof/`・
  `evidence/al274-mp4-avi-proof/`・`evidence/al274-mp4-scan-proof/`・
  `evidence/al274-mp4-table-chunk-map-proof/`・
  `evidence/al274-mp4-table-residual-proof/`・
  `evidence/al274-mp4-pcm-declaration-proof/`・
  `evidence/al274-mp4-pcm-extraction-proof/`・
  `evidence/al274-mp4-pcm-stream-copy-proof/`・
  `evidence/al274-avi-movi-tag-proof/`・`evidence/al274-avi-movi-composition-proof/`・
  `evidence/al274-avi-movi-scan-proof/`・`evidence/al274-avi-stream-kind-proof/`・
  `evidence/al274-avi-strh-declaration-proof/`・
  `evidence/al274-avi-strf-declaration-proof2/`・
  `evidence/al274-avi-strf-audio-proof/`・
  `evidence/al274-avi-strf-capture-proof/`・
  `evidence/al274-avi-wb-concatenation-proof/`・
  `evidence/al274-avi-strh-presence-proof/`・
  `evidence/al274-avi-clock-start-proof/`・
  `evidence/al274-avi-clock-composition-proof/`
- 関連 skill: `.agents/skills/verify-audio-lens/SKILL.md` の
  Formal verification 節
