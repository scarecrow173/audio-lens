---
id: "DESIGN-al274FormalVerificationBoundary"
type: "design"
status: "draft"
title: "Issue #274 media parser の Property 起点形式的検証境界設計"
created: "2026-11-26"
updated: "2026-11-30"
owners: []
relations:
  source: []
  changes:
    added: []
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on:
    - "docs/specs/formal-verification.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/specs/formal-verification.md"
  refines: []
  refined-by: []
  derives-from:
    - "POLICIES.md"
    - ".agents/skills/verify-audio-lens/SKILL.md"
  derived-by: []
  verifies: []
  verified-by: []
  references:
    - "evidence/al274/verification.md"
    - "evidence/al274/residual/verdict.json"
    - "evidence/al274/stub-spike/README.md"
    - "evidence/al274-boundary/proof-inventory.json"
    - "evidence/al274-boundary/classification.json"
  defers: []
  deferred-by: []
---

# Issue #274 media parser の Property 起点形式的検証境界設計

## Context

Issue #274 の対象は WAV/MP4/AVI parser の形式的検証を、公開 API 名ではなく製品上重要な Property から再設計することである。本書はもともと proof 実装前の verification boundary/ledger 設計 slice の正本であり、後続 implementation slice の境界差分を追記する。WAV-RANGE-008、WAV-CHUNK-003/WAV-SCAN-004、MP4-BOX-002/AVI-CHUNK-001、MP4-SCAN-003、AVI-MOVI-003 tag identity、AVI-MOVI-003 movi entry composition、AVI-MOVI-003 movi scan collection、AVI stream existence/kind classification、AVI-STREAM-002 `strh` declaration field extraction/validation、AVI-STREAM-002 video `strf` BITMAPINFOHEADER declaration field extraction/validation、AVI-STREAM-002 audio `strf` WAVEFORMATEX declaration field extraction/validation の implementation slice では `crates/`、`tools/`、runner registry を変更済みである。ただし `evidence/al274-boundary/` は baseline のまま読み、ここへ遡って書き換えない。

設計 slice 時点の inventory は `evidence/al274-boundary/proof-inventory.json` / `.md` に台帳化した。その baseline では正本は `tools/run-formal-kani.mjs` の HARNESSES と `crates/al-media/tests/formal_wav.rs` / `formal_containers.rs` であり、canonical 21 proof、一時 spike 12 proof、proptest 13 件を別集合として扱った。baseline canonical のうち `detect_format_signature_rules` だけが Pass で、残り 20 件は 1500 秒/proof lane で timeout である。timeout、環境不足、exit 0、CI green は Proof Pass とみなさない。implementation slice 後の registry 正本は引き続き runner の HARNESSES であり、AVI audio strf declaration slice 時点では 33 件、format signature slice 時点では 34 件、AVI strf capture slice 後は 37 件である。

分類と target structure の baseline 正本は `evidence/al274-boundary/classification.json` / `.md` である。本書はその設計判断、比較、推奨案、ユーザーへ返す open decision、および後続 implementation slice で確定した境界差分を記述する。WAV-RANGE-008 については 2026-11-26 の再設計 slice で local proof・runner group・実走証跡を `evidence/al274-proof-redesign/` に追加し、WAV-CHUNK-003/WAV-SCAN-004 については `evidence/al274-chunk-scan-proof/` に追加した。MP4-BOX-002/AVI-CHUNK-001 の境界と実走証跡は `evidence/al274-mp4-avi-proof/` に、MP4-SCAN-003 の境界と実走証跡は `evidence/al274-mp4-scan-proof/` に、AVI-MOVI-003 tag identity の境界と実走証跡は `evidence/al274-avi-movi-tag-proof/` に、AVI-MOVI-003 movi entry composition の境界と実走証跡は `evidence/al274-avi-movi-composition-proof/` に、AVI-MOVI-003 movi scan collection の境界と実走証跡は `evidence/al274-avi-movi-scan-proof/` に、AVI stream existence/kind classification の境界と実走証跡は `evidence/al274-avi-stream-kind-proof/` に、AVI-STREAM-002 `strh` declaration field extraction/validation の境界と実走証跡は `evidence/al274-avi-strh-declaration-proof/` に、AVI-STREAM-002 video `strf` BITMAPINFOHEADER declaration field extraction/validation の境界と実走証跡は `evidence/al274-avi-strf-declaration-proof2/` に、AVI-STREAM-002 audio `strf` WAVEFORMATEX declaration field extraction/validation の境界と実走証跡は `evidence/al274-avi-strf-audio-proof/` に、AVI-STREAM-002 `strf` capture presence/copy/ordering の境界と実走証跡は `evidence/al274-avi-strf-capture-proof/` に追加する。lazy diagnostic 実装、残り Required proof、完全な cost matrix は後続 slice に残す。

## 設計原則

1. **Property と製品リスクを先に定義する。** 「API X が panic しない」ではなく、chunk 範囲外を読まない、走査が進行して終了する、Range 計算が overflow しない、PCM conversion が音を変えない、writer/reader の解釈が一致する、という検証単位に分解する。
2. **要求状態と verdict を分離する。** Required/Deferred/NotApplicable と Pass/Fail/NotRun/Unsupported を独立に記録する。現行 timeout は NotRun であり、未証明領域として管理する。
3. **保証種別を混ぜない。** proptest の Property Tested、Kani bounded exhaustive、固定長 integration proof、mutation detection evidence を同じ保証として扱わない。bounded proof を無制限入力や公開 API 全体 no-panic の証明と読み替えない。
4. **True to the Code に接続する。** pure helper/model の proof は、実装がその helper を呼ぶこと、呼出側事前条件を満たすこと、事後条件から上位契約を導くことを接続条件として記録する。
5. **CI は Daily Full CI 集約・非ブロッキングを前提にする。** PR 必須の blocking Kani lane は新設しない。ただし Required proof の NotRun は、対応する機能 slice の最終受入を止める。

## 現行 inventory の要点

| 集合 | 件数 | 現行の意味 | 設計上の扱い |
| --- | ---: | --- | --- |
| canonical Kani proof | 21 | runner に登録された正式 proof 集合。1 Pass、20 timeout | target structure と照合して分類。現行形の whole-call symbolic proof は Required proof としない |
| spike Kani harness | 12 | stub ablation の再現資産。runner 未登録 | canonical・集計・証跡から分離して維持。新規 assurance pack に混ぜない |
| proptest | 13 | 常時実行できる統計的 property test。既存証跡では 13/13 Pass | whole-parser integration・round-trip・corruption coverage の primary assurance として維持する |

現行 proof の主な問題は、parser、allocation、診断 formatting、testkit writer、container decode を一つの symbolic end-to-end proof に入れていることである。残存支配因は pointer/slice validity instrumentation、Vec/RawVec、slice bounds panic machinery、parser branch、fmt machinery であり、メモリ封じ込めよりも symex 時間と固定 proof floor が問題である。

## 推奨 target verification structure

詳細な Property 一覧、必要保証、粒度、境界、手法、実行予算、接続条件、未証明領域は `evidence/al274-boundary/classification.json` の `target_verification_structure` を正本とする。ここでは構造だけを示す。表中の要求状態は Required/Deferred/NotApplicable の厳密な語彙とし、proptest primary で Kani 側が Deferred/NotApplicable な配分は手法列と `assurance_allocation` に記録する。

### WAV

WAV は次の層に分ける。

| 層 | 代表 Property | 推奨手法 | 要求状態 |
| --- | --- | --- | --- |
| 形式判定・RIFF header | signature、RIFF size/length 整合 | Kani local proof + proptest | Required |
| chunk walker | chunk boundary、padding、scan progress/termination | Kani local proof + structural mutation proptest | Required |
| layout/PCM | format tag、bits、channels、rate、block_align、byte_rate、PCM conversion、writer encode | Kani local proof + round-trip proptest | Required |
| Range 計算 | frame count、valid/invalid range、byte offset、sample slice exactness | Kani local proof + integration proptest | Required |
| writer/header | parameter gate、block_align/byte_rate overflow、header field、padding/backpatch | proptest primary + selective local/concrete proof | Required |
| end-to-end | writer/reader round-trip、corruption no-panic | proptest primary。whole-call Kani は Deferred | Required |

チャンク境界、走査進行性、Range 計算は独立した局所 proof として設計する。これらは公開 API 全体 no-panic ではない。たとえば Range proof の成功は、`read_wav_range` が range helper の事前条件を満たし、slice index を正しく計算することを示すだけであり、layout walk、I/O、allocation、PCM decode、diagnostic の安全性を示さない。

### WAV-RANGE-008 implementation boundary(2026-11-26 再設計)

PR #281 は exact valid-range proof が 300012ms timeout で Required NotRun だった。再設計 slice では、range arithmetic の exact input domain を constructor-admitted layout 全体に置き、decode 可能な encoding へ絞らない。layout invariant は、非 zero `block_align`、u32 data length、frame-aligned data、`total_frames = data_len / block_align`、data extent が RIFF file length `u32::MAX + 8` に収まることである。public frame index は u64 全域とし、valid predicate `start < end && end <= total_frames` の下で u32 start/end へ zero-extension するのは exact reparameterization として扱う。

proof 対象は valid range の受理、frame count、byte offset、byte length、exclusive byte end、data extent 内 containment、overflow/underflow/panic の不存在、および invalid exact complement の拒否である。I/O short read、allocation、PCM decode、diagnostic formatting、公開 API 全体 no-panic は対象外に残す。compact error payload の `total_frames` は proof に含めるが、人間向け formatting は含めない。

PR #281 の timeout は wide bitvector の nonlinear multiplication monotonicity/containment に集中した。最終案では endpoint product form を捨て、production helper を constructor-faithful count product form にする。valid input は `start32`、正の `frame_count32`、`tail_frames32` で構成し、`end = start + frame_count`、`total = end + tail` とする。data length は 3 つの byte segment `start * block_align`、`frame_count * block_align`、`tail * block_align` の和として表す。これは constructor invariant と整数の distributivity による exact reparameterization であり、代表値 sampling ではない。containment は nonlinear monotonicity ではなく linear segment equality `byte_end + tail_bytes = data_offset + data_len` で検査する。詳細な候補比較と coverage 証明は `evidence/al274-proof-redesign/boundary-analysis.md` を正本とする。

