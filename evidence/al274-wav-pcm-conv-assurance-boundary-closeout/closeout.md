# WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 assurance boundary closeout

対象は `audio-lens#274`。base は PR #450 merge 後の `origin/main` `4a1261dd21b77c55e5ee49bdd43edfc1afb98527` で、round-3 boundary analysis は [boundary-analysis.md](../al274-next-boundary3/boundary-analysis.md) である。

この closeout は証拠の再分類と記述整合だけを行う。production code、proof harness、runner、mise task、`Cargo.lock`、ruviform rev は変更しない。runtime assurance は増えない。WAV-PCM-CONV-007 と WAV-ROUNDTRIP-010 の overall は Required/NotRun のままである。

## 固定する registry baseline

- canonical harness: 247
- canonical local proof: 228
- legacy inventory: 19
- spike excluded: 12
- 正規 proptest: 14
- deterministic regression: 23
- Property: 30
- cost-smoke plan: 111 groups / 228 members / errors 0

これらは再 baseline しない。controlled 228-member assurance pack の再測定は NotRun であり、selective lane の実測を合算して pack cost を推定しない。

## Proven bounded local evidence

WAV-PCM-CONV-007 では、u8/s16/s24/s32/f32/f64 decode scalar helper の fixed byte storage 全 bit pattern、s16/s24/s32/f32/f64 writer scalar encode の native-scale f64 全 bit pattern、decode_samples の固定 stereo 2 frame × 6 layout stream-order（alphabet byte domain）と mid-frame reject、decode_samples の bounded shape enum groups（channels×frames≤8 grid のうち (2,2) を除く 19 shape × 全 6 supported layout concrete fmt と shape fault mid-frame edge）、channels{1,2,3}×6 layout の concrete representative mid-frame reject（len=frame_bytes+1、frame_bytes=1 degenerate case を除く 17 case）、WavWriter の固定 stereo 2 frame × 5 encoding stream-order が Pass である。固定 stereo (2,2) stream-order proof と shape enum groups を合わせると channels×frames≤8 の全 20 (channels,frames) shape をカバーする。

WAV-ROUNDTRIP-010 では、WavWriter→decode_wav の fixed stereo round-trip が Pass である。対象は s16/s24/s32/f32 の 2 frame と f64 の 1 frame、5 encoding である。これらの Pass は宣言した bounded local domain に限る。任意長、任意 channel/frame 数、parser whole-call、公開 API 全体 no-panic へ拡張しない。

## Measured-infeasible

- mono Ok-path symbolic bounded sample count decode（count∈[0,12]）: width24 K=12/10/9 canary は 600 秒 timeout、RSS 約 22〜29 GiB。K=9 per-width storage lane（`kani-canary-k9w`）でも width8 は 556886 ミリ秒・約 26 GiB で未完了 exit した。したがって width8 の K=12 目標は viable ではなかった。
- symbolic bounded data length: symbolic slice offset cost が 4 GiB budget を超えた。reject-path は concrete representative（len=frame_bytes+1）に限定する。
- symbolic fmt field の decode_samples 統合: `is_multiple_of(block_align)` の symbolic divisor が solver timeout だった。
- unsupported fmt の decode_samples 統合拒否: `format!` reason の solver cost が 600 秒・約 4.6 GiB だった。
- f64 stereo 2 frame round-trip（4 samples・256 symbolic bit）: 600 秒 timeout。stereo 1 frame は Pass である。

これらは未実施や単なる高コストの見込みではなく、測定済みの費用壁である。proof 追加なしに成功したものとして扱わない。

## Product/contract gap

- transparent same-format transfer API は現行の公開 WAV/MP4/AVI API にない。公開 API 設計と全 bit/frame/channel 順の接続検証は Required/NotRun である。proof 不足ではなく API/契約の不在である。
- `WavEncoding` には PcmU8/PcmS8 writer variant がない。writer 起点の round-trip は 5 encoding に限る。

この slice では API を追加しない。不足を proof の失敗や Deferred に読み替えない。

## Accepted residual

f32↔f64 precision conversion では、NaN sign/payload/quiet bit が変化し得る。WAV の witness では `0x7f800001` と `0x7fc00001` がどちらも f64 bits `0x7ff8000020000000` になり、再 encode は `0x7fc00001` になる。各段階で NaN 分類が維持されるため precision conversion では Accepted residual とする。transparent same-format transfer で同じ変化が起きれば全 bit 保存違反であり、この許容を転送へ適用しない。

## Deferred

- channels×frames>8 の追加 shape enumeration。product 9..=10 fallback を含む。production `decode_samples` は alignment divisor 以外で channel/frame shape に分岐せず、同じ decode path を繰り返す限界効用が低い。
- concrete invalid-layout variant matrix（ZeroLayout/BlockAlignMismatch/ByteRateMismatch）の sample_layout/decode_samples 統合 propagation。`validate_wav_sample_layout` の scalar exact complement は WAV-PCM-LAYOUT-006、`sample_layout` の error mapping と zero sample_rate/block_align mismatch の parser-level malformed 例は native unit regression が所有する。decode_samples を通る formal proof/exact reason matrix は Deferred とする。
- 任意 channel/frame 数、任意長 sample 列、任意長 stream。
- stream 層の full byte domain（alphabet 外 byte 値、symbolic content）。
- dynamic Vec growth/allocation 一般。
- parser integration whole-call、chunk scan integration。
- diagnostics、I/O、allocation、公開 API 全体 no-panic。
- writer error/pad/backend 経路。`write_samples` length error、`WavWriter::new` parameter error、`finish` size limit、pad byte、`Cursor` 以外 backend、seek/write error を含む。
- reader 方向の任意 byte 列入力。corruption、partial input、unknown chunk 順序を含む。

任意長 production 対応は Property overall の Required/NotRun 接続として残る。それを whole-call symbolic proof で直接閉じる範囲は Deferred に分類する。product 9..=10 の shape band を実施しないことは measured-infeasible ではなく、限界効用に基づく Deferred である。product 11..=12 は RSS ceiling に近づく見込みだが、こちらも同じ decode path の反復であり closeout では実施しない。

## Required assurance vocabulary

WAV-ROUNDTRIP-010 の canonical required assurance は `Property Tested primary + selective Bounded Exhaustive` とする。実装手段は proptest primary + bounded Kani round-trip selective local + native fixed examples であり、matrix/spec/boundary はこの分担を同じ意味で記述する。

## Required/NotRun

- WAV-PCM-CONV-007 overall。
- WAV-ROUNDTRIP-010 overall。
- transparent transfer 公開 API の設計と接続検証。
- 任意長 production 対応。

bounded local Pass、proptest Pass、deterministic fixed example Pass を overall Pass に読み替えない。

## 記述の同期先

machine-readable の正本は `evidence/al274-kani-coverage-matrix/coverage-matrix.json` の `properties[].assurance_boundary_closeout` で、人間向け写しは `coverage-matrix.md` の closeout 節である。`docs/specs/formal-verification.md`、`docs/specs/formal-verification-boundary.md`、`docs/knowledge/formal-verification.md`、`.agents/skills/verify-audio-lens/SKILL.md` はこの分類に合わせる。`evidence/al274-nan-processing-contract/decision.md` の無変換転送と precision conversion の区別とも矛盾させない。この整合のため、matrix 内の汎用 PCM/MP4 文言でも Accepted residual を bit 同一性ではなく bit の変化として表す。MP4 の proof scope・verdict・runtime assurance は変更しない。
