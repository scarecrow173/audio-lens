---
id: "SPEC-034FormalVerification256"
type: "spec"
status: "proposed"
title: "AudioLens 検証仕様書 (Verification Specification): WAV codec / MP4・AVI container / 形式判定・PCM 変換の Property・保証・検証設計 (Issue #256/#274/#278)"
created: "2026-11-20"
updated: "2026-12-12"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/256"
    - "https://github.com/scarecrow173/audio-lens/issues/274"
    - "https://github.com/scarecrow173/audio-lens/issues/278"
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
  depends-on:
    - "POLICIES.md"
    - "docs/specs/formal-verification-boundary.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/specs/formal-verification-boundary.md"
    - "docs/specs/validation-strategy.md"
    - ".agents/skills/verify-audio-lens/SKILL.md"
  refines: []
  refined-by: []
  derives-from: []
  derived-by: []
  verifies: []
  verified-by: []
  references:
    - "evidence/al274-kani-coverage-matrix/coverage-matrix.json"
    - "evidence/al274-kani-coverage-matrix/coverage-matrix.md"
    - "evidence/al256/"
    - "evidence/al274/"
  defers: []
  deferred-by: []
---

# AudioLens 検証仕様書 (Verification Specification)

本書は AudioLens の検証仕様書であり、POLICIES.md §6.6 の責務分担における
「Property・検証仕様」層を担う。Issue #278 に基づき、#256 で導入した
D 層(formal verification)の個別検証構成と、#274 の Property 起点の
検証再設計の成果を、責務の分離された文書構造へ整理したものである。

責務の対応は次のとおり。共通原則・粒度/境界の決定規則・健全性・
禁止事項・要求状態と verdict の扱いは **POLICIES.md §6 を正本**とし、
本書へ原則を複製しない。検証境界の分類基準・用語・per-Property の
境界詳細・PCM の処理境界と NaN 契約は
`docs/specs/formal-verification-boundary.md` を正本とする。現行
registry と Property/cost の照合正本(harness ごとの domain・bound・
assume/stub・未証明 scope・mutation 証跡・再実行 group)は
`evidence/al274-kani-coverage-matrix/coverage-matrix.json`(人間向け写しは
`coverage-matrix.md`)である。環境構築・実行・選択再実行・変更影響評価・
保守の操作手順は `.agents/skills/verify-audio-lens/SKILL.md` の
Formal verification 節を正本とし、本書からは参照に留める。正規の実行
入口は `mise.toml` の task、実行記録(対象 SHA・ツール版・verdict・
計測・Mutation・Sync Commit・過去の判断根拠)は `evidence/` が持つ。
製品の機能契約は既存の製品仕様とコードの文書化契約を正本とし、
本書は検証側の対応だけを記す。

## 1. Purpose and Scope

### 目的

本書は次を定める。

- 検証対象(Verification Targets)とその選定理由・リスク。
- Property Catalog: 識別可能な Property、必要な保証種別、要求状態、
  製品契約への参照。
- Verification Design: 粒度・Subject・入力/状態領域・境界・依存・
  仮定・Bound・抽象化の妥当性・手法選定理由・契約合成/接続条件。
- Assurance Coverage: 実装/モデルの区別、網羅範囲・除外・残留
  リスク、補完検証、旧新検証の対応、未証明領域。
- Execution and Budget: Property に対応した予算・実行契機・正規
  mise 入口。
- Maintenance / Evidence and Traceability: 変更影響評価・再検証・
  同期管理への導線と、proof/test/model・検証台帳・製品仕様・関連
  Issue への追跡可能な参照。

### 適用範囲

対象は `crates/al-media` の次の領域である。

- WAV codec: `crates/al-media/src/wav.rs` の decode
  (`decode_wav`・`wav_frame_count`・`read_wav_range`)と write
  (`WavWriter`)および layout 走査。
- MP4 container: `crates/al-media/src/mp4.rs` の `decode_mp4`・
  writer 出力の decode・sample table・PCM 抽出。
- AVI container: `crates/al-media/src/avi.rs` の `decode_avi`・
  writer 出力の decode・movi/timing・WAVEFORMATEX PCM。
- 形式判定: `crates/al-media/src/format.rs` の `detect_format`。
- 範囲計算・タイミング算術・PCM 変換: 上記に共通する pure helper
  群(WAV range plan、MP4 sample table/抽出、AVI clock、PCM
  encode/decode)。

### 対象外

- 製品の機能契約そのもの。decode の返り値・facts・observation・
  writer 出力の意味は製品仕様とコードの文書化契約が正本であり、
  本書はその検証上の扱いだけを記す。
- OS/GUI/ABI 検証。POLICIES.md §2 の OS-L1/GUI-L2/EXT-L3 責務は
  変更しない。形式的検証は別の保証面であり、それらの代替ではない
  (POLICIES.md §6.6)。
- `al-media` 以外の crate の形式的検証。将来候補は §2 に記すが、
  本書の Property Catalog の対象ではない。
- proof/test/model の実装詳細、実行環境の provision 手順、group
  ごとの個別再実行手順。いずれも verify スキルと runner/mise が
  正本である。

## 2. Verification Targets

### 選定理由とリスク

第 1 標的の WAV codec は「破損がユーザーに届き、テストが届きにくい」
契約を持つ最強の対象として選ばれた。decode と write の双方があり、
同 encoding の再 encode が lossless という明示の往復契約
(`wav.rs` の `WavEncoding` doc)を持つ。layout 走査は
checked_add・範囲照合で任意入力への耐性を意図して書かれており、
その意図を検証対象として固定できる。`al-media` に `unsafe` は
存在しない。

第 2 標的の MP4/AVI container parse は同じ hardened-layout 形を
持つが、demux 契約は codec 契約より広い。container 破損は
`Malformed`、compressed/missing audio はエラーではなく integrity
observation(partial ingest)、declared facts(brands・track 宣言・
`skipped_boxes`・stts/ctts timing)と PCM 抽出が「最初に復号できる
`soun`/`auds`」の規則で決まる。`al-testkit` の `write_mp4`/
`write_avi` が writer 側の正本となり、spec → bytes → decode →
facts の round-trip を生成検査できる。