runner は `AL_KANI_HARNESS_GROUP="wav-range"` で `wav_range_plan_valid_ranges_exact` と `wav_range_plan_invalid_ranges_error` を選択する。各 harness の elapsed ms、raw log、pass/fail/not_run、`/usr/bin/time -v` が利用できる環境での max RSS を verdict に残す。初期に検討した `block_align` bit width exact finite partition は、constructive decomposition が exact coverage を保ったまま単一 proof で実用予算に入ったため採用しない。

### WAV-CHUNK-003/WAV-SCAN-004 implementation boundary(2026-11-26 chunk/scan slice)

chunk boundary helper の入力は `(offset: u64, file_len: u64, size: u32)` の全数値領域とする。production scan は RIFF size field の制約下で動くが、constructor-admitted RIFF file length domain へ proof を縮めない。full u64 file/offset domain は、boundary arithmetic が total に定義でき、入力を広げる方向で保証を弱めないため採用する。`offset > file_len` は production 到達外だが、total extension として terminal trailing 側へ分類する。

証明対象は 1 回の chunk header interpretation の total correctness である。valid なら `body_start = offset + 8`、`body_end = body_start + size`、odd-sized chunk の pad、`next_offset`、file length 内 containment、少なくとも 8 byte の進行、残余量の厳密な減少、overflow/underflow/panic の不存在を検査する。invalid exact complement は size overflow、chunk extends past end、missing pad、terminal exact complement は header 不足に対応し、1..7 byte の端数を trailing byte 判定へ分類する。I/O、allocation、PCM decode、diagnostic formatting、fmt/data semantic、duplicate 判定、公開 API 全体 no-panic は proof の外に置く。

scan proof の初期 offset は production と同じ 12、`file_len >= 12` は RIFF/WAVE header 確認後に scan へ入る exact constructor precondition とする。small scan model は terminal または invalid に達するまでに高々 3 valid chunk を受理する入力列を対象にし、full u64 file length と full u32 size を保つ。4 valid chunk 以上は未証明領域に残し、bounded model の成功を unbounded scan termination と読み替えない。one-step measure decrease は exact proof の一部とするが、任意回数の帰納的合成を Kani が機械的に証明したとは扱わない。

採用する分解は single-step total correctness proof と finite unrolled small scan model の組合せである。valid/invalid proof family への分割、function contract、loop invariant、verified stub、fmt/alloc stub、`cfg(kani)` による製品実装置換は採用しない。詳細な候補比較、assume 分類、接続条件、coverage は `evidence/al274-chunk-scan-proof/boundary-analysis.md` を正本とする。

production `wav_layout` は scan position helper で header availability/terminal を判定し、header が使える場合だけ 8 byte header を読んで同じ boundary helper へ `(offset, file_len, size)` を渡す。`Advance` の `body_start` を fmt body read、`next_offset` を scan 更新に使い、invalid 分類は呼出側で既存 `MediaError::malformed` 文言へ写像する。chunk id 解釈と duplicate 判定は production loop に残すが、boundary/offset 計算を複製しない。

### MP4

MP4 は次の層に分ける。

| 層 | 代表 Property | 推奨手法 | 要求状態 |
| --- | --- | --- | --- |
| signature | detect_format の MP4 判定 | Kani local proof + proptest | Required |
| box walker | size32/size64/size0、overflow、limit、child scan progress | Kani local proof | Required |
| sample table | stts/ctts/stsc/stsz/stco の offset/count/time arithmetic | Kani local proof + round-trip proptest | Required |
| PCM declaration/extraction | codec classification、sample width/endian/sign conversion | proptest + Kani local/concrete matrix | Required |
| structural facts | required box、skipped boxes、declared facts | proptest primary | Required |
| partial ingest | compressed/missing audio を error にしない | proptest primary | Required |
| end-to-end | writer/reader round-trip、corruption no-panic | proptest primary。whole-call Kani は Deferred | Required |

### AVI

AVI は次の層に分ける。

| 層 | 代表 Property | 推奨手法 | 要求状態 |
| --- | --- | --- | --- |
| RIFF/LIST walker | chunk/LIST boundary、padding、region limit | Kani local proof | Required |
| stream declaration | strh/strf の kind/scale/rate/start/format | proptest primary + selective local matrix | Required |
| movi packet | NNdc/NNwb id、stream number、kind、body boundary | Kani local proof | Required |
| timing | movi_order の累積、remainder、stream 独立 clock | Kani local proof + integration proptest | Required |
| PCM | WAVEFORMATEX validation/conversion | Kani local proof + proptest。WAV と共有可能なら接続条件を記録 | Required |
| video/partial ingest | video metadata、missing/undecodable auds | proptest primary | Required or NotApplicable |
| end-to-end | writer/reader round-trip、corruption no-panic | proptest primary。whole-call Kani は Deferred | Required |

### MP4-BOX-002/AVI-CHUNK-001 implementation boundary(2026-11-26 mp4/avi boundary slice)

MP4 boundary helper の入力は `(at: u64, limit: u64, size32: u32, largesize: u64)` の全数値領域とする。production index は u64 scalar に写し、slice 長や enclosing box による事後 narrowing はしない。`at > limit` は production 到達外の total extension として truncated base header 側へ分類する。`largesize` は size32 == 1 の branch でだけ意味を持ち、他 branch で symbolic に渡すのは coverage を保存する exact reparameterization である。

MP4 proof は 1 回の box header interpretation の total correctness を対象にする。valid なら size32 == 0 が enclosing region end まで、size32 == 1 が 16 byte largesize header、size32 >= 8 が 8 byte base header を持ち、body_start/body_end/end-of-box が limit 内、checked arithmetic で overflow/underflow/panic がなく、少なくとも header 分進行して残余量を厳密に減らす。invalid exact complement は truncated base/largesize header、size smaller than header、largesize smaller than 16、size overflow、region end overrun である。

AVI boundary helper の入力は `(offset: u64, region_len: u64, size: u32)` の全数値領域とする。offset は enclosing region 先頭からの相対位置であり、最初の valid chunk で `body_start = 8` となる同値式を使う。`offset > region_len` は production 到達外の total extension として trailing bytes 側へ分類する。proof は empty/exact end、1..7 byte trailing、valid chunk、invalid chunk の exact complement、body end、odd-sized chunk の pad、pad を含む next offset、region limit、少なくとも 8 byte の進行、残余量減少を対象にする。

採用する分解は両者とも single-step total correctness proof である。valid/invalid proof family、finite unrolled scan model、measure-decrease 単独 proof、function contract、loop invariant、verified stub、fmt/alloc stub、`cfg(kani)` による製品実装置換は採用しない。one-step measure decrease は proof に含めるが、無制限 scan termination の機械証明とは読み替えない。MP4-SCAN-003、MP4-TABLE-005、MP4-PCM 系、AVI-MOVI-003、AVI-TIME-004、AVI-PCM 系、signature 再構成、writer/corruption whole-call proof は未証明領域または後続 slice に残す。詳細な候補比較、assume 分類、接続条件、coverage は `evidence/al274-mp4-avi-proof/boundary-analysis.md` を正本とする。

production `box_header` は size32/largesize/tag の byte 読取と error 文言生成だけを shell に残し、boundary arithmetic を `mp4_box_boundary_step` へ委譲する。top-level file scan と全 nested `child_boxes` は既存どおり `box_header` を通る。production `Chunks::next` は region-relative offset/region length/size を `avi_chunk_step` へ渡し、valid 結果から body slice・pad を含む remainder・次 offset を導く。RIFF body、`hdrl`、`strl`、`movi` の nested region は同じ iterator を使う。tag/id 解釈や `MediaError` 文言生成は shell に残し、boundary/offset 計算を複製しない。

runner は `AL_KANI_HARNESS_GROUP="mp4-avi-boundary"` で `mp4_box_header_step_exact` と `avi_chunk_step_exact` を選択する。registry は 25 件となり、per-harness elapsed ms/raw log/pass/fail/not_run/max RSS に加えて、選択 proof 数、verified proof 数、total elapsed ms、max observed RSS KiB、計測可否を持つ additive `cost_summary` を verdict に残す。既定全件挙動、fail-closed、WSL mirror、target 配置、timeout 意味論、group/subset 排他意味論は変えない。legacy proof を含む全件 lane はこの slice の必須検証にしない。

### MP4-SCAN-003 implementation boundary(2026-11-27 mp4 scan slice)

MP4 scan proof の input domain は `start<=end` の constructor/caller precondition を持つ full u64 region と、高々 4 回分の full u32 size32/full u64 largesize 列である。`start<=end` は private scan caller の invariant であり、top-level scan、length check 済みの sample entry/stsd、valid box body range 以外からは scan へ入らない。`start>end` は production 到達外の total extension として scan position helper では trailing 側へ分類するが、proof domain には含めない。`largesize` は size32==1 の branch でだけ観測される exact reparameterization である。

small scan model は terminal または invalid に達するまでに高々 3 valid box を受理する入力列を exact に覆う。4 件目の symbolic header は 3 valid box 後の invalid を含めるために使い、4 valid box 以上を受理する列は未証明領域に残す。proof は empty region の即時 complete、exact end と 1..7 byte trailing の区別、valid step の `next_offset=body_end`、少なくとも header 分の strict progress、残余量減少、first invalid 終端、boundary containment、checked arithmetic を検査する。bounded model の成功を無制限 scan termination の機械証明と読み替えない。

採用する分解は finite unrolled scan model に、最小の production scan position/next-offset transition helper を接続する構成である。production top-level scan と nested `child_boxes` は `mp4_scan_position` で terminal を判定し、`box_header` が返す valid box の `next_offset` は `mp4_box_scan_next_offset` から導く。tag 解釈、error 文言生成、`Vec<BoxHeader>` 収集は shell に残し、boundary/offset 計算を複製しない。single-step measure のみ、direct `child_boxes` proof、function contract/loop invariant は採用しない。詳細な候補比較、assume 分類、接続条件、coverage は `evidence/al274-mp4-scan-proof/boundary-analysis.md` を正本とする。

runner は `AL_KANI_HARNESS_GROUP="mp4-scan"` で `mp4_box_scan_progress_bounded_exact` を選択する。registry は 26 件となる。MP4/AVI boundary、WAV chunk/scan、WAV range の各 group は regression として再実行し、それらの proof 設計は変更しない。

