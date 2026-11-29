# MP4 PCM bounded sample-stream materialization/copy proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 のうち、production `extract_sample_bytes` が所有する bounded sample-stream materialization/copy composition である。本 slice は MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。PR #305 が証明済みにした 1 sample byte range の full scalar accept/reject complement と integer scalar conversion を重複して主張しない。

Dispatch Spec に転記された slice design を operative input とし、base は dispatch 時点に fetch した `origin/main` = `52ffd8dd22f852b531312bc50e609e55c361db91` である。`git merge-base --is-ancestor 52ffd8dd22f852b531312bc50e609e55c361db91 origin/main` は exit 0 だった。`.devin/dispatch-specs/al274-next-after-pr305.explore.json` はこの worktree には存在しないため、Dispatch Spec の転記を正本として使う。

## 1. Property と製品リスク

MP4 PCM extraction は sample table が decode order に並べた `(file_offset, size, sd_index)` から、選択した sample-description index の payload byte だけを連結する。ここを誤ると、非選択 sample の byte が音声 stream へ混入する、file offset 順へ並べ替えられて decode order が壊れる、zero-length sample が出力 offset を進めてしまう、重複する file range の byte が欠ける、または invalid range の優先順位が変わって製品 error 契約が変わる。

この slice が所有する Property は次の 2 つである。

1. **MP4-PCM-EXTRACT-007c copy/order composition。** production `extract_sample_bytes` が、3 entries・固定長 data・payload length 0..2 の bounded valid model で、sd filter が選択した entry だけを `ChunkMap.samples` の decode order に連結し、byte 内容と出力 offset が independent oracle に一致する。
2. **MP4-PCM-EXTRACT-007d first-error composition。** valid/overflow/extends-past-end representative entries と sd filter を組み合わせた 3 entry model で、非選択 invalid entry を無視し、最初の選択 invalid entry が現行 `MediaError::Malformed` の文言 `"sample offset overflows"` または `"sample extends past end of file"` へ写像される。first-error precedence は decode order に従う。

proptest、unit test、integration test は production integration と deterministic regression を担う。proof は parser integration、dynamic arbitrary length、4+ samples、decode_pcm_bytes の mid-sample/mid-frame validation、sample output accumulation/interleaving、float conversion、multi-chunk table、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic を証明済みとみなさない。

## 2. production seam と接続条件

proof harness は production `extract_sample_bytes(data, map, sd_index)` を直接呼ぶ。proof-only copy、別実装、production 置換、`cfg(kani)` による製品実装置換は作らない。production behavior は原則変更しない。

接続条件は次である。

- sample table locating は MP4-TABLE-005 boundary に留まる。本 slice は `build_chunk_map` が既に `(offset, size, sd)` の decode-order samples を返した後の materialization/copy composition を検証する。
- 1 sample `(offset, size, data_len)` の full scalar accept/reject complement は PR #305 の `mp4_sample_byte_range_exact` が所有する。本 slice はその scalar property を再利用せず、複数 entry の selection/order/copy/error composition を独立に検査する。
- codec declaration/capability は MP4-PCM-DECL-006 boundary に留まる。本 sliceは payload byte stream が作られた後の decode、frame/channel semantics、float conversion を検証しない。
- production caller は `decode_mp4` 内で `build_chunk_map` の直後に `extract_sample_bytes` を呼ぶ。parser integration 自体は残すが、production seam がこの呼出経路にあることを read-only で確認した。

## 3. exact input domain と proof family

### 3.1 共通 bounded model

- entries: 固定 3 件。`ChunkMap.samples` の順序が decode order である。
- data length: 固定 10 byte。8〜12 byte の representative length の 1 つである。
- payload size: 0, 1, 2 byte の representative domain。
- sample-description index: entries と選択 index ともに 0..2 の finite representative domain。`u8` symbolic selector から `% 3` で全 class を生成する。`kani::assume` は使わない。
- payload byte content: 10 個の symbolic selector の下位 2 bit を `{0,1,2,255}` の alphabet へ写像する。byte 値は production の分岐入力ではなく、copy exactness の観測対象である。alphabet 内の全組合せを対象にし、任意 byte alphabet へ一般化しない。
- harness 全体で `kani::assume`、fmt/alloc/IO stub、proof-only production 置換、unwinding assertion 無効化を使わない。

### 3.2 copy/order proof

`mp4_extract_sample_bytes_copy_order_bounded_exact` は valid range representative table だけを使う。table は次の `(offset, size)` を持ち、すべて data length 10 に対して valid である。

| case | range | 意図 |
| --- | --- | --- |
| 0 | `(0, 2)` | file 先頭の非零 payload |
| 1 | `(1, 1)` | case 0 と byte 1 で overlap |
| 2 | `(2, 0)` | zero-length payload |
| 3 | `(4, 2)` | 中間 offset の非零 payload |
| 4 | `(5, 1)` | case 3 と byte 5 で overlap |
| 5 | `(8, 2)` | end == data len の非零 payload |
| 6 | `(10, 0)` | end-of-file の zero-length payload |
| 7 | `(6, 1)` | 追加の中間 offset representative |

range selector は `& 7` で 8 case のいずれかへ写像する。3 entries が独立に table case を取るため、decode order に対する file offset の out-of-order、overlapping、zero-length を含む組合せを bounded exact に覆う。任意長、4+ entries、任意 offset 全域は覆わない。

独立 oracle は production の `extend_from_slice`/filter loop を写さない。selection bitmask から decode-order entry index 列を static match で構成し、出力は固定 `[u8; 6]` buffer への index write と出力長で表す。payload length は最大 2、entries は 3 件なので expected output は最大 6 byte である。production result の length と byte 列をこの oracle と exact に照合する。