| 対象 | Subject(コード) | 製品契約の参照先 | 主なリスク |
| --- | --- | --- | --- |
| WAV codec | `wav.rs`(`decode_wav`/`wav_frame_count`/`read_wav_range`/`WavWriter`/`wav_layout` 系 pure helper) | [`docs/specs/media-ingest.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/media-ingest.md)、[`docs/test-specs/ingest-wav-decode.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/ingest-wav-decode.md)、`wav.rs` の文書化契約 | 破損 WAV が誤った PCM・frame 数・範囲 slice を返す。往復契約の破れ |
| MP4 container | `mp4.rs`(`decode_mp4`/`write_mp4` 出力 decode/sample table/PCM 抽出) | [`docs/specs/media-ingest.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/media-ingest.md)、[`docs/test-specs/mp4-ingest.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/mp4-ingest.md)、[`docs/specs/video-av-timing.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/video-av-timing.md)、`mp4.rs` の文書化契約 | box 走査・sample table の算術破れが timing/offset を狂わせる。partial ingest の誤分類 |
| AVI container | `avi.rs`(`decode_avi`/`write_avi` 出力 decode/movi/timing/WAVEFORMATEX) | [`docs/specs/media-ingest.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/media-ingest.md)、[`docs/specs/video-av-timing.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/video-av-timing.md)、`avi.rs` の文書化契約 | RIFF chunk/movi packet の境界・kind 判定・clock 累積の破れ |
| 形式判定 | `format.rs`(`detect_format`) | `format.rs` の署名規則 doc、[`media-ingest.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/media-ingest.md) | 署名誤判定による誤 decode 経路への誘導 |
| 範囲計算・タイミング | WAV `WavDataLayout::range_plan`、MP4 sample table/`build_chunk_map`、AVI `avi_stream_clock_*`/`avi_tick_advance_*` | 各コードの文書化契約、[`video-av-timing.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/video-av-timing.md) | off-by-one・overflow・remainder 処理の破れが時刻軸を狂わせる |
| PCM 変換 | WAV/MP4/AVI 共通の encode/decode pure helper | §4.5 の処理境界(正本は boundary spec) | sign/width/endian/NaN の取り違え。無変換転送の bit 不保存 |

### 将来候補(固定昇格路ではない)

POLICIES.md §6.3 のとおり手法に固定の昇格順はない。以下は現行
Property ではなく将来の検証対象候補であり、採否は個別に判断する。

| 器 | 候補標的 | 根拠 |
| --- | --- | --- |
| Kani | `al-job` job 状態遷移関数・tolerance compare 算術 | 単位の小さい決定的関数で bounded 化しやすい |
| TLA+ | `al-job` `runner.rs` の resume/cancel、`fsutil` staged publish の順序 | 順序・設計レベルの問いであり、設計モデルとして写す |
| Lean 4 | `al-locate`/`al-analysis` の解析数学不変量・baseline compare の決定性 | 全サイズで成立する性質で、文書化された promise に限る |
| loom | RT 境界の lock-free 構造(現状候補少なめ) | 並行 interleaving が実コードに存在する場合 |

ワークスペース調査
(audio-products ワークスペース側 `.devin/verify-env-survey/synthesis.md`)
§4.3 の Kani 標的表にある `RevisionedStore` 不変量
(revision 単調・CAS 意味)の実体は `ui/src/view-state.ts` の
TypeScript 実装であり、Rust Kani の標的に載らない。検証が要るなら
TypeScript 側の property test で別途扱い、同じ property 名を
Rust 標的へ読み替えない(model/product 区別)。

## 3. Property Catalog

Property の識別・要求状態・必要保証の正本は coverage matrix の
`properties` 配列である。本表はその索引であり、per-Property の
境界詳細(Subject・粒度・入力/状態領域・Bound・未証明 scope)は
boundary spec の Property 対応表と matrix の `harnesses` 行を参照する。

要求状態(Required/Deferred/NotApplicable)と verdict
(Pass/Fail/NotRun/Unsupported)、および保証種別(Bounded Exhaustive/
Property Tested/Model 等)は別軸である(POLICIES.md §3・§6.5、
matrix `vocabulary`)。local proof の Pass を Property overall の
Pass に読み替えない。

| ID | Property | 必要保証(要求) | 方法 | overall verdict |
| --- | --- | --- | --- | --- |
| WAV-SIG-001 | RIFF/WAVE signature の受理/拒否 | Bounded Exhaustive local + Property Tested | Kani local + proptest | Pass |
| WAV-RIFF-002 | RIFF size と入力長の整合 | Bounded Exhaustive local arithmetic | Kani local | Pass |
| WAV-CHUNK-003 | chunk offset/size/padding の境界安全性 | Bounded Exhaustive local | Kani local + proptest mutation | Pass |
| WAV-SCAN-004 | chunk scan の進行性・終了性・trailing byte 判定 | Bounded Exhaustive local/model | Kani local | Pass |
| WAV-FMT-005 | fmt/data presence・duplicate・構造整合 | Property Tested primary + selective local | proptest primary + selective Kani | Pass |
| WAV-PCM-LAYOUT-006 | format tag/bits/channels/rate/block_align/byte_rate 検証 | Bounded Exhaustive local | Kani local + proptest mutation | Pass |
| WAV-PCM-CONV-007 | PCM byte→f64 変換と writer encode の clamp/round/cast | Bounded Exhaustive local + Property Tested | Kani bounded local conversion + proptest round-trip | NotRun |
| WAV-RANGE-008 | frame count/range validation/byte offset/sample slice | Bounded Exhaustive local | Kani local + proptest integration | Pass |
| WAV-WRITER-009 | writer parameter/header/backpatch/padding | Property Tested + selective Bounded Exhaustive | proptest primary + Kani local/concrete matrix | Pass |
| WAV-ROUNDTRIP-010 | writer/reader round-trip | Property Tested primary + selective Bounded Exhaustive | proptest primary + bounded Kani round-trip selective local | NotRun |
| WAV-CORRUPT-011 | 破損・切断入力で panic しない | Property Tested primary + optional bounded integration | proptest primary、Kani whole-call は Deferred | Property Tested Pass / formal Deferred |
| MP4-SIG-001 | MP4 signature 判定 | Bounded Exhaustive local + Property Tested | Kani local + proptest | Pass |
| MP4-BOX-002 | box header size32/size64/size0/overflow/limit の境界 | Bounded Exhaustive local | Kani local | Pass |
| MP4-SCAN-003 | child box scan の進行性・終了性 | Bounded Exhaustive local/model | Kani local | Pass |
| MP4-STRUCT-004 | 必須 box・skipped_boxes・declared facts | Property Tested primary | proptest primary | Property Tested Pass / formal Deferred |
| MP4-TABLE-005 | sample table offset/count/size/time 計算 | Bounded Exhaustive local | Kani local + proptest roundtrip | Pass |
| MP4-PCM-DECL-006 | PCM codec declaration/capability 判定 | Property Tested + selective exhaustive matrix | proptest primary + Kani concrete matrix | Pass |
| MP4-PCM-EXTRACT-007 | PCM extraction offset/width conversion | Bounded Exhaustive local + Property Tested | Kani local + proptest | local proof Pass / Property overall NotRun |
| MP4-PARTIAL-008 | compressed/missing audio の partial ingest | Property Tested | proptest primary | Property Tested Pass / formal Deferred |
| MP4-ROUNDTRIP-009 | write_mp4/read facts/timing/PCM round-trip | Property Tested primary | proptest primary + optional concrete Kani matrix | Property Tested Pass / formal Deferred |
| MP4-CORRUPT-010 | 破損・切断入力で panic しない | Property Tested primary + optional bounded integration | proptest primary、Kani whole-call は Deferred | Property Tested Pass / formal Deferred |
| AVI-CHUNK-001 | RIFF chunk/LIST boundary/padding の安全性 | Bounded Exhaustive local | Kani local | Pass |
| AVI-STREAM-002 | strh/strf stream declaration 検証 | Property Tested + selective local | proptest primary + selective Kani matrix | local proof Pass / Property overall NotRun |
| AVI-MOVI-003 | movi packet id/kind/body boundary の安全性 | Bounded Exhaustive local | Kani local | local proof Pass / Property overall NotRun |
| AVI-TIME-004 | movi_order timing の累積・remainder・独立 clock | Bounded Exhaustive local | Kani local + proptest integration | local proof Pass / Property overall NotRun |
| AVI-PCM-005 | WAVEFORMATEX PCM decode | Bounded Exhaustive local + Property Tested | Kani local + proptest | local proof Pass / Property overall NotRun |
| AVI-VIDEO-006 | video metadata/features の整合 | Property Tested | proptest primary | Property Tested Pass / selective formal partial |
| AVI-PARTIAL-007 | missing/undecodable auds の partial ingest | Property Tested | proptest primary | Property Tested Pass / formal Deferred |
| AVI-ROUNDTRIP-008 | write_avi/read video/audio/timing round-trip | Property Tested primary | proptest primary + optional concrete Kani matrix | Property Tested Pass / formal Deferred |
| AVI-CORRUPT-009 | 破損・切断入力で panic しない | Property Tested primary + optional bounded integration | proptest primary、Kani whole-call は Deferred | Property Tested Pass / formal Deferred |

30 Property はすべて Required である。verdict 列は matrix
`overall_verdict` の写しであり、実測の正本は各 `evidence_path` が
指す実行記録である。「local proof Pass / Property overall NotRun」
は、宣言した局所境界の proof は Pass だが、接続条件や任意長領域が
未取得のため Property 全体の保証は NotRun であることを示す。
「Property Tested Pass / formal Deferred」は proptest primary の
設計に従う実行済み状態であり、Required な selective formal proof の
NotRun とは区別する。

## 4. Verification Design

### 設計の正本と読み方

粒度・境界の決定規則、手法選定、契約分解、健全性、Stub/assume/
Bound の監査規則は POLICIES.md §6 と boundary spec を正本とし、本書
では複製しない。boundary spec の「境界の判定基準」が Kani local
proof / proptest / Lean / 非適用の分類順を定め、「Stub、assume、
Bound の監査規則」が証拠の残し方を定める。本節は対象別に、どの
production seam を Subject とし、どの領域を宣言し、何を境界外と
したかの設計要約である。harness ごとの正確な input/state domain・
bound・assume/stub・boundary split・接続条件・未証明 scope・
mutation 証跡は matrix の `harnesses` 行が正本であり、対応は
`rerun_group` で辿れる。

### 4.1 WAV codec(`wav.rs`)

検証ファイルは `crates/al-media/tests/formal_wav.rs` で、proptest
suite と `#[cfg(kani)]` bounded proof harness を同居させる。

| Subject(production seam) | Property | 宣言領域・Bound の要約 | 境界外 |
| --- | --- | --- | --- |
| `riff_size_matches_file_len` | WAV-RIFF-002 | full u32 RIFF size × full u64 file length。assume なし | signature/read/seek・chunk scan・fmt/data/PCM・diagnostics・I/O・公開 API no-panic |
| `WavDataLayout::range_plan` | WAV-RANGE-008 | constructor-admitted layout 全域 × valid u64 frame index。`end=start+frame_count` 等の constructive decomposition | I/O・allocation・PCM decode・公開 API no-panic |
| `validate_wav_sample_layout`(`sample_layout`) | WAV-PCM-LAYOUT-006 | format tag/bits/channels/rate/byte_rate/block_align の full scalar domain。widened byte_rate product 判定 | data length/frame alignment・PCM conversion・Vec decode・parser integration |
| `wav_chunk_boundary_step`/`wav_scan_position` | WAV-CHUNK-003/WAV-SCAN-004 | full u64 offset/file_len × full u32 size。scan model は高々 3 valid chunk | 4 valid chunk 以上・無制限 scan termination・未知 chunk semantic |
| `wav_chunk_role`/`wav_required_chunks` | WAV-FMT-005 | 全 tag/presence/body length・固定 16B fmt prefix・全 u64 data extent | data extent/frame alignment(`WavDataLayout` の別境界)・whole-call・任意回数 scan |
| writer parameter gate + 固定 44B header + finish/pad/backpatch | WAV-WRITER-009 | 全 5 encoding・全 u16 channels・全 u32 sample rate・全 u64 data length | whole-call symbolic proof・dynamic arbitrary length sample loop・PCM conversion/round-trip |
| `decode_wav_pcm_{u8,s16,s24,s32,f32,f64}_sample` | WAV-PCM-CONV-007 | 幅別 fixed symbolic byte storage の全 bit pattern。f32 NaN は分類のみ | writer encode・frame interleaving・Vec decode・parser integration・Property 全体 |
| `decode_samples`(PCM stream 合成) | WAV-PCM-CONV-007 | 固定 stereo 2 frame(4 samples)×6 layout の alphabet byte domain。samples[i] の wire 位置対応・sample_format/codec・mid-frame 拒否 | 任意 channel/frame 数・任意長 stream・alphabet 外 byte domain・fmt symbolic・chunk scan/parser integration・Property 全体 |
| `decode_samples`(channel/frame shape enum) | WAV-PCM-CONV-007 | channels×frames≤8 grid のうち (2,2) を除く 19 shape × 全 6 supported layout concrete fmt。(2,2) は固定 stereo stream-order proof が所有し、合わせて全 20 shape。shape fault は 3ch 1 frame の奇数 block_align mid-frame edge | channels×frames>8 の追加列挙・任意 channel/frame 数・symbolic fmt field・Property 全体 |
| `decode_samples`(bounded data length reject) | WAV-PCM-CONV-007 | channels{1,2,3}×6 layout の非整列長 reject。concrete representative は len=frame_bytes+1 | symbolic bounded data length・mono/複数 channel の Ok-path symbolic count・整列長全域・Property 全体 |
| `encode_pcm_{s16,s24,s32}` / `encode_pcm_{f32,f64}` | WAV-PCM-CONV-007 | native-scale `f64` 全 bit pattern、assume なし | writer parameter/header/backpatch(WAV-WRITER-009)・round-trip 合成 |
| `WavWriter::write_samples` → `WavEncoding::encode_sample`/`encode_pcm_*`(writer stream 合成) | WAV-PCM-CONV-007 | 固定 stereo 2 frame(4 samples)×5 encoding の symbolic `f64` 全 bit domain。2 回の `write_samples` 呼出・44B header・per-position wire bytes・`data_len`/`riff_size` backpatch を独立 oracle と照合 | 任意 channel/frame 数・任意長 stream・error 経路・非 `Cursor` backend・Vec growth・round-trip 合成・parser integration・Property 全体 |
| `WavWriter` 出力 → `decode_wav`(round-trip 合成) | WAV-ROUNDTRIP-010 | 固定 stereo symbolic `f64`(s16/s24/s32/f32 は 2 frame・f64 は 1 frame、600 秒 budget 収束のため bound 縮小)。`DecodedAudio` metadata と encode→decode 合成後の per-sample `f64` bit を parser plumbing 越しに独立 oracle と照合。NaN 入力は分類のみ | f64 stereo 2 frame domain は measured-infeasible。任意 channel/frame 数・任意長 stream・error/pad/backend 経路・reader 側任意 byte 列・Vec growth・parser whole-call は Deferred。公開無変換転送は product-contract gap を伴う Required/NotRun。Property 全体は NotRun |
| 署名 predicate(§4.4 と共有) | WAV-SIG-001 | full `usize` length × symbolic 12B prefix | signature は decode capability を意味しない |

共通の bound・assumptions:

- **入力 bound**: proptest の任意 byte 列は 0..=4096B。Kani の
  decode 入力は 48B 固定(最小 RIFF/WAVE header 44B + data 数 B を
  覆う最小の実用 bound)。大きな入力への主張は持たない。
- **writer パラメータ bound**: Kani 側は channels 1..=4・rate
  1..=192_000・1 frame(writer 出力の symbolic `f64` 変換が支配的
  コストのため)。proptest 側は channels 1..=8・rate <=
  u32::MAX/64・frames 0..=72 のランダム範囲。
- **unwind bound**: al#274 で proof を単一責務へ分割し、unwind は
  各 proof が実際に辿る最悪 loop trip 数に合わせる。unwind
  assertions は有効のままなので、bound 不足は黙って網羅を欠く
  のではなく FAILED として表れる。初版の大きな bound と 3 入口
  結合 proof が 45min cap を超過した trade-off の実測は
  `evidence/al256/`・`evidence/al274/` に記録する。
- **sample の表現可能性**: 整数 encoding は範囲内の整値 f64、
  Float32 は f32 表現値、Float64 は非 NaN 値だけを往復対象にする
  (doc 契約は clamp+round / cast を約束し、任意値の厳密往復は
  約束しない)。generator は NaN のみを除外し、Infinity を除外
  しない。
- **coverage の残り**: `WavEncoding` は PcmU8/PcmS8 を emit
  できない(decode-only)ため、writer 起点の round-trip は 5
  encoding に限る。これは proof 不足ではなく product/contract gap
  である。PcmU8 の decode は mutated/structured 入力側の
  no-panic 契約と `read_wav_range` 経路で間接に覆う。

WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 の assurance boundary closeout
では、scalar、固定 stereo stream-order、channels×frames≤8 grid の shape enum
19 shape（(2,2) は stream-order proof が所有）、concrete representative
bounded-length reject、writer stream-order、
fixed stereo round-trip を proven bounded local evidence とする。mono
Ok-path symbolic count、symbolic bounded data length、symbolic fmt field、
unsupported fmt integration、f64 stereo 2 frame round-trip は
measured-infeasible と分類する。channels×frames>8 の追加列挙、concrete
invalid-layout variant matrix（ZeroLayout/BlockAlignMismatch/ByteRateMismatch）
の sample_layout/decode_samples 統合 propagation、任意長、dynamic Vec、
parser whole-call、diagnostics、I/O、allocation、公開 API 全体 no-panic、
writer error/pad/backend 経路、reader 側任意 byte 列は Deferred とする。transparent same-format transfer API と PcmU8/PcmS8
writer variant の不在は product/contract gap、precision conversion の
NaN sign/payload/quiet bit 変化は Accepted residual とする。両 Property
の overall は Required/NotRun のままである。[closeout evidence](../../evidence/al274-wav-pcm-conv-assurance-boundary-closeout/closeout.md)

### 4.2 MP4 container(`mp4.rs`)

`crates/al-media/tests/formal_containers.rs` に proptest suite と
Kani harness を同居させる。demux 契約は「最初に復号できる `soun`」
規則・partial ingest・declared facts を含む。

| Subject(production seam) | Property | 宣言領域・Bound の要約 | 境界外 |
| --- | --- | --- | --- |
| `mp4_box_boundary_step`/`box_header` | MP4-BOX-002 | full u64 offset/limit・full u32 size32・full u64 largesize | box semantic・sample table・PCM |
| `mp4_scan_position`/`mp4_box_scan_next_offset` | MP4-SCAN-003 | `start<=end` の region × 高々 4 回分の size 列。高々 3 valid box の small scan model | 4 valid box 以上・深い nesting・box semantic |
| sample table 系(stsc expansion/chunk-map/time accumulation/finite-shape) | MP4-TABLE-005 | 既存 chunk 0..3・stsc entry 0..2・spc 1/2 系 + spc 3/4・sizes len 3/4・5 sample multi-chunk end-to-end 等の finite shape | 任意長/full integer table・5+ entry/chunk/sample・parser whole-call |
| `pcm_layout`/`pcm_supported_width`/`pcm_sample_width_value`/`first_pcm_declaration` | MP4-PCM-DECL-006・MP4-PCM-EXTRACT-007 C6 | full `[u8;4]` codec・u16 channels/bits・u32 rate・`Option` lpcm flags/pcmC | parser integration・sample table・payload semantics |
| `mp4_sample_byte_range`/`decode_pcm_integer_sample`/`decode_pcm_f32/f64_sample` | MP4-PCM-EXTRACT-007 scalar subboundary | full u64 sample offset・u32 sample size・usize data length・fixed byte storage 全 bit | dynamic Vec・frame interleaving・parser integration・Property 全体 |
| `extract_sample_bytes`/`append_mp4_sample_bytes` | MP4-PCM-EXTRACT-007 stream-copy | 3 entry・10 byte data・選択ごと最大 2 byte・合計最大 6 byte output | 4 entry 以上・任意長/大容量 stream・multi-chunk |
| `pcm_decode_validation`/`decode_pcm_bytes` ordering | MP4-PCM-EXTRACT-007 decode validation/ordering | full bool/u16 + 8 structural lengths。2ch×2frame 固定 stream | mono/3+ channel・1/3+ frame・任意長 stream・float conversion |
| `decode_pcm_bytes` validation→error 写像 | MP4-PCM-EXTRACT-007 decode error/accept boundary | channels{0,1,2,3} × frame 幅由来 bounded data_len（最大 96B concrete zero data、accept 最大 4 frame）× 6 concrete layout。Accept の `samples.len()`/`SampleFormat` label と MidSample/MidFrame static reason text を独立 oracle と照合 | channels≥4・5 frame 以上・任意長 stream・全 byte domain・symbolic layout field・accept 経路 per-sample wire value・UnsupportedWidth `format!` reason text・parser integration・Property 全体 |
| C1 系(`append_chunk_samples`/`append_chunk_map_entry`/`finish_chunk_map`/`build_chunk_map`) | MP4-PCM-EXTRACT-007 C1 | finite seam 群 + arbitrary-prefix unit transition(Kani allocation model len `2^40` 以下) | production caller loop 全体・任意長合成・spc!=1 系・allocation/Vec frame(§4.6) |
| 接続モデル(cvc5/Z3 独立 artifact) | MP4-PCM-EXTRACT-007 C1/C2/C5 | 任意有限 list の base/1-step 帰納義務 | production 接続は Required/NotRun(§4.6) |

共通の bound・assumptions:

- **入力 bound**: proptest の任意 byte 列は 0..=4096B。Kani の
  decode 入力は 64B 固定 — ISO-BMFF は `stsd` 到達まで約 60B の
  入れ子を要するため、top-level box 走査と早期 header 検証を覆う
  bound(全 size の主張ではない)。
- **生成範囲**: MP4 は track 1..=3・`soun`/`vide` 混在。`soun`
  entry は decodable 系と unavailable 系(compressed fourcc・ipcm
  pcmC 無・lpcm unpacked・12bit sowt・mid-frame・0ch/0rate)を
  網羅。mdhd timescale は 1..=192000(0 は Malformed)。
- **16.16 fixed rate の wrap**: v0/v1 `soun` entry の sample rate
  は 16.16 fixed-point で書かれ、rate > 65535 は下位 16bit に
  折り返す(container の表現限界であり不具合ではない)。model は
  emitted field でなく decoder が見る declared rate を写す。
- **model/product 区別**: `skipped_boxes`、`pcm_tracks` 所属
  (宣言 capability であり復号成功とは独立)、secondary `soun` の
  capability observation、rate wrap は doc 契約として model が
  写す。counterexample が文書化契約に反すれば product defect、
  model が強く読みすぎていれば model error と見分ける。

### 4.3 AVI container(`avi.rs`)

同じ `formal_containers.rs` に同居する。

| Subject(production seam) | Property | 宣言領域・Bound の要約 | 境界外 |
| --- | --- | --- | --- |
| `avi_chunk_step`(`Chunks::next` が使用) | AVI-CHUNK-001 | full u64 region-relative offset/region length・full u32 size | nested LIST/OpenDML/idx1 semantic |
| `avi_movi_packet_tag`/`avi_movi_entry_decision`/`avi_movi_scan_step` | AVI-MOVI-003 | full `[u8;4]` id・`Option<[u8;4]>` list-type view・固定 3 entry model | 4件以上・実 Vec accumulation・無制限 iteration・body boundary 合成 |
| stream kind/existence predicate・`parse_strh`・strf extraction/capture helper | AVI-STREAM-002 | 固定 3 entry table・full usize body length・固定 prefix 48B(strh)/40B(video strf)/16B(audio strf) | 任意長 nested walker・複数 strl・完全な declaration correspondence |
| `decode_first_avi_audio`/first-audio `wb` 連結 | AVI-PCM-005 | 固定 3 stream・3 packet・body len {0,1,2} | 任意長 copy・一般の dynamic Vec・parser 全体 |
| `avi_stream_start_tick`/`avi_tick_advance_*`/`avi_stream_clock_*` | AVI-TIME-004 | full u32 start/scale 入力対・full u32 scale/sample_size/payload length・caller 事前条件を満たす remainder。加えて同一 stream clock の 2 packet unsampled composition(full u32 dwScale/2 packet 分 payload length/full i64 tick/full u128 remainder)と、sampled step 成功時の `post.remainder < sample_size` 事後条件 | sampled 2-packet 合成・3 packet 以上の任意長 accumulation/termination invariant・packet_ticks/stream_timings Vec commit・stream separation・PCM/parser integration |
| `decode_waveformatex`/`parse_fmt`(wav.rs 共有) | AVI-PCM-005 | WAVEFORMATEX 16B prefix + 固定 stereo 形状 | float 全域・任意 frame/channel/format/error 組合せ |

sampled proof(`avi_tick_advance_sampled_exact`・
`avi_stream_clock_step_sampled_exact`)は全 symbolic 変数除数除算を
含むため `#[kani::solver(bitwuzla)]` を宣言する。solver は証明
技術であり入力領域・oracle・境界を変えない。bitwuzla binary が
ない環境では fail-closed の not_run になる。

### 4.4 形式判定(`format.rs`)

`format_signature_detection_bounded_exact` が full `usize` length
と symbolic fixed 12-byte prefix で production decision helper を
検査する(len `<8`/`8..11`/`>=12`、exact `RIFF`/`WAVE`/`AVI `/
`ftyp`、RIFF precedence、unknown RIFF form non-fallback、`None`
complement)。同じ harness で len 0,7,8,11,12,13 の public
`detect_format` shell matrix と len 12/13 trailing non-dependence
を接続する。WAV-SIG-001 と MP4-SIG-001 が共有する唯一の signature
proof であり、legacy の `detect_format_signature_rules` は small
legacy Pass として inventory に残る(§5.2)。

### 4.5 PCM の処理境界と NaN 契約

WAV・MP4・AVI に共通する処理契約の正本は boundary spec の
「PCM の処理境界と NaN 契約」である。同一 PCM 形式の無変換転送
ではサンプル語の全ビットを保存し、浮動小数点の精度変換では
signaling/quiet 両方を NaN として扱い NaN → NaN と既存の非 NaN
精度を要求する。精度変換での NaN 符号・payload・quiet bit の
変化は Accepted residual、DSP・解析・再生の非有限値処理は
各製品境界で規定する。

現行の公開 WAV/MP4/AVI PCM 経路は数値サンプルを返し、公開
transparent same-format transfer API は存在しない。この不在は proof
不足ではなく product/contract gap である。導入後の設計と接続検証は
Required/NotRun のまま残し、precision conversion の Accepted residual
を無変換転送へ適用しない。WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 の
overall は Required/NotRun、
MP4 C2 の sample byte copy と AVI の first-audio `wb` 連結には
内部の無変換転送契約を適用する。CBMC の固定 NaN 表現による bit
一致は native の保証から除外する([native 反例](../../evidence/al274-wav-nan-bits-proof/verification.md)・
[Kani 診断](../../evidence/al274-native-kani-float-semantics/verification.md))。
[NaN 分類の統合検証](../../evidence/al274-nan-classification-integration/verification.md)
で公開経路の固定例を記録する。

### 4.6 MP4-PCM-EXTRACT-007 の接続条件(C1–C6)

本 Property は現行で最も深い設計を持つ。sample table → chunk
map(C1)→ sample extraction/copy(C2)→ decode validation(C3)→
integer/float scalar(C4)→ frame/channel 順序(C5)→ declaration/
parser の first PCM selection(C6)の各接続について、前段の事後条件
が後段の事前条件を満たし、合成結果が要求された保証を満たすことを
示すのが完了条件である([接続条件の正本](../../evidence/al274-mp4-pcm-extract-boundary/boundary-analysis.md))。

現行の到達状況:

- scalar・stream-copy・decode validation・float scalar・C4/C5
  固定形状 ordering・C6 fixed/bounded-length first selection・
  C6 track-inclusion predicate・
  C1/C2/C5 prefix-transition・C1 各種 finite refinement は
  local proof Pass(matrix `harnesses` 行・各 evidence を参照)。
- C1/C2/C5 の任意有限列に対する prefix 保持・連結・index の
  machine-checked theorem は独立モデル(cvc5/Z3 artifact)で
  Required/Pass(Model)。帰納の合成は文書に記す。
- C1/C2/C5 の任意長 production 接続、caller loop 全体、任意長
  Vec・動的表現、長さ 65 以降の description scan、multi-chunk
  whole-table materialization、parser whole-call symbolic proof は
  Required/NotRun または Deferred であり、Property overall は
  NotRun を維持する。
- f32 → f64 精度変換での NaN sign/payload/quiet bit の同一性は
  Accepted residual(§4.5)。

手法の分担は boundary spec の「未実装 Required の手法配分」表が
正本である。残る接続の手法が未選定の項目には担当 Issue(#274)
がある。局所 proof・独立モデル・proptest/parser oracle の成功を
未証明の上位契約や実装全体の Proof Pass に読み替えない。

### 4.7 共通の bound・assume・stub・model/product 規則

- **入力領域の記録**: `assume` は入力領域を狭める制約であり、
  証明範囲の一部として matrix の `input_state_domain`/`assume_stub`
  に明記する。製品入力全域への証明へ読み替えない。
- **Bound**: `#[kani::unwind]` は証明対象の反復回数上限。
  超過列は未証明として残す。Bound 縮小は保証差を記録する。
- **Stub**: 現行の設計判断は次のとおり。`std::fmt::format` の
  `fmt_format_empty` stub は、Result と error reason 文字列を
  検査しない 2 件の WAV legacy no-panic harness
  (`wav_reads_never_panics_unsigned`・
  `read_wav_range_never_panics_signed`)にのみ採用済みで、
  条件付き保証である(formatting 自体・message 長依存
  allocation・公開 API 全体 no-panic の証明ではない)。
  allocation failure stub・MP4 writer fmt stub・`std::fmt::write`
  fallback・pointer/slice internals の stub は採用しない
  (memory-safety instrumentation・slice bounds・parser 分岐は
  検証対象の安全性そのものであり、等価性を保った除去はできない)。
  採否の ablation 実測・raw log は `evidence/al274/stub-spike/`
  に記録する。
- **model/product 区別**: 検証が写すのは各コードの文書化契約で
  あり、product 意味論が正本である。counterexample が文書化契約に
  反すれば product defect、検証側が契約を強く読みすぎていれば
  model error と見分ける。
- **抽象化の妥当性**: Kani local proof は production pure helper
  または production decision step を直接検査し、独立 oracle
  (widened integer・bit/weight 再構成・位置関数)と照合する。
  cvc5/Z3 の独立モデルは Model Checked であり、production 実装の
  証明とは別系列として記録する。proof-only production 置換・
  `kani::assume` による入力分割なしの exact complement を原則と
  する。

## 5. Assurance Coverage

### 5.1 現行 registry と保証の分布

matrix(2026-12-13 再生成、closeout baseline `4a1261dd`)の集計:

| 系列 | 件数 | 意味 |
| --- | --- | --- |
| canonical harness | 247 | runner registry の現行全登録数 |
| canonical local proof | 228 | Required assurance の計算対象。個別 verdict は matrix/evidence |
| legacy inventory | 19 | 旧来 whole-call proof。Required assurance 計算から外す(§5.2) |
| spike excluded | 12 | 実験用。canonical と別集計、registry 非混入 |
| 正規 proptest | 14 | Property Tested の主保証 |
| deterministic regression | 23 | WAV/MP4/AVI parser oracle を含む固定回帰 |
| Property | 30 | すべて Required(§3) |

local proof の Pass は各境界の実行証跡で判断し、Property overall
verdict・proptest・接続条件・Deferred を別系列として扱う。
legacy の `detect_format_signature_rules` のみ small legacy Pass、
残り 18 件は timeout/NotRun evidence である。未指定の全件 lane は
legacy timeout を含む運用確認であり、assurance pack Pass の
同義語ではない。

### 5.2 旧来 proof との対応

#256 当初の結合 proof と #274 baseline の canonical 21 proof
(single-responsibility 分割直後・20/21 が 1500s timeout)は、
Property 単位の local proof・proptest primary・独立モデルへ
再構成された(disposition の正本は
`docs/designs/al274-formal-verification-boundary.md` の
「canonical 21 proof の disposition 要約」)。旧 proof → Property
の対応は matrix の `harnesses[].property_ids` が持つ。

現行 registry に残る旧来 proof は legacy inventory 19 件である。

| 旧来 harness | 対応 Property | 要求状態 / verdict |
| --- | --- | --- |
| `decode_wav_never_panics_signed`・`wav_frame_count_never_panics_signed`・`wav_reads_never_panics_unsigned` | WAV-CORRUPT-011 | Deferred / NotRun |
| `read_wav_range_never_panics_signed` | WAV-RANGE-008・WAV-CORRUPT-011 | Deferred / NotRun |
| `writer_round_trip_pcm_{s16,s24,s32,float32,float64}` | WAV-ROUNDTRIP-010 | Deferred / NotRun |
| `mp4_never_panics_ftyp_signed`・`containers_never_panics_unsigned` | MP4-CORRUPT-010(後者は AVI-CORRUPT-009 も) | Deferred / NotRun |
| `avi_never_panics_riff_signed`・`containers_never_panics_unsigned` | AVI-CORRUPT-009(後者は MP4-CORRUPT-010 も) | Deferred / NotRun |
| `mutated_mp4_never_panics`・`truncated_mp4_never_panics` | MP4-CORRUPT-010 | Deferred / NotRun |
| `mutated_avi_never_panics`・`truncated_avi_never_panics` | AVI-CORRUPT-009 | Deferred / NotRun |
| `detect_format_signature_rules` | WAV-SIG-001・MP4-SIG-001 | Required / Pass(small legacy) |
| `mp4_writer_output_decodes` | MP4-ROUNDTRIP-009 | Deferred / NotRun |
| `avi_writer_output_decodes` | AVI-ROUNDTRIP-008 | Deferred / NotRun |

旧来 proof の signed/unsigned 入口分割・mutation/truncation 分割・
fmt stub の条件付き保証・局所 proof と公開 API no-panic の区別は
維持する。旧 OOM/Timeout 計測・PR #275/#276 の Stub spike 計測表・
判断履歴は `evidence/al256/`・`evidence/al274/`(stub-spike を含む)
を参照し、本書へ複製しない。legacy whole-call proof を registry
から物理削除する時期は未決定で、代替 assurance と Required 判定が
揃うまで退役判断は個別に行う(boundary spec Open decision、担当
#274)。

### 5.3 未証明領域と残留リスク

- **Accepted residual**: f32↔f64 precision conversion での NaN
  sign/payload/quiet bit の変化(§4.5)。NaN 分類は維持し、
  transparent same-format transfer へは適用しない。
- **Product/contract gap**: 公開 transparent same-format transfer
  API は現行 API にないため、その設計と接続検証は Required/NotRun。
  `WavEncoding` に PcmU8/PcmS8 writer variant はない。いずれも
  proof 不足ではなく API/契約の不在である。
- **Measured-infeasible**: WAV mono Ok-path symbolic bounded count
  decode、symbolic bounded data length、symbolic fmt field の
  decode_samples 統合、unsupported fmt integration、f64 stereo 2
  frame round-trip。実測値は closeout evidence と matrix の
  `assurance_boundary_closeout` を参照する。
- **Deferred**: 公開 API 全体 no-panic・diagnostics・I/O・
  allocation・formatter・深い walker・dynamic arbitrary length
  Vec の symbolic whole-call proof。WAV では channels×frames>8 の
  追加 shape enumeration、任意長 stream、stream 層の full byte
  domain、parser integration whole-call、writer error/pad/backend
  経路、reader 側任意 byte 列を含む。legacy whole-call proof が
  狙った範囲であり、形式的検証を直接適用しない/Deferred とする
  (boundary spec「形式的検証を適用しない範囲」)。
- **NotRun**: MP4-PCM-EXTRACT-007 の C1/C2/C5 任意長 production
  接続・caller loop 全体・長さ 65 以降の scan・multi-chunk
  whole-table。WAV-PCM-CONV-007・WAV-ROUNDTRIP-010 の overall と
  任意長 production 対応。AVI-MOVI-003/AVI-STREAM-002/AVI-TIME-004/
  AVI-PCM-005 の Property overall(局所 proof は Pass)。
- **生成器の残り**: MP4 sample table は単一 chunk uniform 形のみ
  生成。AVI は先頭 `vids`/`auds` 各 1 本のみ生成。これらは生成範囲
  の限界として記録し、製品契約の縮小ではない。
- **未決定事項**: Lean 等の強い手法の採否、4 要素以上の
  scan/iteration・nested walker・任意長 copy の local model 拡張、
  runner の最終戦術は boundary spec Open decision に列挙され、
  担当 Issue は #274 である。

### 5.4 補完検証

- 正規 proptest 14 件が Property Tested の主保証を担う
  (round-trip・corruption/truncation・partial ingest・declared
  facts)。proptest の Pass は exhaustive proof ではないが、
  Kani local proof の Pass も proptest を不要にしない — 局所
  helper の証明と production integration の接続条件は別だから
  である。
- deterministic regression 23 件が parser oracle・NaN 固定例・
  優先順位を固定回帰として担う。
- 別層の検証として、golden fixture による validate/reference-
  analysis/video 系は `docs/specs/validation-strategy.md` が
  正本であり、本書の formal/property verification とは区別する。

## 6. Execution and Budget

### 予算

- 共通予算の正本は boundary spec「共通の実行予算と支配要因」:
  Required local proof は 1 proof あたり 10 分以内・peak memory
  4 GiB 未満、WAV/MP4/AVI sequential assurance pack で 60 分以内、
  property 単位の選択実行で 10〜20 分以内を目標とする。固定の
  一律上限ではなく重要性と実測に基づく(POLICIES.md §6.5)。
- Property ごとの `execution_budget` は matrix `properties` 行が
  持つ(proof 2〜10 分以内・4 GiB 未満、または現行 lane 内)。
- 支配要因は非線形乗算・除算・広い u64 状態の bitvector solving、
  `Vec`/slice allocation・panic machinery・diagnostic formatting、
  長い制御フロー、無制限/大きな反復である。超過時は原因を分類し
  粒度・境界・手法を再評価してから runner・時間予算を検討する。
- **計測状況**: controlled assurance-pack の最新実測は SHA
  `3d117baf` の 106 member lane
  (`controlled-assurance-pack-2026-12-09T19-34-42-250Z`、106/106
  Pass、lane wall time 3119.432 s、max observed proof RSS
  4215860 KiB)。その後
  len3..len64 tail-window・C6 track-inclusion predicate・WAV decode_samples
  stream-order・AVI stream clock accumulation・WAV writer stream-order・
  WAV round-trip の計 72 proof が selective lane で追加され、その後の
  slice で MP4 decode shape enum wide・WAV decode shape enum wide・
  WAV decode shape enum wider・WAV decode bounded length 等が
  加わり、現行 registry は
  228 local proof である。228 member pack 全体の
  controlled 再測定は NotRun であり、追加 member の selective 実測を
  合算して pack cost を推定・補間しない(matrix
  `cost_matrix.current_registry_extension`)。

### 実行契機と正規入口

正規入口は mise task である(詳細は `mise.toml` と verify スキル)。

| 入口 | 内容 |
| --- | --- |
| `mise run test-formal` | native の proptest・決定的接続テスト(`formal_wav`/`formal_containers`/`pcm_nan_classification`) |
| `mise run test-formal-kani` | Kani lane。env-detect に応じ pass/fail/not_run/unsupported を JSON verdict で返す。`AL_KANI_HARNESS_GROUP`/`AL_KANI_HARNESSES`(排他・fail-closed)・`AL_KANI_TIMEOUT_MS`・`AL_KANI_LOG_DIR` で選択・記録を制御 |
| `mise run measure-formal-cost` | controlled assurance-pack cost 計測の長時間 manual lane |
| `mise run measure-formal-cost-smoke` | 同上の unit 検証(Kani 非実行) |

group 単位の正本は runner registry(`tools/run-formal-kani.mjs`)
と matrix の `rerun_group` であり、本書は列挙しない。変更に応じた
group 選択・関連 proof の同時再実行・証跡の残し方は verify スキル
の Formal verification 節が正本である。

実行契機: 関連する production seam・test・モデルを変更した slice
ごとに、verify スキルの変更影響評価手順で選択再実行する。
assurance pack 全体の cost 再計測は `measure-formal-cost` の
manual lane で行う。Daily Full CI への集約は設計契約として
boundary spec が定めるが、PR 必須 blocking lane は設けない。

### 実行環境

`cargo kani` は Windows native では動かず、lane runner
(`tools/run-formal-kani.mjs`)が実行環境を検出する。native
(Linux/macOS)で使えればそのまま実行し、Windows では WSL distro を
検出して `~/.cache/al-formal-kani/src` へ source mirror を作って
実行する。環境不在・未 provision では verdict `not_run`/
`unsupported` + 理由 + provision 手順を出力して exit 0(環境不在は
lane 失敗ではない、POLICIES.md §3)。provision 手順と mirror の
詳細は verify スキルが正本である。

## 7. Maintenance

- **変更影響評価**: production seam・test・モデル・runner registry
  を変更したら、verify スキルの変更影響評価手順で影響 Property と
  再実行 group を選び、選択再実行する。matrix の `rerun_group` と
  `validate-matrix.mjs`(fail-closed 照合)を使う。
- **再検証・検出能力**: 変更または新規追加する検証ごとに、
  代表的 mutation を入れて検出されることを確認し、mutation
  fail/revert 証跡を matrix の `mutation_evidence` と各
  `evidence_path` に記録する。検出されない場合は mutation の
  不適切・oracle の弱さ・保証不足を区別して記録する。mutation
  survival を test fail と同義にしない。
- **同期管理**: 対象 SHA・ツール版・実行条件・保証範囲を記録し、
  対応確認・再検証未完了時に検証済み Sync Commit を更新しない
  (POLICIES.md §6.5)。registry・group・spike exclusion・proptest
  inventory・evidence path は `validate-matrix.mjs` が fail-closed
  で照合する。
- **文書の同期責務**: 本書は Property・検証仕様の正本、boundary
  spec は境界分類の正本、matrix は registry/Property/cost の照合
  正本、verify スキルは手順の正本である。いずれかを変更したら
  関連する正本間の矛盾を次の sync commit で解消する
  (boundary spec の同期規則と同じ)。docs index(`docs/**/README.md`)
  は生成物であり Coordinator が整備する。

## 8. Evidence and Traceability

### 証跡の所在

| 証跡 | 内容 |
| --- | --- |
| `evidence/al256/` | #256 初期導入の proof・residual run(2026-11-24 の OOM/Timeout 記録を含む)・実行台帳 |
| `evidence/al274/` | #274 再設計の分析・proof 分割・再実走・`stub-spike/`(Stub 採否の ablation 実測) |
| `evidence/al274-*-proof/` 各 dir | slice ごとの boundary-analysis・verification・ledger・Kani verdict・mutation 証跡 |
| `evidence/al274-kani-coverage-matrix/` | 現行 registry/Property/cost の照合正本(`coverage-matrix.json`/`.md`/`cost-comparison.md`/`validate-matrix.mjs`/`ledger.json`) |
| `evidence/al274-assurance-boundary-decision/` | 2026-12-04 の assurance 境界判断の根拠 |
| `evidence/al274-nan-*/` | NaN 分類統合検証・native 反例・Kani float semantics 診断 |
| `evidence/al274-wav-selective-closure/` | WAV-FMT-005/WAV-WRITER-009 selective local boundary の証跡 |
| `evidence/al274-cost-matrix-completion/` | controlled assurance-pack cost 計測 |
| `evidence/al274-closeout-*/` | #274 closeout 評価・再評価の台帳 |

過去の計測・反例・Timeout/OOM・Mutation・Stub 採否・Sync Commit・
verdict の詳細は上記 evidence が正本であり、本書は現行設計に必要な
要約と参照だけを持つ。元の証跡・当時の条件・verdict・対象 SHA は
改変しない。

### 製品契約・関連文書への参照

- 製品仕様: [`docs/specs/media-ingest.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/media-ingest.md)(インジェスト契約)、
  [`docs/specs/video-av-timing.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/specs/video-av-timing.md)(A/V タイミング)、
  `docs/specs/validation-strategy.md`(golden fixture 検証)。
- テスト仕様: [`docs/test-specs/ingest-wav-decode.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/ingest-wav-decode.md)、
  [`docs/test-specs/mp4-ingest.md`](https://github.com/scarecrow173/audio-lens/blob/ed1623050f9515ed189237aec63fa3ebdf485324/docs/test-specs/mp4-ingest.md)。
- 契約の即時の正本は各コードの文書化契約(`wav.rs` の
  `WavEncoding`/layout doc、`mp4.rs`/`avi.rs`/`format.rs` の
  decode 契約 doc)。
- 共通原則: `POLICIES.md` §3(要求状態と検証結果)・§6(形式的検証
  共通原則)・§7(AudioLens 固有の適用)。
- 関連 Issue: #256(初期導入、closed)、#274(Property 起点の検証
  再設計、open — 未決定事項の担当)、#278(本書の再構成)、
  scarecrow173/ruviform#1014(共通ポリシー・文書責務の正本)。

## Sources and Relations

- Issue: <https://github.com/scarecrow173/audio-lens/issues/256>
- 継続 Issue: <https://github.com/scarecrow173/audio-lens/issues/274>
  (検証再設計・境界・cost matrix)
- 文書再構成 Issue: <https://github.com/scarecrow173/audio-lens/issues/278>
- 共通ポリシー: `POLICIES.md` §6(形式的検証共通原則)・§7
- 境界正本: `docs/specs/formal-verification-boundary.md`
- 設計経緯: `docs/designs/al274-formal-verification-boundary.md`
- 照合正本: `evidence/al274-kani-coverage-matrix/coverage-matrix.json`
- 対象コード: `crates/al-media/src/wav.rs`・`crates/al-media/src/mp4.rs`・
  `crates/al-media/src/avi.rs`・`crates/al-media/src/format.rs`・
  `crates/al-media/tests/formal_wav.rs`・
  `crates/al-media/tests/formal_containers.rs`・
  `crates/al-media/tests/pcm_nan_classification.rs`
- lane runner: `tools/run-formal-kani.mjs`・`tools/measure-formal-cost.mjs`
- 手順正本: `.agents/skills/verify-audio-lens/SKILL.md` の
  Formal verification 節
- 証拠台帳: `evidence/al256/`・`evidence/al274/`・
  `evidence/al274-*-proof/` 各 dir・
  `evidence/al274-kani-coverage-matrix/`(§8 の表を参照)