### AVI-MOVI-003 tag identity implementation boundary(2026-11-27 avi movi tag slice)

movi packet tag proof の input domain は full `[u8; 4]` chunk id とする。digit prefix、kind byte、unknown/opaque suffix、non-digit prefix を sampling せず全 2^32 bit pattern で扱い、input narrowing assume は置かない。`id[2]`/`id[3]` は意味分類せず opaque kind byte として保持する。現行製品契約が unknown suffix を拒否せず保持するため、proof 側に kind validity matrix を追加しない。

proof は 1 回の tag interpretation の total correctness を対象にする。先頭 2 byte が両方 ASCII digit のときだけ受理し、`stream_no=(id[0]-b'0')*10+(id[1]-b'0')`、stream number 0..=99、kind byte の順序保持、受理/非受理の exact complement、overflow/underflow/panic の不存在を検査する。non-digit prefix は kind suffix によらず非 packet とする。

採用する分解は single total correctness tag proof である。valid/invalid proof family、combined chunk boundary + movi tag composition proof、direct movi iterator proof、AVI-TIME-004 accumulation proof は採用しない。`Vec` 展開、u128 timing 除算、remainder、複数 stream/packet 累積、codec matrix を必要としない scalar pure contract なので、小さい input domain を分割で増やさず 1 proof で exact complement を検査する。詳細な候補比較、assume 分類、接続条件、coverage は `evidence/al274-avi-movi-tag-proof/boundary-analysis.md` を正本とする。

production `movi` loop は `Chunks::next` が返した同じ inner chunk id を `avi_movi_packet_tag` へ渡し、digit 判定、stream number 計算、kind 抽出を複製しない。`Chunks::next` の boundary/offset 計算は既存どおり `avi_chunk_step` を使い、body slice、padding、error precedence、`MediaError` 文言生成、OpenDML `rec ` rejection、`Vec<MoviPacket>` 収集は shell に残す。tag proof Pass を nested movi walker 全体、AVI-MOVI-003 全体、AVI-TIME-004 の機械証明と読み替えない。

runner は `AL_KANI_HARNESS_GROUP="avi-movi-tag"` で `avi_movi_packet_tag_exact` を選択する。registry は 27 件となる。MP4/AVI boundary、MP4 scan、WAV chunk/scan、WAV range の各 group は regression として再実行し、それらの proof 設計は変更しない。legacy proof を含む全件 lane はこの slice の必須検証にしない。

### AVI-MOVI-003 movi entry composition implementation boundary(2026-11-27 avi movi composition slice)

movi entry composition proof の input domain は full `[u8; 4]` chunk id と exact list-type view `Option<[u8; 4]>` とする。`None` は direct child LIST body length 4 未満、`Some(bytes)` は body length 4 以上の先頭 4 byte を表す exact reparameterization である。body tail、padding、chunk size、offset はこの decision core が観測しない入力なのでモデル化しない。`id != LIST` に symbolic list-type view を渡すのは production 到達外または unobserved の total extension であり、decision が list-type view に依存しないことを coverage を落とさず検査する。input narrowing assume は置かない。

proof は 1 entry の semantic decision の total correctness を対象にする。exact `LIST` かつ list type 不在なら short-list reject、exact `rec ` なら rec-list reject、`rec ` の byte complement なら ignore、`LIST` 以外なら list-type view に依存せず digit tag 受理時だけ packet、それ以外は ignore とする。packet/ignore/short-list reject/rec-list reject の exact complement、stream number 0..=99 と kind byte preservation、overflow/underflow/panic の不存在を検査する。packet body boundaryは PR #284 の `avi_chunk_step_exact`、tag digit/kind arithmetic は PR #286 の `avi_movi_packet_tag_exact` が担う別層である。

採用する分解は single total correctness entry decision proof である。LIST/non-LIST exact complement family、bounded finite unrolled movi scan proof、combined chunk boundary + entry composition proof、direct movi iterator/full nested composition proof、AVI-TIME-004 accumulation proof は採用しない。finite iteration、entry ordering、`Vec<MoviPacket>` accumulation、body slice/lifetime、nested walker 全体をこの proof の保証と読み替えない。詳細な候補比較、assume 分類、接続条件、coverage は `evidence/al274-avi-movi-composition-proof/boundary-analysis.md` を正本とする。

production `movi` loop は `Chunks::next` が返した同じ inner chunk id と、`LIST` のときだけ body から作った list-type viewを `avi_movi_entry_decision` へ渡す。loop shell は short list type と exact `rec ` を現行どおり `MediaError` へ写像し、boundary/offset 計算、body slice、padding、iterator error precedence、`Vec<MoviPacket>` 収集を残す。decision helper は error 文言や `MediaError` を構築せず decision/tag だけを返す。公開 API、error precedence、正常/異常系の振る舞い、stream/timing/video/audio 解釈を変えない。

runner は `AL_KANI_HARNESS_GROUP="avi-movi-composition"` で `avi_movi_entry_decision_exact` を選択する。registry は 28 件となる。AVI movi tag、MP4/AVI boundary、MP4 scan、WAV chunk/scan、WAV range の各 group は regression として再実行し、それらの proof 設計は変更しない。legacy proof を含む全件 lane はこの slice の必須検証にしない。

### AVI-MOVI-003 movi scan collection implementation boundary(2026-11-27 avi movi scan slice)

movi scan collection proof の input domain は固定 3 件の direct child entry 列とする。各 entry は full `[u8; 4]` chunk id と exact list-type view `Option<[u8; 4]>` を独立に取り、entry composition slice と同じ exact reparameterization を使う。input narrowing assume は置かない。N=3 は packet-ignore-packet の compaction 順、reject 後の packet 非収集、先頭以外の reject precedence を同じ列で検査できる最小値である。N 固定は bounded model の明示的 scope であり、N+1 件以上の列、任意長の列、unbounded iteration termination は未証明領域に残す。

proof は production `avi_movi_entry_decision` と production scan-step helper `avi_movi_scan_step` を 3 件の symbolic entry 列へ合成した pure accumulation model の total correctness を対象にする。first reject より前の packet tag が入力順に収集されること、first reject が結果の reject 種別と停止位置を決めること、複数 reject で最も早い index が precedence を持つこと、ignore が収集へ寄与しないこと、reject 無し列で全 packet が順序を保つこと、per-entry exact complement、overflow/underflow/panic の不存在を検査する。expected oracle は production decision/helper を呼ばず raw id/list-type view から独立に分類する。

production `movi` loop は `avi_movi_scan_step` を通して decision を collect/skip/stop へ写像する。scan-step helper は semantic 分類の再命名ではなく、entry 分類を loop effect へ写す責務を持ち、proof model と production loop が同じ写像を使う。`MediaError` 文言、body slice、padding、iterator error precedence、実 `Vec<MoviPacket>` 収集は shell に残す。公開 API、error precedence、正常/異常系の振る舞い、stream/timing/video/audio 解釈を変えない。

採用する分解は fixed-count bounded movi scan collection proof である。two-entry minimal ordering proof、mp4-scan 型 needs-more bounded model、combined chunk boundary + scan composition proof、direct movi iterator/full Vec accumulation proof、AVI-TIME-004 accumulation proof は採用しない。stream existence/kind validity は scan collection と独立した fallback 候補に留める。詳細な候補比較、assume 分類、接続条件、coverage は `evidence/al274-avi-movi-scan-proof/boundary-analysis.md` を正本とする。

runner は `AL_KANI_HARNESS_GROUP="avi-movi-scan"` で `avi_movi_scan_collection_bounded_exact` を選択する。registry は 29 件となる。AVI movi composition、AVI movi tag、MP4/AVI boundary、MP4 scan、WAV chunk/scan、WAV range の各 group は regression として再実行し、それらの proof 設計は変更しない。legacy proof を含む全件 lane はこの slice の必須検証にしない。

### AVI stream existence/kind classification implementation boundary(2026-11-27 avi stream kind slice)

stream existence/kind classification proof の input domain は固定 3 件の declared stream type table `[[u8; 4]; 3]`、full `usize` stream number、full `[u8; 2]` kind とする。各 stream type は全 2^32 bit pattern、kind は全 2^16 bit pattern、stream number は machine integer domain 全体を symbolic に扱い、input narrowing assume は置かない。production tag proof が `stream_no <= 99` を保証していても 0..=99 へ縮めない。N=3 固定は input narrowing ではなく bounded model の明示的 scope であり、leading/middle/trailing position、mixed `auds`/`vids`/other、in-range/out-of-range lookup を 1 つの finite composition で覆う最小値である。より長い stream table、任意長 `Vec<StreamHead>`、strl ordering、missing `strh` を含む declaration correspondence は未証明領域に残す。

proof は 1 packet の post-scan stream/kind classification の total correctness を対象にする。lookup existence が `stream_no < 3` と一致し、lookup が type byte を保存し、exact `auds`/exact `vids`/other が complement であり、first `auds`/first `vids` が table 順の最初の一致または absence と一致し、exact `wb` だけが audio payload kind、exact `db`/`dc` だけが video frame kind、実在 `auds`/`vids` packet が kind に関係なく timeline slot owner、missing/other stream packet が owner でないこと、selected first stream への payload 帰属が stream number equality と payload role の conjunction と一致すること、overflow/underflow/panic がないことを検査する。unknown kind は reject せず opaque に保持し、`pc` は video frame ではないが `vids` timeline slot を消費する現行契約を変えない。

採用する分解は fixed-table stream existence/kind classification proof である。production 側では lightweight `fcc_type` view を介する pure helper/predicate 群に分類規則を集約し、`packet_ticks`、`stream_timings`、first `auds`/`vids` selection、audio `wb` filter、video `db`/`dc` count/extraction filter が同じ規則を使う。proof は `StreamHead.format`、payload bytes、body slice、`Vec` accumulation、iterator、allocation、I/O を入力に持たず、type-only table は production `streams` と同じ hdrl 順の exact reparameterization である。`scale`/`rate`/`start`/`length`/`sample_size`/`strf` payload は classification core が観測しない入力として除外する。scalar predicate-only proof、小 proof family、scan collection 合成、direct layout/real Vec composition、AVI-STREAM-002 declaration validation、AVI-TIME-004 accumulation は採用しない。詳細な候補比較、assume 分類、接続条件、coverage は `evidence/al274-avi-stream-kind-proof/boundary-analysis.md` を正本とする。