### 3.3 first-error proof

`mp4_extract_sample_bytes_first_error_bounded_exact` は valid/invalid representative table を使う。table は 8 case で、valid 4 case、extends-past-end 3 case、overflow sentinel 1 caseを持つ。

| class | ranges |
| --- | --- |
| valid | `(0, 2)`, `(2, 0)`, `(5, 1)`, `(8, 2)` |
| extends-past-end | `(9, 2)`, `(10, 1)`, `(11, 0)` |
| overflow sentinel | `(u64::MAX, 1)` |

独立 oracle は entries を decode order に 0,1,2 と明示的に調べ、選択された最初の invalid entry の class から期待する error 文言を返す。非選択 invalid entry は読み飛ばす。選択 invalid entry がなければ production result は `Ok` であり、copy/order oracle と同じ固定 output layout に一致する。最初の選択 invalid entry がある場合は、以前の valid entry の partial output を返さず、現行 `MediaError::Malformed` の exact reason に一致する。

error class は table metadata から独立に与える。`mp4_sample_byte_range` の full scalar classification を再証明せず、composition で必要な representative class の precedence だけを検査する。

## 4. coverage と残る接続条件

この proof family がカバーするのは次である。

- sd mismatch の skip と選択 entry だけの materialization。
- 非選択 invalid range の ignore。
- decode order での concatenation。file offset 順への並べ替えではないこと。
- zero-length、overlapping、out-of-order file offset、end-boundary range を含む bounded valid model。
- output byte 内容と output offset。
- overflow / extends-past-end representative の first-error precedence と exact error文言。

カバーしない接続条件は次である。

- `build_chunk_map` が production table から正しい decode order を作ることの multi-chunk end-to-end 保証。
- `decode_mp4` parser integration、track selection、compressed codec、partial ingest observation。
- dynamic arbitrary length、4+ samples、任意 offset/size 全域、任意 byte alphabet。
- decode_pcm_bytes の mid-sample/mid-frame validation、sample output accumulation/interleaving、float conversion。
- diagnostics、I/O、allocation、公開 API 全体 no-panic。

full scalar range accept/reject complement は PR #305 が証明済みである。本 slice は composition boundary を証明するのであり、scalar proof の保証を重複主張しない。

## 5. solver/memory boundary と boundary 決定

探索時点の uncertainty どおり、bounded extraction proof の solver/memory cost は未実測である。AVI の同型 small model `avi_audio_wb_concatenation_bounded_exact` は 1 proof 約 40 秒・823084 KiB で Pass した先例がある。MP4 extraction は u64 range 判定と `Vec` extend を最大 3 sample 分組み合わせるため、600 秒/proof・4 GiB RSS をこの slice の実用予算とする。

予算を超える場合は入力構造や oracle を弱めない。valid copy と first-error の structural split をさらに増やす、1 sample copy step へ分解する、または Required NotRun evidence で止める。timeout/resource abort は Fail/Pass ではなく NotRun evidence として記録する。

`#[kani::unwind(4)]` は 3 entry loop の最大反復に対応する fixed structural bound である。到達不能な追加 iteration の guarded `Vec` push を増やさないよう、過剰な unwind bound は置かない。unwinding assertion は無効化しない。

## 6. runner と予算

runner の `mp4-pcm-stream-copy` group は次の 2 proof を選択する。

- `mp4_extract_sample_bytes_copy_order_bounded_exact`
- `mp4_extract_sample_bytes_first_error_bounded_exact`

実装後の registry 総数は 63 件である。既存の env-detect、WSL mirror、per-harness sequential execution、timeout semantics、elapsed ms、raw log、`/usr/bin/time -v` max RSS、verdict schema、fail-closed、group/subset 排他、既定全件挙動は変えない。legacy timeout proof を含む全件 lane はこの slice の必須検証にしない。

canonical command は `AL_KANI_HARNESS_GROUP=mp4-pcm-stream-copy AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-stream-copy-proof/kani-canonical mise run test-formal-kani` とする。

## 7. mutation plan

primary mutation は production `extract_sample_bytes` の sd filter を無効化して非選択 sample も連結する変更である。期待は `mp4-pcm-stream-copy` lane exit 1、verdict `fail`、少なくとも 1 proof で `VERIFICATION:- FAILED` である。予備は first-error precedence または concatenation order を壊す mutationである。

diagnostic-only mutation、runner error、harness compile error、無関係 proof だけの失敗は検出証拠にしない。確認後は保存した byte-for-byte copy で完全 revert し、hash/cmp を記録して post-revert canonical lane を再実行する。post-revert evidence を canonical evidence とする。

## 8. 未証明領域

この slice で証明しない residual NotRun scope は次である。

- MP4-PCM-EXTRACT-007 Property 全体の Pass。
- dynamic arbitrary length、4+ samples、任意 byte alphabet、任意 offset/size 全域。
- decode_pcm_bytes の mid-sample/mid-frame validation、sample output accumulation/interleaving、float32/float64 conversion、NaN/Infinity。
- parser integration、multi-chunk table、stts/ctts、spc 3/4、sizes len 3/4、compressed codec semantics。
- WAV/AVI residual proof、完全 cost matrix、Lean/runner tactical redesign、legacy proof retirement。
- diagnostics、I/O、allocation、公開 API 全体 no-panic。

## 9. RF 還元判定

汎用化できる検証支援や conversion/copy seam が見つかった場合でも、本 slice では Ruviform 側ファイルや Issue を変更・起票しない。候補と理由は PR 本文と完了報告で Coordinator へ渡す。既存 ruviform#1015 は Closed であり、重複起票はしない。実装前時点では新規 RF 還元対象を確定していない。