runner は `AL_KANI_HARNESS_GROUP="avi-stream-kind"` で `avi_stream_kind_classification_bounded_exact` を選択する。registry は 30 件となる。AVI movi scan/composition/tag、MP4/AVI boundary、MP4 scan、WAV chunk/scan、WAV range の各 group は regression として再実行し、それらの proof 設計は変更しない。legacy proof を含む全件 lane はこの slice の必須検証にしない。


### AVI-STREAM-002 strh declaration implementation boundary(2026-11-27 avi strh declaration slice)

strh declaration proof の input domain は full `usize` body length scalar と fixed `[u8; 48]` symbolic prefix の組合せとする。length scalar は machine integer domain 全体を取り、`body_len < 48` の reject classと `body_len >= 48` の accept classの exact complementを検査する。fixed prefixは受理 body の先頭 48 byteが取りうる全 bit patternを覆う。48 byte以降の trailing payloadは production fixed-prefix extraction helperが型上観測しないためモデル化せず、offset 4..20・36..44 の未観測 byteは proof assertionが出力を観測 offsetだけで規定することで non-dependenceを検査する。input narrowing assumeは置かない。任意長 body slice、実 `Vec<StreamHead>`、`strl` ordering/missing `strh` を含む declaration correspondenceは未証明領域に残す。

proof は 1 回の `strh` declaration field extraction/validationの total correctnessを対象にする。length gate、`fcc_type` byte順序保持、offset 20/24/28/32/44 の little-endian u32 decode、`StreamHead` への field写像に対応する declaration field view、overflow/underflow/panic の不存在を検査する。`fcc_type` の `auds`/`vids`/other 分類は PR #289 の stream existence/kind classificationが担う別 propertyであり、この proofでは byte順序保持だけを扱う。

採用する分解は production length predicateと fixed-prefix extraction helperを接続した single bounded exact proofである。production `parse_strh` は `avi_layout` の `strl` loopから呼ばれ、length predicateで現行どおり 48 byte未満を同じ error文言で拒否し、受理時は先頭 48 byteを fixed prefixへ写して extraction helperを呼び、結果を `StreamHead` へ写す。`strf` bodyの `Vec` 複製、`has_strh`、body slice/lifetime、iterator/error precedenceは shellに残す。length-gate-only proof、field-decode-only proof、valid/invalid length family、combined strh+strf proof、direct layout composition proof、full AVI-STREAM-002 declaration validation proof、AVI-TIME-004 accumulation proofは採用しない。詳細な候補比較、exact reparameterization根拠、assume分類、接続条件、coverageは `evidence/al274-avi-strh-declaration-proof/boundary-analysis.md` を正本とする。

runner は `AL_KANI_HARNESS_GROUP="avi-strh-declaration"` で `avi_strh_declaration_bounded_exact` を選択する。registryは 31 件となる。AVI stream kind、AVI movi scan/composition/tag、MP4/AVI boundary、MP4 scan、WAV chunk/scan、WAV rangeの各 groupは regressionとして再実行し、それらの proof設計は変更しない。legacy proofを含む全件 laneはこの sliceの必須検証にしない。

### AVI-STREAM-002 video `strf` declaration implementation boundary(2026-11-27 avi strf declaration slice)

video `strf` declaration proof の input domain は full `usize` body length scalar と fixed `[u8; 40]` symbolic prefix の組合せとする。length scalar は machine integer domain 全体を取り、`body_len < 40` の first `vids` metadata local rejection classと `body_len >= 40` の extraction classの exact complementを検査する。fixed prefixは受理 bodyの先頭 40 byteが取りうる全 bit patternを覆う。40 byte以降の trailing payloadは production fixed-prefix extraction helperが型上観測しないためモデル化せず、offset 0..4・12..14・20..40 の未観測 byteは proof assertionが出力を観測 offsetだけで規定することで non-dependenceを検査する。input narrowing assumeは置かない。任意長 body slice、実 `Vec<StreamHead>`、`strf` presence/copy/ordering、`strl` ordering/missing `strh`を含む declaration correspondenceは未証明領域に残す。

proof は 1 回の video `strf` BITMAPINFOHEADER declaration field extraction/validationの total correctnessを対象にする。length gate、width offset 4..8、height bit pattern offset 8..12、bits per pixel offset 14..16、compression offset 16..20 の little-endian decode、height の signed/`unsigned_abs` metadata semantics、declaration field viewへの写像、overflow/underflow/panic の不存在を検査する。width/height/compression/bits per pixel の値 validity matrixは追加しない。BITMAPINFOHEADER decode suitability validationは `dib_format` の別責務であり、この proofの保証に含めない。

採用する分解は production length predicateと fixed-prefix extraction helperを接続した single bounded exact proofである。production `video_info` は first `vids` metadata use siteとして、length predicateで現行どおり 40 byte未満を同じ error文言で local errorにし、受理時は先頭 40 byteを fixed prefixへ写して extraction helperを呼び、結果を `VideoInfo` へ写す。`avi_layout` の `strf` body `Vec` 複製、fps/frames/duration、codec string rendering、feature extraction、body slice/lifetime、iterator/error precedenceは shellに残す。audio WAVEFORMATEX proof、shell presence/capture proof、length-gate-only proof、field-decode-only proof、valid/invalid length family、combined audio+video proof、direct layout composition proof、full AVI-STREAM-002 declaration validation proof、AVI-TIME-004/AVI-PCM/MP4-TABLE-005 proofは採用しない。詳細な候補比較、exact reparameterization根拠、assume分類、接続条件、coverageは `evidence/al274-avi-strf-declaration-proof2/boundary-analysis.md` を正本とする。

runner は `AL_KANI_HARNESS_GROUP="avi-strf-declaration"` で `avi_video_strf_declaration_bounded_exact` を選択する。registryは 32 件となる。AVI strh declaration、AVI stream kind、AVI movi scan/composition/tag、MP4/AVI boundary、MP4 scan、WAV chunk/scan、WAV rangeの各 groupは regressionとして再実行し、それらの proof設計は変更しない。legacy proofを含む全件 laneはこの sliceの必須検証にしない。

### AVI-STREAM-002 audio `strf` WAVEFORMATEX declaration implementation boundary(2026-11-27 avi audio strf declaration slice)

audio `strf` declaration proof の input domain は full `usize` body length scalar と fixed `[u8; 16]` symbolic prefix の組合せとする。length scalar は machine integer domain 全体を取り、`body_len < 16` の structural rejection classと `body_len >= 16` の extraction classの exact complementを検査する。fixed prefixは受理 bodyの先頭 16 byteが取りうる全 bit patternを覆う。16 byte以降の trailing payload（`cbSize`やextensionを含む）は production fixed-prefix extraction helperが型上観測しないためモデル化せず、これは input narrowingではなく exact reparameterization である。fixed prefix内には未観測 byteがない。input narrowing assumeは置かない。任意長 body slice、実 `Vec<StreamHead>`、`strf` presence/copy/ordering、`strl` ordering/missing `strh`を含む declaration correspondence、first `auds` selection、`wb` scan/concatenationは未証明領域に残す。

proof は 1 回の WAVEFORMATEX declaration field extraction/validationの total correctnessを対象にする。length gate、format tag offset 0..2、channels offset 2..4、sample rate offset 4..8、byte rate offset 8..12、block align offset 12..14、bits per sample offset 14..16 の little-endian decode、`FmtChunk` declaration field viewへの写像、overflow/underflow/panic の不存在を検査する。unsupported format tag、zero channels/sample rate/block align、inconsistent block align/byte rateを structural extraction段階で新たに拒否しない。codec/layout semantic validationは `sample_layout` の別責務であり、この proofの保証に含めない。

採用する分解は production length predicateと fixed-prefix extraction helperを接続した single bounded exact proofである。production `parse_fmt` は length predicateで現行どおり 16 byte未満を同じ error文言で拒否し、受理時は先頭 16 byteを fixed prefixへ写して extraction helperを呼ぶ。first `auds` decode pathは `avi_layout` `strf` copy → `StreamHead.format` → `decode_waveformatex` → `parse_fmt`、probeは `parse_fmt`を通して同じ規則を使う。direct `parse_fmt` dynamic slice proof、length-gate-only proof、field-decode-only proof、valid/invalid length family、semantic validation proof、shell presence/capture proof、combined audio+video proof、direct layout composition proof、full AVI-STREAM-002 declaration validation proof、AVI-TIME-004/AVI-PCM/MP4-TABLE-005 proofは採用しない。詳細な候補比較、exact reparameterization根拠、assume分類、接続条件、coverageは `evidence/al274-avi-strf-audio-proof/boundary-analysis.md` を正本とする。

runner は `AL_KANI_HARNESS_GROUP="avi-strf-audio-declaration"` で `avi_audio_strf_declaration_bounded_exact` を選択する。registryは 33 件となる。AVI video strf declaration、AVI strh declaration、AVI stream kind、AVI movi scan/composition/tag、MP4/AVI boundary、MP4 scan、WAV chunk/scan、WAV rangeの各 groupは regressionとして再実行し、それらの proof設計は変更しない。legacy proofを含む全件 laneはこの sliceの必須検証にしない。

### Container format signature detection implementation boundary（2026-11-27 format signature slice）

format signature detection proof の input domain は full `usize` input length scalar と fixed `[u8; 12]` symbolic prefix の組合せである。length scalar は machine integer domain 全体を取り、`len < 8`、`8 <= len < 12`、`len >= 12` の exact complement を検査する。fixed prefix は signature decision が観測する最大領域である先頭 12 byte の全 bit pattern を覆う。12 byte 以降の trailing byte は production helper が型上観測しないためモデル化せず、これは representative sampling や input narrowing ではなく exact reparameterization である。short input では prefix 内の未供給位置を symbolic filler のまま残し、実長さ未満の byteを偶然観測する実装を拒否する。input narrowing assume、fmt/alloc stub、`cfg(kani)` による製品置換は使わない。

proof は `signature_format_from_prefix` の total correctnessを対象にし、length gate、exact `RIFF`/`WAVE`/`AVI `/`ftyp` byte mapping、RIFF precedence、unknown RIFF form non-fallback、`None` complement、trailing/filler byte non-dependence、算術/indexing 安全性を検査する。public `detect_format` は先頭最大 12 byteを zero-filled fixed prefix へ captureし、元の input lengthとともに同じ production helperへ渡す。proof側は filler を symbolic に保つため、zero-filled shell はその reachable subsetとして含まれる。proof は len 0/7/8/11/12/13 の public shell matrixでこの接続を検査するが、任意長 public input shell copy の完全合成、caller dispatch/probe/decode integration、MP4/AVI/WAV parser correctness、container semantic validation、PCM、timing、writer round-trip、corruption no-panic、I/O、allocation、diagnostic formatting、public API 全体 no-panicは未証明領域に残す。leading `free`/`wide`/`styp`/`mdat`/`moov` の MP4 recognition拡張は現行契約変更なので行わない。

runner は `AL_KANI_HARNESS_GROUP="format-signature"` で `format_signature_detection_bounded_exact` を選択する。registryは 34 件となる。legacy `detect_format_signature_rules` は削除せず、signature subset regressionとして実行する。AVI audio/video `strf` declaration、AVI `strh` declaration、AVI stream kind、AVI movi scan/composition/tag、MP4/AVI boundary、MP4 scan、WAV chunk/scan、WAV rangeの各 groupは regressionとして再実行し、それらの proof設計は変更しない。legacy proofを含む全件 laneはこの sliceの必須検証にしない。詳細な候補比較、exact reparameterization根拠、assume分類、接続条件、coverageは `evidence/al274-format-signature-proof/boundary-analysis.md` を正本とする。

### AVI-STREAM-002 `strf` capture presence/copy/ordering implementation boundary（2026-11-27 avi strf capture slice）

`strf` capture proof family の input domain は、full `[u8; 4]` chunk idを取る classification proof、固定 3 件の symbolic class selector付き entry列を取る ordering proof、presence bitと bounded payloadを取る materialize proofに分かれる。各 payloadは full `u8` length selector、full `[u8; 2]` payload storageを独立に取る。class selectorは full `u8` の剰余写像で 3 variantすべてを覆う冗長 encodingであり、input narrowingではない。length selectorは剰余写像で payload length `{0,1,2}` を作る冗長 encodingであり、lengthを制限する `kani::assume` は置かない。実 payload length 1/2のとき先頭 byteだけが実在し、残りの storage byteは symbolic fillerである。full id bit pattern、ordering、length 0/1/2、実在 payload byteを symbolicに覆う。fixed 3 entryと payload max len 2は theorem statementの明示的 bounded scopeであり、4件以上の entry列、len 3以上の copy、任意長 body slice、実 `Vec` growthは未証明領域に残す。

proof は exact `strh`/exact `strf`/otherの disjoint exhaustive分類、exact `strf`だけの capture更新、absence/presence、複数 `strf` の last-write-wins、non-`strf` non-interference、materialize後の length/content/byte order保存、算術/indexing安全性を検査する。capture seam内部では missingを `None`、empty `strf`を `Some(empty slice)` として区別できるが、現行 `StreamHead.format` へ materializeした後はどちらも empty `Vec` である。製品 observable semanticsとして missing-vs-emptyを区別する証明とは読み替えない。

採用する分解は production entry classification/capture/materialize helperを fixed 3 stepの scan orderで合成する 3 proof familyである。full id classification、presence/copy/ordering、bounded materialize copyをそれぞれ独立した bounded exact proofで検査する。production `avi_layout` の inner loopは全 entryを scan orderで同じ capture helperへ通し、loop外で `head.format` を一度だけ materializeする。proof内 oracleは production helperを呼ばず raw symbolic entriesから独立に exact `strf` occurrence/last capture/expected bytesを計算する。`Chunks` iterator、error precedence、missing `strh` filter、実 `Vec<StreamHead>` accumulation、declaration correspondence、decode correctnessは shellまたは未証明領域に残す。詳細な候補比較、exact reparameterization根拠、assume分類、接続条件、coverageは `evidence/al274-avi-strf-capture-proof/boundary-analysis.md` を正本とする。

runner は `AL_KANI_HARNESS_GROUP="avi-strf-capture"` で `avi_strl_entry_classification_exact`、`avi_strf_capture_ordering_bounded_exact`、`avi_strf_materialize_bounded_exact` を選択する。registryは 37 件となる。format signature、AVI audio/video `strf` declaration、AVI `strh` declaration、AVI stream kind、AVI movi scan/composition/tag、MP4/AVI boundary、MP4 scan、WAV chunk/scan、WAV rangeの各 groupは regressionとして再実行し、それらの proof設計は変更しない。legacy proofを含む全件 laneはこの sliceの必須検証にしない。

### AVI first-audio `wb` 連結の implementation boundary

PR #295/#296 の `strf` capture は format を供給する。この slice はそれと
独立に、最初の `auds` に属する exact `wb` body を mux 順に連結する。
body の混入・欠落・順序違いは `decode_waveformatex` の入力を変え、
`IngestResult` の PCM や availability/provenance に現れる。

固定 3 stream と固定 3 packet を取る。各 body は 0〜2 byte で、実在 byte
は全 bit pattern を取る。PR #289 の first selection と payload predicate
の exactness により、type class、index 0/1/2/out-of-range、`wb`/non-`wb`
に再パラメータ化できる。各 selector は全射で `kani::assume` は使わない。
proof は本番の first selection と `avi_selected_audio_pcm` を呼び、独立
oracle の寄与長と prefix offset で全出力 byte と安全性を検査する。

`decode_layout` は選択済み音声の連結を helper に委ね、空の場合の unavailable、
非空の場合の decode 入力、audio 非要求時の bypass を維持する。映像と timing
は変更しない。walker と error mapping は構造と runtime test で接続し、
局所 Pass を動的 table/collection、任意長 copy、一般の `Vec` growth、
missing-vs-empty の製品意味論、declaration correspondence、映像/時刻、
PCM、MP4、公開 API 全体の証明には転用しない。

`AL_KANI_HARNESS_GROUP="avi-wb-concatenation"` は
`avi_audio_wb_concatenation_bounded_exact` を選択する。この追加時点の registry は 38 件。
`strf` capture を含む既存の 13 group は回帰として再実行し、legacy 全件
lane は対象外とする。実行予算、除外・重い後続 Property、分解比較は
[境界分析](../../evidence/al274-avi-wb-concatenation-proof/boundary-analysis.md)、
結果は同ディレクトリの `verification.md` と ledger に記録する。

### AVI-STREAM-002 `strh` presence と最初のエラー

一つの `strl` に正常な `strh` が一件以上あり、走査を完了した場合だけ
stream を一件追加する。短い `strh` があれば、先行する正常な `strh` が
あってもその位置で失敗する。`avi_layout` は tag 分類後の `parse_strh` と
presence 更新を `avi_strh_presence_step` に委ねる。構造エラーの伝播、
`strf` capture、走査後の `streams.push` は従来の順序のまま残す。

局所 proof はこの step を単一 `strl` の固定 3 entry で合成する。
各 entry は `Other`（空の `strf` または `JUNK`）、48 byte の正常な
`strh`、47 byte の不正な `strh` のいずれかとし、ヘッダーはゼロ埋め
とする。独立 oracle は最初の不正 entry の位置、またはエラーがない
場合の正常 entry の有無を返す。任意長の nested walker、複数 `strl`、
全宣言の対応、timing、PCM、公開 API 全体の no-panic は証明対象外。
実パーサーテストは stream table と既存の malformed エラーを確認する。

`AL_KANI_HARNESS_GROUP="avi-strh-presence"` は
`avi_strh_presence_bounded_exact` を選択する。registry は 39 件。
予算、除外、変異は
[境界分析](../../evidence/al274-avi-strh-presence-proof/boundary-analysis.md)、
実行と Sync Commit は同ディレクトリの証跡に記録する。

### AVI-TIME-004 ストリーム開始 tick

`packet_ticks` の初期値だけを局所証明の境界とする。製品 helper
`avi_stream_start_tick` は全 `u32` 入力対に対し、`dwStart * dwScale`
が `i64::MAX` 以下なら正確な tick を返し、超えるなら拒否する。
独立 oracle は `u64` へ幅拡張した積を `i64::MAX as u64` と比較する。
入力領域は分割せず、`assume`、stub、反復 bound は使わない。

初期化は従来どおり stream 宣言順で packet 処理前に行う。
`packet_ticks` の回帰テストは、非ゼロの初回 tick と、packet を持たない
他種 stream に対する既存の `Malformed` を確認する。
remainder、packet 増分・累積、stream 間の分離、PCM、parser 全体は
局所証明に含めない。

`AL_KANI_HARNESS_GROUP=avi-clock-start AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
で `avi_stream_start_tick_exact` を選択する。registry は 40 件。
1 proof の予算は 600 秒以内・ピーク RSS 4 GiB 未満とする。
[境界分析](../../evidence/al274-avi-clock-start-proof/boundary-analysis.md)
に oracle と除外範囲を、同ディレクトリの証跡に実行結果と変異を記録する。

### MP4-PCM-DECL-006 declaration/capability implementation boundary

この slice は fixed scalar sound-entry declaration domain に限定する。
製品 seam は codec declaration を返す `pcm_layout`、width matrix を返す
`pcm_sample_width_value`、zero channels/sample rate と width support を
合成する `pcm_supported_width`、最初の PCM declaration を選ぶ
`first_pcm_declaration` である。`pcm_tracks` と最初の PCM extraction
selection は同じ first-declaration 規則を共有し、error precedence を
変えない。sample table、payload byte extraction、endian conversion、
PCM decode semantics、parser integration、diagnostics、I/O、allocation は
proof の保証に含めない。

proof family は 2 件である。`mp4_pcm_declaration_classification_exact` は
full `[u8; 4]` codec、full u16 channels/bits、full u32 sample rate、
presence bit + full u32 value の `lpcm_flags`、presence bit + full u8
flags/sample size の `pcmC` を入力に、legacy PCM、ISO `ipcm`/`fpcm`、
`lpcm` flags/default、unknown/compressed complement を独立 oracle と
比較する。`mp4_pcm_capability_width_exact` は width matrix、zero gate、
declaration から capability への composition を検査する。input narrowing
`kani::assume`、fmt/alloc/IO stub、loop bound は使わない。`Option` の
presence bit は全 Variant を覆う exact reparameterizationであり、
`lpcm` 以外の flags や ISO 以外の `pcmC` も symbolic に渡して非依存を
検査する。

`AL_KANI_HARNESS_GROUP=mp4-pcm-declaration AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
で 2 proof を選択する。registry は 42 件。1 proof の予算は 600 秒以内・
ピーク RSS 4 GiB 未満とする。mutation は integer 24-bit width の byte
数を壊して lane failure を確認し、byte-for-byte revert 後に同じ laneを
再実行する。境界、oracle、除外範囲、実行結果、変異、費用は
[境界分析](../../evidence/al274-mp4-pcm-declaration-proof/boundary-analysis.md)
と同ディレクトリの証跡に記録する。

### MP4-TABLE-005 stsc/chunk-map implementation boundary

この slice は MP4 sample table arithmetic のうち、production `chunk_samples` が
所有する stsc validation/per-chunk expansion と、production `append_chunk_samples` /
`build_chunk_map` が所有する stsz 件数整合、stco 起点の sample file-offset 累積、
`checked_add` overflow rejection に限定する。stts/ctts time accumulation、box parser
integration、sample extraction/conversion、diagnostics、I/O、allocation、
unbounded/任意長 table、公開 API 全体 no-panic は含めない。

validation family は chunk 0..3、stsc entry 0..2、`first_chunk` 0..5、
`samples_per_chunk` 0..4、sample-description index 0..2 の bounded domain を保ち、
len/chunks structural split で production `chunk_samples` を直接検証する。
materialization family は direct multi-chunk end-to-end proof が solver/memory budget に
乗らない実測を踏まえ、behavior-preserving な production seam `append_chunk_samples`
へ分解する。helper proof は `(spc, sizes.len)` pair `(1,0), (1,1), (2,1), (2,2)`、full u32 sample size、
full u64 chunk offset、sample-description index 1..2 の fixed shapeで、decode-order
offset、`idx` 進行、partial mutation、size exhaustion、overflow exact complementを検証する。
end-to-end proof は production `build_chunk_map` の empty、single-sample accept/overflow、
short/overlong count mismatch composition を検証する。multi-chunk end-to-end
materialization、spc 3/4、sizes 3..4、3 件以上 sample は residual NotRun scopeである。

いずれも `kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。
explicit unwind は到達反復に合わせ、unwinding assertion を残す。mutation は chunk
offset の checked overflow rejection を壊して lane failure を確認し、byte-for-byte
revert 後に同じ lane を再実行する。境界、実測 cost、中止 trial、実行結果、変異、
費用は [境界分析](../../evidence/al274-mp4-table-chunk-map-proof/boundary-analysis.md)
と同ディレクトリの証跡に記録する。

`AL_KANI_HARNESS_GROUP=mp4-table-chunk-map AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
で 14 proof を選択する。registry は 56 件。1 proof の予算は 600 秒以内・
ピーク RSS 4 GiB 未満とする。

### MP4-PCM-EXTRACT-007 scalar extraction/integer conversion implementation boundary

この slice は MP4 PCM extraction の最初の scalar/fixed-width subboundaryに限定する。
sample byte range の製品 seam は `mp4_sample_byte_range` であり、production
`extract_sample_bytes` は従来どおり decode-order の samples から payload byte を
連結するが、overflow/end-of-file 判定と usize range 写像だけをこの seam に委譲する。
error 文言は `"sample offset overflows"` / `"sample extends past end of file"` の
現行契約を維持する。integer conversion の製品 seamは `decode_pcm_integer_sample`
であり、production `decode_pcm_bytes` の integer loop が 1 sample の wire byte から
native-scale f64 への写像をこの seam に委譲する。float path、sample ordering/copy、
dynamic Vec concatenation、frame alignment/interleaving、parser integration、
compressed codec semantics、diagnostics、I/O、allocation は proof の保証に含めない。

proof family は 5 件である。`mp4_sample_byte_range_exact` は full u64 sample
offset、full u32 sample size、full usize data length を入力に、u64 checked end
overflow、`end <= data.len`、usize range 写像の exact accept/reject complementを
u128 oracle と比較する。`mp4_pcm_integer_sample_width8/16/24/32_exact` は fixed
symbolic byte storage と symbolic signed/big_endian bit を使い、8/16/24/32 bit、
LE/BE、signed/unsigned-offset の全組合せについて、符号拡張と unsigned centeringを
独立に計算する oracle と production seam の f64 出力を bit-exact に比較する。
`kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。unwind
boundは width+1 に一致させ、unwinding assertion を残す。

`AL_KANI_HARNESS_GROUP=mp4-pcm-extraction AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
で 5 proof を選択する。registry は 61 件。1 proof の予算は 600 秒以内・
ピーク RSS 4 GiB 未満とする。mutation は unsigned centering を壊して lane failure
を確認し、byte-for-byte revert 後に同じ laneを再実行する。境界、oracle、除外範囲、
実行結果、変異、費用は
[境界分析](../../evidence/al274-mp4-pcm-extraction-proof/boundary-analysis.md)
と同ディレクトリの証跡に記録する。


### MP4-PCM-EXTRACT-007 stream-copy implementation boundary

この slice は MP4 PCM extraction の bounded sample-stream materialization/copy
subboundary に限定する。production `extract_sample_bytes` は decode-order の
sample tuple 列を走査し、選択された sample-description index の entry だけを
`mp4_sample_byte_range` へ渡し、payload byte を output Vec へ順序どおり連結して、
選択された最初の不正 entry で停止する。証明するのは 3 entry までの bounded
representative stream、10 byte data、選択ごと最大 2 byte、合計最大 6 byte output の
composition である。float conversion、frame alignment/interleaving、4 entry 以上、
任意長/大容量 stream、multi-chunk table construction、parser integration、compressed
codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic は保証外である。

proof family は 2 件である。`mp4_extract_sample_bytes_copy_order_bounded_exact` は
全 entry が valid な代表範囲で、sample-description filtering、decode-order、zero-length
entry、overlapping/out-of-order file range、byte 値そのものの copy を独立 oracle と
比較する。`mp4_extract_sample_bytes_first_error_bounded_exact` は valid/overflow/
past-end representative range を持つ 3 entry について、選択された最初の不正 entry が
`"sample offset overflows"` / `"sample extends past end of file"` のどちらを返すか、
未選択の不正 entry を無視すること、error がない場合の copy exactness を検査する。
input narrowing `kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。
explicit unwind は 3 entry production loop を覆う 4 とし、unwinding assertion を残す。

`AL_KANI_HARNESS_GROUP=mp4-pcm-stream-copy AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
で 2 proof を選択する。当時の registry は 63 件だった。1 proof の予算は 600 秒以内・
ピーク RSS 4 GiB 未満とする。mutation は production `extract_sample_bytes` の sample-description filterを外して lane
failure を確認し、byte-for-byte revert 後に同じ laneを再実行する。境界、oracle、
除外範囲、実行結果、変異、費用は
[境界分析](../../evidence/al274-mp4-pcm-stream-copy-proof/boundary-analysis.md)
と同ディレクトリの証跡に記録する。


### MP4-PCM-EXTRACT-007 decode validation/ordering implementation boundary

この slice は production `decode_pcm_bytes` が所有する validation composition と fixed small integer stream ordering/interleaving に限定する。mid-sample/mid-frame 判定は private pure seam `pcm_decode_validation` へ分解し、production `decode_pcm_bytes` はその verdict を現行どおりの `InputUnavailable`/`Malformed` error 種別と文言へ写像する。公開 API、precision、対応形式、decode/extraction semantics は変えない。proof-only copy や `cfg(kani)` production 置換は作らない。

proof family は 5 件である。`mp4_decode_pcm_validation_bounded_exact` は full bool `float`、full u16 `bits`/`channels` と、width/channels から構成する 8 個の structural representative data length を使い、unsupported width、mid-sample、mid-frame、accept の exact complement と precedence を u128 arithmetic の independent oracle と比較する。zero channel は private seam の現行契約として、zero length accept・positive length mid-frame を独立にモデル化する。`mp4_decode_pcm_integer_stream_order_width8/16/24/32_bounded_exact` は 2 channel/2 frame/4 sample の fixed stereo streamで、production `decode_pcm_bytes` の output index `frame * channels + channel`、wire byte offset、endianness、signed/unsigned-offset を independent oracle と照合する。byte alphabet は `{00,01,7f,80,fe,ff,55,aa}` の representative set に限定し、scalar conversion の全 byte 域は既存 width別 proof に残す。`kani::assume`、fmt/alloc/IO stub、unwinding assertion 無効化は使わない。

`AL_KANI_HARNESS_GROUP=mp4-pcm-decode AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
で 5 proof を選択する。registry は 68 件。1 proof の予算は 600 秒以内・
ピーク RSS 4 GiB 未満とする。shape selector を持つ初期 stream probe は width8 でも
5 分時点で RSS 5.1 GiB を超えたため、mono/1 frame を含む shape を structural split
せずに 1 proof へ入れる構成は採用しない。固定 stereo/two-frame へ分けたのは
入力 narrowing ではなく cost cliff への境界分解であり、mono、3+ channel、
1/3+ frame、任意長 stream、float conversion、multi-chunk、parser integration は
未証明 scope に残す。mutation は frame stride を width へ縮めて lane failure を確認し、
byte-for-byte revert 後に同じ lane を再実行する。境界、oracle、除外範囲、実行結果、
変異、費用は
[境界分析](../../evidence/al274-mp4-pcm-decode-proof/boundary-analysis.md)
と同ディレクトリの証跡に記録する。

### MP4-PCM-EXTRACT-007 float scalar conversion と接続条件

PR #327 では、production `decode_pcm_bytes` が呼ぶ f32/f64 scalar helper を、
幅ごとの全 wire bits と両 endian について独立整数 oracle と照合した。
f64 は NaN を含むワイヤ同一性、f32 は非 NaN の widened bit 同一性と NaN 分類を
証明した。assume、stub、入力分割はない。[既存証拠](../../evidence/al274-mp4-pcm-float-conversion-proof/verification.md)の
2 件の Pass を引き継ぐが、この設計変更で proof を再実行したわけではない。

[接続条件 C1–C6](../../evidence/al274-mp4-pcm-extract-boundary/boundary-analysis.md) の証拠が
揃うまで、Property は Required / NotRun とする。内部 PCM の native-scale `f64` は
f32 NaN の符号・ペイロード・quiet bit の写像を定めないため、その同一性は
Accepted residual とする。4+ entries、任意長 Vec、multi-chunk、parser integration の
直接 proof、AVI residual、MP4-TABLE-005、WAV-WRITER-009 はこの設計 slice の対象外である。
runner/Daily と bounded/lazy/分割の実行戦術は、必要な保証と接続条件に照らして後続で評価する。

## canonical 21 proof の disposition 要約

- **Kani に残す/再構成:** `detect_format_signature_rules`。small pure property に適合するが、len 0,7,8,11,12,13 と RIFF/ftyp 競合の boundary matrix に再構成する。
- **Required replacement NotRun:** `header_reads_valid_ranges_slice_exact`、`header_reads_invalid_ranges_error`。現行 fixture whole-read proof ではなく、Range arithmetic の局所 proof に置き換える。
- **再構成（Deferred）:** WAV/container whole-call no-panic、MP4/AVI writer symbolic end-to-end proof。対応する local property または proptest primary assurance へ分解する。
- **廃止/統合（Deferred）:** unsigned early reject、mutation-only/truncation-only whole-parser proof。signature/boundary proof と proptest coverage に統合する。

現行 proof をすぐ削除しない。代替となる Required local proof が Pass し、proptest/未証明領域の対応が ledger 化されるまでは legacy inventory として残し、Required proof の計算対象から外す。これは現行 timeout を隠すためではなく、保証の空白を無断で作らないためである。

## fmt Stub と入力領域の監査

既存 stub evidence は read-only 引用とし、新たな Kani 計測は行わない。

- WAV の `wav_reads_never_panics_unsigned` と `read_wav_range_never_panics_signed` には `std::fmt::format` の empty stub がある。memchr/PadAdapter を除去して product 側到達は進んだが、1500 秒/proof でも verdict を返さなかった。
- fmt stub を維持できるのは、Result と error reason 文字列を検査しない proof に限る。formatting 自体の panic/alloc 挙動、message 長依存 allocation、diagnostic 内容は保証範囲から除外される。したがって、成功しても公開 API の無条件 no-panic ではなく、条件付き bounded guarantee である。
- MP4 writer proof では codec assertion が `format!` 生成文字列を使うため、fmt stub は contract-equivalent ではない。spike の fmt/both は cost mechanism の control であり、product 反例や採用根拠として扱わない。
- alloc-error stub は failure endpoint の event を減らしたが wall-clock/RSS/到達深度を有意に改善しなかった。採用しない。
- memory-safety instrumentation、slice bounds、pointer validity は stub しない。これらを外すと検証対象の安全性そのものを弱める。
- WAV Range proof の u8 由来 [0,255] は 8frame fixture の分岐代表には有効だが、公開 u64 API 全域ではない。valid/invalid pair の分割自体は補集合で coverage を落とさない一方、fixture 外への一般化はできない。
- mutation-only/truncation-only 分割は per-proof 分岐を減らすが、mutation+truncation の複合入力は proptest に依存する。proptest を形式的網羅と同値に扱わない。
- MP4 signed と AVI signed は RIFF size field が偶然 `ftyp` になる入力で重複し得る。unsigned との union coverage は失われないが、「厳密に disjoint な 3 分割」という表現は正確ではない。

## Boundary design options

### Option A: assurance pack（推奨）

proptest 13 件を常時実行 baseline に保ち、Kani は signature、PCM conversion、chunk/box boundary、scan progress、Range/timing arithmetic など小さい local proof の assurance pack に再構成する。whole-call symbolic proof は代替が揃うまで legacy inventory に残し、Required proof から外す。

| 評価軸 | 評価 |
| --- | --- |
| 保証範囲 | 高リスクの境界/算術/変換に形式的保証を集中できる。whole API no-panic は proptest primary で明示的に残る |
| 検出能力 | off-by-one、overflow、padding、scan 停滞、PCM sign/width、Range boundary、timing remainder に強い。multi-edit corruption や広い writer matrix は proptest に残る |
| 実行コスト | 目標は各 proof 10 分以内・4GiB 未満。小型化で 1500 秒 timeout の fixed floor を避けやすい |
| 再実行コスト | property 単位選択で 10〜20 分を目標にできる。Daily Full CI の sequential pack は 60 分以内を設計上限にする |
| CI 適合 | Daily Full CI 集約・非ブロッキングに適合する。PR 必須 blocking lane を作らない |
| 実装 prerequisite | parser の純粋算術/ walker / conversion を小さな責務へ切り出すか、True to the Code を保つ proof model が必要。固定長 sink は検証支援として有用 |
| 移行コスト | 中。proof と少量の責務整理が必要。製品契約や入出力形式は変えない |
| 残留リスク | helper/model と実装の接続条件を誤ると形式的保証が製品コードに届かない。whole API no-panic は未証明として残る |

### Option B: 現行 whole-call proof の戦術改良

runner 分割、unwind 調整、bounded input、lazy diagnostic、fmt/alloc stub、並列実行などで現行 21 proof を残しながら verdict を取りに行く。

| 評価軸 | 評価 |
| --- | --- |
| 保証範囲 | 成功すれば広い統合範囲を直接主張できる。ただし bounded かつ stub 条件付きであれば公開 API 全体 no-panic ではない |
| 検出能力 | 統合経路の interaction defect は拾える。原因局所性は低い |
| 実行コスト | 現行 20/21 が 1500 秒 timeout。支配因は instrumentation と allocation/parser branch であり、戦術改良だけで実用予算に入る確証はない |
| 再実行コスト | 高い。小変更でも whole-call proof の再計測が必要になる |
| CI 適合 | Daily 集約でも時間とメモリの変動が大きい。PR blocking には不適 |
| 実装 prerequisite | lazy diagnostic や runner 改善が必要。製品実装の診断設計に踏み込む |
| 移行コスト | 低〜中。既存 harness を残せるが、検証意味論の整理は必要 |
| 残留リスク | timeout が続く限り形式保証は増えない。fmt stub を広げると保証範囲を狭める |

### Option C: proptest primary + mutation/golden evidence 中心

Kani は `detect_format` 級の small pure proof に限定し、parser 安全性と round-trip は proptest、mutation detection、golden/regression で支える。

| 評価軸 | 評価 |
| --- | --- |
| 保証範囲 | 統計的 coverage は広いが、boundary arithmetic の形式的網羅はない |
| 検出能力 | corruption/round-trip/facts には強い。rare boundary の保証は seed/generator 依存 |
| 実行コスト | 最も低い。常時 lane を維持できる |
| 再実行コスト | 低い |
| CI 適合 | 最も適合する |
| 実装 prerequisite | 小さい。既存 test を維持・強化するだけでよい |
| 移行コスト | 低い |
| 残留リスク | Issue #274 が求める chunk boundary、scan progress、Range 計算の形式的保証を満たさない。formal verification assurance pack 優先のユーザー指定に反する |

## 旧新の保証範囲・コスト比較

新構成は未実装であり、以下の新規側数値は実測ではなく設計予算である。旧構成の数値は `evidence/al274/` の read-only 引用であり、canonical 1500 秒/proof と ablation 600 秒 cap を混同しない。

| 比較対象 | 旧/現行構成 | 推奨 target structure | 保証範囲の変化 | 再実行コストの変化 |
| --- | --- | --- | --- | --- |
| signature 判定 | `detect_format_signature_rules` は Pass。symex 約0.69秒。len 7/8/12 の代表境界のみ | len 0,7,8,11,12,13 と RIFF/ftyp 競合を small local proof で維持。proof 2分以内・4GiB未満 | 代表長だけの主張から boundary matrix へ拡張。prefix-only 性質の接続条件を明示 | 現行と同じく低コストを維持する設計 |
| WAV/container whole-call no-panic | 20件の大半が 1500秒 timeout。代表 peak は unsigned 13762MiB、range 10324MiB、MP4 writer 7150MiB。形式保証は未取得 | chunk/box boundary、scan progress、Range/timing arithmetic の local proof。各 proof 10分以内・4GiB未満を予算化。whole-call no-panic は Deferred | bounded whole API の未成証明を、未証明のまま小さい高リスク Property の Required proof に置き換える。局所 proof を全 API no-panic へ転用しない | 対象 Property だけを選択実行でき、10〜20分を目標にする。Daily sequential pack は60分以内を上限にする |
| writer round-trip | WAV/MP4/AVI の symbolic end-to-end は timeout。mp4 writer は trial 1200秒/約4.5GiB、avi writer は 1200秒/約3.9GiB でも未収束 | round-trip は proptest primary。PCM conversion、header/serialization、sample extraction を local proof または concrete matrix に分離 | 任意 symbolic end-to-end の主張は下げるが、数値変換・header・table arithmetic の説明責任を強める。製品契約は変更しない | 変更箇所に応じて小さい proof/proptest を選べる。全 end-to-end symbolic proof の常時再計測を避ける |
| mutation/truncation | mutation-only/truncation-only whole-parser proof は 900〜1200秒 trial でも timeout。複合入力は従来から proptest | walker boundary proof + proptest multi-edit/truncate coverage。whole-parser corruption proof は Deferred/統合 | corruption dimension を形式的に網羅する主張を縮小し、walker 境界を形式化、複合 corruption は Property Tested として明示 | walker/property 単位で再実行可能。proptest は現行 lane 内に留める |

この比較は「新構成の方が保証が常に広い」という意味ではない。旧構成が取得できていなかった保証を成功扱いせず、製品リスクの高い局所 Property に必要な保証を集中させ、残りを Property Tested/Deferred/未証明として明示する点が変更である。

[完全 cost matrix の設計](../../evidence/al274-kani-coverage-matrix/cost-matrix-design.md)では、
proof/group の観測値と Property/assurance pack の構成費用を区別する。
legacy と mutation は別集計とし、cache・lane・計測範囲が不明な値や timeout から完了費用を推定しない。

## 推奨案

**Option A を推奨する。** 理由は、現行 timeout の支配因が proof 面積である一方、製品リスクは boundary/scan/range/timing/PCM conversion に集中しているためである。小さい proof は失敗時の原因局所性が高く、固定長 sink や concrete matrix と組み合わせれば再実行コストも制御できる。`ruviform#806` で有効だったのは単なる harness 削減ではなく、local proof、exact gate、固定長 sink、proptest との union coverage を ledger で正直に管理した点である。AudioLens でも同じ原則を採用する。

Option B は完全には捨てない。lazy diagnostic や runner 改善は assurance pack の cost を下げる補助手段になり得る。ただし、現行 whole-call proof を Required proof の中心に据える案は採用しない。Option C は baseline として必要だが、形式的保証を増やす案ではない。

## formal verification assurance pack を優先する理由

assurance pack は「21 proof を全部通す」ことではなく、製品リスクごとに必要な保証種別を選び、Required proof を小さく Pass させる構成である。これにより、次の効果を期待する。

- timeout の whole-call proof を成功扱いしないまま、未証明領域を Property 単位で管理できる。
- boundary/scan/range の代表的 local proof を実用予算内に設計できる。
- proptest との overlap を保証の重複ではなく補完として記録できる。
- Daily Full CI で再実行可能な assurance pack に集約し、PR の lint/test hygiene を長時間 Kani で止めない。
- mutation detection evidence を、mutation を入れる位置と検出すべき oracle に対応付けられる。

## mutation detection evidence の設計

本 slice では新規 mutation を実行しない。後続実装 slice では、変更または新規追加する検証ごとに次を記録する。

| 検証 | 代表的 mutation | 期待する検出 |
| --- | --- | --- |
| WAV chunk boundary proof/test | `body_end` の off-by-one、padding の有無反転、size overflow | Err、拒否、または boundary assertion failure になる |
| WAV scan progress proof/test | offset を進めない、pad を二重に進める | progress/termination assertion failure または structural test failure になる |
| WAV Range proof/test | `end > total` を許す、`start*block_align` で wrap する | invalid range Err または arithmetic assertion failure になる |
| PCM conversion proof/test | sign extension、bit width、endian、clamp/round/cast を壊す | conversion equality/range oracle failure になる |
| MP4 box walker proof/test | size32/size64/size0 の limit を 1 byte ずらす | Err または scan/boundary assertion failure になる |
| AVI movi timing proof/test | remainder 処理、stream 別累積、dwStart offset を壊す | timing oracle failure になる |

mutation が検出されなかった場合は、mutation が不適切か、oracle が弱いか、対象 Property の保証が不足しているかを区別して ledger に記録する。mutation survival を test fail と同義にせず、検出不能理由を残す。

## RF 還元判定

候補はあるが、本 slice では新規 Issue 起票や既存 Issue 更新を行わない。`ruviform#1015` が PCM WAV backend、`cfg(kani)` 診断置換、共通検証支援の再評価を既に担当しており、重複 Issue を作るべきではない。AudioLens 側で共有価値がある候補は次の通りである。

- 固定長 `Write+Seek` sink / `KaniSink` の test-only 検証支援。
- RIFF chunk boundary walker と WAVEFORMATEX/PCM conversion の検証済み共通契約。
- diagnostic error payload を検証対象から分離する設計知見。`cfg(kani)` 置換ではなく lazy diagnostic/contract 型の再設計として評価する。

Cross-repo Issue の起票または更新が必要と判断した場合は、実施前に Coordinator へ確認する。本 slice は不要と判断し、確認も実施していない。

## ユーザーへ返す open decision

1. **pure helper への責務抽出をどこまで行うか。** True to the Code を最も強くするには実装から純粋算術/walker を切り出す。一方、製品コードの refactor を最小化するなら test-side model を作る。後者は接続条件が弱い。推奨は「小さい責務抽出を優先し、製品契約を変えない範囲で行う」である。
2. **lazy diagnostic を独立した製品改善として採用するか。** Kani を通すためだけに診断実装を変えるべきではない。診断コスト自体が製品上も問題なら別 Issue で採用し、proof では diagnostic 契約を明示する。
3. **固定長 sink/concrete matrix をどこまで使うか。** writer round-trip の symbolic end-to-end を維持するより、serialization/pcm conversion を symbolic local proof にし、integration は concrete matrix に寄せる案を推奨する。採用範囲は実装 slice で決める。
4. **実行予算の確定値。** 本書では各 local proof 10 分以内・4GiB 未満、選択実行 10〜20 分、Daily sequential pack 60 分以内を設計予算とする。実測後に厳しすぎる/緩すぎる場合は証跡付きで調整する。2026-11-30 の cost matrix では、`mp4_extract_sample_bytes_first_error_bounded_exact` が 3 entry/10 byte/最大 6 byte output で max RSS 3526920 KiB に達した cost cliff を記録した。4 entry 以上・任意長 Vec・multi-chunk・parser integration へ直接拡張しない。production `decode_pcm_bytes` の mid-sample/mid-frame validation と fixed small integer stream order/interleaving proof は本 slice で fixed stereo/two-frame boundary として実施し、その次は float conversion bit-exactness の solver cost 評価とする。
5. **現行 legacy proof の retire 条件。** 代替 Required proof が Pass し、proptest と未証明領域の対応表が更新された時点で廃止/統合する。それまでは registry から外さないか、外す場合も NotRun/Deferred を明示するかを決める。

## 後続 slice に残す作業

- WAV-CHUNK-003/WAV-SCAN-004 は PR #283、MP4-BOX-002/AVI-CHUNK-001 は PR #284、MP4-SCAN-003 bounded scan は PR #285、AVI-MOVI-003 tag identity は PR #286、AVI-MOVI-003 movi entry composition は PR #287、AVI-MOVI-003 movi scan collection は PR #288、AVI stream existence/kind classification は PR #289、AVI-STREAM-002 `strh` declaration field extraction/validation は PR #290、AVI-STREAM-002 video `strf` BITMAPINFOHEADER declaration field extraction/validation は PR #291、AVI-STREAM-002 audio `strf` WAVEFORMATEX declaration field extraction/validation は PR #292、container format signature detection は PR #293/#294、AVI-STREAM-002 `strf` capture presence/copy/ordering は PR #295で実装・実走済みである。残り Required local proof の実装と実走。
- AVI-MOVI-003 の unbounded iteration termination、N+1 件以上の entry 列、実 `Vec<MoviPacket>` accumulation、body slice/lifetime composition、nested movi/list walker 全体、longer stream table/dynamic `Vec`、declaration correspondence、packet body boundary と tag の完全合成、MP4-TABLE-005 の残り（`stts`/`ctts` time accumulation、multi-chunk end-to-end materialization、spc 3/4、sizes 3..4、3 件以上 sample、4 件以上 chunk、3 件以上 stsc entry、full integer table、parser integration）、MP4-PCM extraction/conversion の scalar subboundary 外、AVI-TIME-004（u128 除算・remainder・複数 stream/packet 累積）、AVI-PCM。
- runner 登録 schema、assurance pack、選択実行の Daily CI 集約の tactical redesign。2026-11-30 の coverage matrix slice では現行 registry と group の execution contract を `evidence/al274-kani-coverage-matrix/` に正規化したが、runner semantics・CI/Daily workflow は変更していない。
- lazy diagnostic の製品設計と実装（採用する場合）。
- 全体 mutation matrix。Property/cost matrix は `evidence/al274-kani-coverage-matrix/` で consolidated 済みだが、旧 whole-call timeout との同条件比較は不可能条件が残るため、欠測を推定しない equal-condition measurement は後続である。MP4/AVI boundary slice の mutation/cost 比較は `evidence/al274-mp4-avi-proof/` に限定証拠として記録済み。
- legacy whole-call proof の残り retire 判定、`evidence/al274-boundary/` への retired/superseded ledger schema 統合。
- Required 検証の Pass 化と未証明領域の最終管理。
- audio-lens#278 での文書責務分離と docs index 整備。

## 完了時の検証境界

元の設計/ledger slice では、ローカル検証を lease 内ファイルの markdown/JSON/照合に比例させ、`mise run fmt` と `mise exec -- prek run --all-files` を canonical hygiene とした。`check`/`lint`/`test`/`test-formal`/`test-formal-kani` はコード変更を伴わないため NotApplicable とした。後続 implementation slice では別途、対象クレートの `check`/`lint`/`test`/`test-formal` と選択 Kani assurance group を必須検証とする。MP4/AVI boundary slice の実行結果は `evidence/al274-mp4-avi-proof/verification.md`、MP4 scan slice の実行結果は `evidence/al274-mp4-scan-proof/verification.md`、AVI movi tag slice の実行結果は `evidence/al274-avi-movi-tag-proof/verification.md`、AVI movi scan collection slice の実行結果は `evidence/al274-avi-movi-scan-proof/verification.md`、AVI stream existence/kind classification slice の実行結果は `evidence/al274-avi-stream-kind-proof/verification.md`、AVI strh declaration slice の実行結果は `evidence/al274-avi-strh-declaration-proof/verification.md`、AVI video strf declaration slice の実行結果は `evidence/al274-avi-strf-declaration-proof2/verification.md`、AVI audio strf declaration slice の実行結果は `evidence/al274-avi-strf-audio-proof/verification.md`、format signature detection slice の実行結果は `evidence/al274-format-signature-proof/verification.md`、AVI strf capture slice の実行結果は `evidence/al274-avi-strf-capture-proof/verification.md`、MP4 PCM declaration/capability slice の実行結果は `evidence/al274-mp4-pcm-declaration-proof/verification.md`、MP4 table chunk-map slice の実行結果は `evidence/al274-mp4-table-chunk-map-proof/verification.md`、MP4 PCM extraction scalar slice の実行結果は `evidence/al274-mp4-pcm-extraction-proof/verification.md`、MP4 PCM stream-copy slice の実行結果は `evidence/al274-mp4-pcm-stream-copy-proof/verification.md`、MP4 PCM decode validation/ordering slice の実行結果は `evidence/al274-mp4-pcm-decode-proof/verification.md` に記録する。統合検証は merge 後の対象 SHA に対する CI 証拠で確認する。
