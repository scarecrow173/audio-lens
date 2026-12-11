---
id: "SPEC-fgr8er1ZTGCLj1pib4Kj8H"
type: "spec"
status: "proposed"
title: "Media Parser Property 起点の形式的検証境界: Kani / Property Test / Lean 検討範囲 (Issue #274)"
created: "2026-11-28"
updated: "2026-12-04"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
      - type: "doc"
        path: "docs/specs/formal-verification-boundary.md"
      - type: "doc"
        path: "docs/knowledge/formal-verification.md"
    modified:
      - type: "dir"
        path: "evidence/al274-boundary/"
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

# Media Parser Property 起点の形式的検証境界

本書は、WAV/MP4/AVI Media Parser の Property について、何を Kani で網羅的に証明し、何を proptest/Fuzzing/統合テストに委ね、どこに Lean 等のより強い手法を検討し、どこに形式的検証を適用しないかを定める。判定単位は API やファイルではなく Property と、その保証を構成する局所契約である。

本書は検証境界と粒度の正本である。`tools/run-formal-kani.mjs`、harness 実装、実行時間の履歴は実装・証跡側の記録であり、それらが変わっても本書の保証範囲を自動的に拡張しない。`docs/specs/formal-verification.md` は audio-lens#278 で Verification Specification(検証仕様書)として再構成され、検証対象・Property Catalog・対象別の設計要約・保証網羅・実行予算・証跡参照を持つ。Property ごとの詳細な旧来仕様の保持先は coverage matrix の `harnesses` 行へ移り、本書は実行境界の分類を正本化し続ける。現在の registry/evidence 照合結果は `evidence/al274-kani-coverage-matrix/` に固定し、両者が矛盾する場合は次の sync commit で修正する。

## 用語と判定軸

- **Requirement state**: Required / Deferred / NotApplicable は保証として必要かどうかの軸である。
- **verdict**: Pass / Fail / NotRun / Unsupported は実行済み検証の結果の軸である。Timeout、Kani 環境不足、exit 0、CI green を Proof Pass とみなさない。
- **Bounded Exhaustive local guarantee**: 宣言した入力領域と Bound 内では、production pure helper または production decision step の性質を網羅的に検査した保証である。公開 API 全体の任意長入力に対する no-panic 証明ではない。
- **Property Tested**: proptest による sampled assurance である。Kani の exhaustive assurance と同一視しない。
- **legacy whole-call proof**: `decode_*` や writer output decode を直接 symbolic に呼ぶ proof。実用予算内で verdict を返さない場合は Required assurance として扱わない。

## 境界の判定基準

Property は次の順で分類する。

1. **Kani local proof に置く**: 入力がビットベクトル・固定長列・小さい有限状態列で表現でき、I/O、allocation、diagnostic 文字列、外部ライブラリを含まない。純粋算術、境界計算、exact complement、分類、短い走査の進行性が対象である。
2. **proptest/Fuzzing/統合テストに委ねる**: 入力空間が広く、round-trip、破損、partial ingest、実ファイル構造との相互作用、statistical robustness が主目的である。探索の広さと回帰防止を重視する。
3. **Lean 等のより強い手法を検討する**: 任意長・任意回数の算術的性質で、bounded model checking の展開 bound を取り除いても証明したい場合。現時点では導入可否は open decision とし、実装依存・証明工学コスト・CI コストを後続で評価する。
4. **形式的検証を適用しない**: 製品契約として未定義、他レイヤの責務、観測不能な内部実装詳細、またはコストに対し検出価値が低い範囲。残留リスクとして明示する。

Kani local proof は「pass した local 契約」を証明するだけであり、それを公開 API 全体 no-panic や parse correctness 全体へ転用しない。公開 API の保証は、unit/integration/proptest と明示された未証明領域の管理で構成する。

## 共通の実行予算と支配要因

Required local proof の予算目標は、1 proof あたり 10 分以内・peak memory 4 GiB 未満、WAV/MP4/AVI sequential assurance pack で 60 分以内、関連変更に対する property 単位の選択実行で 10〜20 分以内である。現行 main 統合済みの local proof evidence は多くが数秒〜40 秒、peak RSS は概ね 256〜823 MiBである。

支配要因は次である。

- 非線形乗算、除算、広い u64 状態を組み合わせた bitvector solving。
- `Vec`/slice allocation、panic machinery、diagnostic formatting、`std::fmt::format` 展開。
- API 全体を通す長い制御フローと、symbolic byte 列の全経路探索。
- 無制限または大きな反復。small scan model の 3 要素を超える列、深い nested box/LIST 構造。

Kani 実行は local exhaustive assurance を返せる場合に限定する。timeout した proof は Fail ではないが Pass でもなく、NotRun として扱う。

## Kani で網羅的に証明する範囲

### 対象となる性質

Kani local proof の第一候補は次の性質である。

- offset/size/padding/end の checked arithmetic、region containment、exact complement。
- scan step の strict progress、残余量の単調減少、terminal exact end、trailing byte 判定。
- signature/FOURCC/kind/classification の全ビット列に対する exact complement。
- 固定長 header prefix の byte offset extraction。
- 独立 oracle と比較できる算術。例えば widened integer oracle による overflow 判定。
- 小さい有限列における collect/skip/stop、ordering、first error stop。

### 現行 assurance pack の成立状況

現行 registry は 138 canonical harness、119 local proof、19 legacy inventory、spike excluded 12 件である(matrix 2026-12-10 生成の照合値)。直近の変更は MP4-PCM-EXTRACT-007 C6 bounded-length tail-window first PCM selection の frontier 拡張（prefix 長 0..=24）である。local proof の Pass は各境界の実行証跡で判断する。legacy の `detect_format_signature_rules` のみ small legacy Pass、残りは timeout/NotRun evidence である。30 Property の coverage matrix は正規 proptest 14 件と deterministic regression 23 件を分けて数える。controlled pack の最新実測は SHA `3d117baf` の 106 member lane `controlled-assurance-pack-2026-12-09T19-34-42-250Z` で、106/106 Pass、lane wall time 3119.432 s、observed attempt elapsed 3117.062 s、max observed proof RSS 4215860 KiB。その後追加された 13 member を含む現行 119 member pack の controlled 再測定は NotRun であり、selective lane の実測を合算しない。過去の 85 member 測定とは集合と cache/lane 条件が違い、wall time の速度比には使わない。

2026-12-10 時点の照合正本は `evidence/al274-kani-coverage-matrix/coverage-matrix.json` / `coverage-matrix.md` / `cost-comparison.md` である。matrix は各 harness の Property ID、production subject、requirement state、verdict、assurance kind、input/state domain、bound、assume/stub、boundary split、接続条件、未証明 scope、mutation evidence、rerun group、evidence path、cost comparability を保持し、`validate-matrix.mjs` が runner registry・group・spike exclusion・proptest inventory・evidence path existence を fail-closed で照合する。

| Property / 代表 proof | 証明範囲 | 現行 verdict | 明示された残り |
| --- | --- | --- | --- |
| WAV-SIG-001 / `format_signature_detection_bounded_exact` | len と固定 12 byte prefix、RIFF precedence、non-fallback、public shell matrix | Pass | signature は decode capability を意味しない |
| WAV-RIFF-002 / `wav_riff_size_file_len_exact` | full u32 RIFF size/full u64 file length、minimum header length、checked subtraction、valid/invalid exact complement | Pass | signature/read/seek、chunk scan、fmt/data/PCM、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| WAV-CHUNK-003 / `wav_chunk_boundary_step_exact` | chunk size/pad/end、region containment、progress | Pass | 大きな chunk 数、未知 chunk semantic、I/O、allocation |
| WAV-SCAN-004 / `wav_chunk_scan_progress_bounded_exact` | 3 valid chunk までの small scan model、strict progress/terminal/trailing | Pass | 4 valid chunk 以上、無制限 scan termination |
| WAV-PCM-LAYOUT-006 / `wav_pcm_layout_validation_exact` | full scalar format tag/bits/channels/sample_rate/byte_rate/block_align domain での supported matrix、非零 gate、block_align/byte_rate exact complement。u32 narrowing なしの byte_rate product 判定 | Pass | data length/frame alignment、PCM conversion、Vec decode、chunk scan、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| WAV-PCM-CONV-007 integer conversion subboundary / `wav_pcm_integer_sample_width8/16/24/32_exact` | u8 unsigned offset binary と s16/s24/s32 little-endian signed integer conversion。fixed byte width ごとの全 bit pattern を独立 oracle と exact `f64` equality で照合 | local proof は Pass、Property 全体は NotRun | writer encode clamp/round/cast、data length/frame alignment、frame interleaving、sample loop ordering、Vec decode、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| WAV-PCM-CONV-007 float conversion subboundary / `wav_pcm_float32_sample_exact`, `wav_pcm_float64_sample_exact` | f32/f64 fixed byte storage の全 bit pattern。f64 は NaN payload を含む wire bit exactness、f32 は非 NaN の widened bit exactnessと NaN classification。f32 NaN payload/sign は Rust semantics 上 exactness を主張しない | local proof は Pass、Property 全体は NotRun | f32 NaN payload/sign の exact bit 保存、writer encode clamp/round/cast、data length/frame alignment、frame interleaving、sample loop ordering、Vec decode、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| WAV-PCM-CONV-007 writer integer encode scalar subboundary / `wav-writer-integer-encode` | S16/S24/S32 別に native-scale `f64` 全 bit pattern を assume なしで照合。半整数の丸め、幅別飽和、NaN-to-zero、±Inf/±0/subnormal、little-endian byte 列が exact | 3 local proof は Pass、Property 全体は NotRun | float writer encode、WAV-WRITER-009、frame interleaving、Vec/sample loop、round-trip 全体、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| WAV-PCM-CONV-007 writer float encode scalar subboundary / `wav-writer-float-encode` | Float32 / Float64 別に native-scale `f64` の全 bit pattern を assume なしで照合。Float64 は局所ワイヤ同一性、Float32 は非 NaN の ties-to-even・overflow・subnormal・符号付きゼロの正確な出力と NaN 分類 | 2 local proof は Pass、Property 全体は NotRun | Float32 NaN の符号・ペイロード・quiet bit、writer 全体の NaN ビット保存、WAV-WRITER-009、frame interleaving、Vec/sample loop、round-trip 合成、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| WAV-RANGE-008 / `wav_range_plan_valid_ranges_exact`, `wav_range_plan_invalid_ranges_error` | constructor-admitted layout の valid/invalid exact complement、frame/byte extent | Pass | I/O、allocation、PCM decode、diagnostic formatting |
| MP4-SIG-001 / `format_signature_detection_bounded_exact` | `ftyp` offset/size/version の exact detection | Pass | free/mdat 先頭 MP4、decode capability |
| MP4-BOX-002 / `mp4_box_header_step_exact` | size32/size64/size0、minimum size、overflow、limit、progress | Pass | box semantic、sample table、PCM |
| MP4-SCAN-003 / `mp4_box_scan_progress_bounded_exact` | 3 valid box までの scan model | Pass | 4 valid box 以上、深い nesting、box semantic |
| MP4-TABLE-005 / stsc expansion/time accumulation/chunk-map materialization proof family | 既存の chunk 0..3・stsc entry 0..2・spc 1/2 proofに加え、4 run entry の stts/ctts/PTS finite shape、3 stsc entry・4 chunk、spc/sizes len `(3,3),(3,4),(4,3),(4,4)`、5 sample の multi-chunk end-to-end fixed shapeを証明する。append seam は full scalar overflow exact complement、end-to-end composition seamは u8 bounded scalarで順序/offset合成を証明する。parser integrationは実 `decode_mp4` deterministic oracleで接続を観測する | finite-shape local proof を含む current fresh verdict は Pass、Property 全体は bounded connection assembly の宣言範囲で Pass | 任意長/full integer table、stsc first/spc全組合せ、spc 5+、sizes len 5+、5+ sample/chunk/entry、parser integration whole-call symbolic proof、PCM extraction/conversion |
| MP4-PCM-DECL-006 / `mp4_pcm_declaration_classification_exact`, `mp4_pcm_capability_width_exact` | fixed scalar sound-entry declaration domain での PCM classification、ISO pcmC、lpcm flags/defaults、unknown complement、zero channel/rate capability gate、sample-width matrix | Pass | parser integration、sample table、PCM extraction/conversion、payload semantics、diagnostics、I/O、allocation |
| MP4-PCM-EXTRACT-007 scalar/stream-copy/decode-validation-ordering subboundary / `mp4_sample_byte_range_exact`, `mp4_pcm_integer_sample_width8/16/24/32_exact`, `mp4_extract_sample_bytes_copy_order_bounded_exact`, `mp4_extract_sample_bytes_first_error_bounded_exact`, `mp4_decode_pcm_validation_bounded_exact`, `mp4_decode_pcm_integer_stream_order_width8/16/24/32_bounded_exact` | scalar byte range/integer conversion、3 entry stream-copy に加え、production `decode_pcm_bytes` validation seam の supported width/mid-sample/mid-frame exact complement と fixed stereo/two-frame integer stream の ordering/interleaving | local proof は Pass、Property 全体は NotRun | 4 entry 以上・任意長/大容量 stream、mono/3+ channel、1/3+ frame、multi-chunk end-to-end materialization、float32/float64 conversion、parser integration、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 float scalar conversion / `mp4-pcm-float-conversion` | 幅ごとの全 wire bits × 全 `bool` endian。f64 は NaN を含む wire bit 同一性、f32 は非 NaN の widened bit 同一性と NaN 分類 | 2 local proof は Pass、Property 全体は NotRun | f32 NaN sign/payload/quiet bit、float frame/interleaving、任意長 Vec/stream、multi-chunk、parser integration、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C4/C5 float stream ordering / `mp4-pcm-decode` | production `decode_pcm_bytes` の fixed stereo/two-frame、幅別 16/32 byte × 両 endian、有限 alphabet の全組合せ。型ラベル、4 sample、各位置で非 NaN の bit 同一性または NaN 分類 | [2 local proof は Pass](../../evidence/al274-mp4-pcm-float-order-proof/verification.md)、Property 全体は NotRun | alphabet 外の stream、NaN 同士の区別、別の channel/frame 数、任意長 Vec/stream、multi-chunk、C1/C2 任意長接続、parser integration whole-call symbolic proof、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 fixed 2-entry first PCM selection / `mp4_first_pcm_selection_len2_bounded_exact` | 固定 2 entry の full scalar declaration domainで first-match/skip-first/no-match complementと unsupported capability non-skipを証明。parser oracleは実 `decode_mp4` の multi-description/track fallback、最初の `Ok` 固定、secondary/missing/incomplete table 分類を観測する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-proof/verification.md)、Property 全体は NotRun | 長さ 5 以降の scan、任意長 Vec、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 fixed 3-entry first PCM selection / `mp4_first_pcm_selection_len3_bounded_exact` | 固定 3 entry の full scalar declaration domainで first-match/skip-first/skip-first-two/no-match complementを証明。parser oracleは実 `decode_mp4` の description-index 3 payload選択と最初の decoded track固定を観測する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-len3/verification.md)、Property 全体は NotRun | 長さ 5 以降の scan、任意長 Vec、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length first PCM selection / `mp4_first_pcm_selection_bounded_len_exact` | 固定 4 entry の full scalar declaration domain の任意 prefix（長さ 0..=4、symbolic length の exact reparameterization）で first-match/skip-first/no-match complementを位置条件として独立 oracle と照合。len2/len3 proof では検出できない先頭 3 entry への scan 制限 mutationを長さ 4 prefix で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len/verification.md)、Property 全体は NotRun | 長さ 5 以降の scan、任意長 Vec、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-6 first PCM selection / `mp4_first_pcm_selection_bounded_len6_exact` | 固定 6 entry の full scalar declaration domain の任意 prefix（長さ 0..=6、symbolic length の exact reparameterization）で first-match/skip-first/no-match complementを位置条件として独立 oracle と照合。bounded-length proof の prefix 0..=4 では検出できない先頭 5 entry への scan 制限 mutationを長さ 6 prefix で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len6/verification.md)、Property 全体は NotRun | 長さ 7 以降の scan、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-8 first PCM selection / `mp4_first_pcm_selection_bounded_len8_exact` | 固定 8 entry の full scalar declaration domain の任意 prefix（長さ 0..=8、symbolic length の exact reparameterization）で first-match/skip-first/no-match complementを位置条件として独立 oracle と照合。bounded-length-6 proof の prefix 0..=6 では検出できない先頭 7 entry への scan 制限 mutationを長さ 8 prefix で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len8/verification.md)、Property 全体は NotRun | 長さ 9 以降の scan、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-12 tail-window first PCM selection / `mp4_first_pcm_selection_bounded_len12_tail_exact` | 固定 12 entry 配列（positions 0..=7 は concrete 非 PCM filler、positions 8..=11 は full scalar declaration domain）の prefix 長 9..=12（`9 + u8 % 4` の exact reparameterization）で first-match/no-match complementを位置条件として独立 oracle と照合。scan 出力は first PCM position までの entry のみの関数であり、prefix 長 0..=8 と positions 0..=7 の witness は bounded-length-8 proof が所有する。bounded-length-8 proof との union で固定 12 entry 配列の任意 prefix（長さ 0..=12）の全振る舞いを覆う Input Domain 分割（memory cost が iteration 数 × len case 数に支配される実測に基づく len 分割）。bounded-length-8 proof では検出できない先頭 8 entry への scan 制限 mutationを len 9..=12 prefix の positions 8..=11 で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len12/verification.md)、Property 全体は NotRun | 長さ 13 以降の scan、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-16 tail-window first PCM selection / `mp4_first_pcm_selection_bounded_len16_tail_exact` | 固定 16 entry 配列（positions 0..=11 は concrete 非 PCM filler、positions 12..=15 は full scalar declaration domain）の prefix 長 13..=16（`13 + u8 % 4` の exact reparameterization）で first-match/no-match complementを位置条件として独立 oracle と照合。scan 出力は first PCM position までの entry のみの関数であり、prefix 長 0..=12 と first-match positions 0..=11 の witness は bounded-length-8 / bounded-length-12 tail-window proof が所有する。3 proof の union で固定 16 entry 配列の任意 prefix（長さ 0..=16）の全振る舞いを覆う Input Domain 分割（memory cost が iteration 数 × len case 数に支配される実測に基づく len 分割）。既存 proof では検出できない先頭 12 entry への scan 制限 mutationを len 13..=16 prefix の positions 12..=15 で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len16/verification.md)、Property 全体は NotRun | 長さ 17 以降の scan、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-18 tail-window first PCM selection / `mp4_first_pcm_selection_bounded_len18_tail_exact` | 固定 18 entry 配列（positions 0..=15 は concrete 非 PCM filler、positions 16..=17 は full scalar declaration domain）の prefix 長 17..=18（`17 + u8 % 2` の exact reparameterization）で first-match/no-match complementを位置条件として独立 oracle と照合。scan 出力は first PCM position までの entry のみの関数であり、prefix 長 0..=16 と first-match positions 0..=15 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window proof が所有する。proof 群の union で固定 18 entry 配列の任意 prefix（長さ 0..=18）の全振る舞いを覆う Input Domain 分割。len16-tail proof の peak RSS が 4 GiB 予算の約 94% だったため、len 17..=20 を 1 proof にせず symbolic position window を 2 分割した。bounded-length-16 tail-window proof では検出できない先頭 16 entry への scan 制限 mutationを len 17..=18 prefix の positions 16..=17 で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len20/verification.md)、Property 全体は NotRun | 長さ 19 以降の scan（bounded-length-19/20 tail-window proof が len 19/20 を担当）、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-19 tail-window first PCM selection / `mp4_first_pcm_selection_bounded_len19_tail_exact` | 固定 19 entry 配列（positions 0..=17 は concrete 非 PCM filler、position 18 は full scalar declaration domain）の prefix 長 19（singleton domain）で first-match/no-match complementを位置条件として独立 oracle と照合。scan 出力は first PCM position までの entry のみの関数であり、prefix 長 0..=18 と first-match positions 0..=17 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window proof が所有する。len 20 で first-match position 18 の入力は scan が position 18 で止まるため本 proof の len 19 witness と同じ出力を与える。proof 群の union で固定 19 entry 配列の任意 prefix（長さ 0..=19）の全振る舞いを覆う Input Domain 分割。len16-tail proof の peak RSS が 4 GiB 予算の約 94%、初回 len19..=20 統合 1 proof が 4436856 KiB で予算超過だったため、len19/len20 を singleton len × symbolic position 1 へ分割した。bounded-length-16 tail-window proof では検出できない先頭 16 entry への scan 制限 mutationを len 19 prefix の position 18 で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len20/verification.md)、Property 全体は NotRun | 長さ 20 以降の scan（bounded-length-20 tail-window proof が len 20 を担当）、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-20 tail-window first PCM selection / `mp4_first_pcm_selection_bounded_len20_tail_exact` | 固定 20 entry 配列（positions 0..=18 は concrete 非 PCM filler、position 19 は full scalar declaration domain）の prefix 長 20（singleton domain）で first-match/no-match complementを位置条件として独立 oracle と照合。scan 出力は first PCM position までの entry のみの関数であり、prefix 長 0..=19 と first-match positions 0..=18 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window proof が所有する（len 20 で first-match position 18 は scan が position 18 で止まるため bounded-length-19 proof の witness と一致）。proof 群の union で固定 20 entry 配列の任意 prefix（長さ 0..=20）の全振る舞いを覆う Input Domain 分割。bounded-length-16 tail-window proof では検出できない先頭 16 entry への scan 制限 mutationを len 20 prefix の position 19 で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len20/verification.md)、Property 全体は NotRun | 長さ 21 以降の scan（bounded-length-21/22/23/24 tail-window proof が len 21..=24 を担当。長さ 25 以降は未証明）、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-21 tail-window first PCM selection / `mp4_first_pcm_selection_bounded_len21_tail_exact` | 固定 21 entry 配列（positions 0..=19 は concrete 非 PCM filler、position 20 は full scalar declaration domain）の prefix 長 21（singleton domain）で first-match/no-match complementを位置条件として独立 oracle と照合。scan 出力は first PCM position までの entry のみの関数であり、prefix 長 0..=20 と first-match positions 0..=19 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window proof が所有する（len 21 で first-match position 19 は scan が position 19 で止まるため bounded-length-20 proof の witness と一致）。proof 群の union で固定 21 entry 配列の任意 prefix（長さ 0..=21）の全振る舞いを覆う Input Domain 分割。bounded-length-20 tail-window proof では検出できない先頭 20 entry への scan 制限 mutationを len 21 prefix の position 20 で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len24/verification.md)、Property 全体は NotRun | 長さ 22 以降の scan（bounded-length-22/23/24 tail-window proof が len 22..=24 を担当。長さ 25 以降は未証明）、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-22 tail-window first PCM selection / `mp4_first_pcm_selection_bounded_len22_tail_exact` | 固定 22 entry 配列（positions 0..=20 は concrete 非 PCM filler、position 21 は full scalar declaration domain）の prefix 長 22（singleton domain）で first-match/no-match complementを位置条件として独立 oracle と照合。scan 出力は first PCM position までの entry のみの関数であり、prefix 長 0..=21 と first-match positions 0..=20 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window proof が所有する（len 22 で first-match position 20 は scan が position 20 で止まるため bounded-length-21 proof の witness と一致）。proof 群の union で固定 22 entry 配列の任意 prefix（長さ 0..=22）の全振る舞いを覆う Input Domain 分割。bounded-length-20 tail-window proof では検出できない先頭 20 entry への scan 制限 mutationを len 22 prefix の position 21 で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len24/verification.md)、Property 全体は NotRun | 長さ 23 以降の scan（bounded-length-23/24 tail-window proof が len 23..=24 を担当。長さ 25 以降は未証明）、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-23 tail-window first PCM selection / `mp4_first_pcm_selection_bounded_len23_tail_exact` | 固定 23 entry 配列（positions 0..=21 は concrete 非 PCM filler、position 22 は full scalar declaration domain）の prefix 長 23（singleton domain）で first-match/no-match complementを位置条件として独立 oracle と照合。scan 出力は first PCM position までの entry のみの関数であり、prefix 長 0..=22 と first-match positions 0..=21 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window proof が所有する（len 23 で first-match position 21 は scan が position 21 で止まるため bounded-length-22 proof の witness と一致）。proof 群の union で固定 23 entry 配列の任意 prefix（長さ 0..=23）の全振る舞いを覆う Input Domain 分割。bounded-length-20 tail-window proof では検出できない先頭 20 entry への scan 制限 mutationを len 23 prefix の position 22 で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len24/verification.md)、Property 全体は NotRun | 長さ 24 以降の scan（bounded-length-24 tail-window proof が len 24 を担当。長さ 25 以降は未証明）、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C6 bounded-length-24 tail-window first PCM selection / `mp4_first_pcm_selection_bounded_len24_tail_exact` | 固定 24 entry 配列（positions 0..=22 は concrete 非 PCM filler、position 23 は full scalar declaration domain）の prefix 長 24（singleton domain）で first-match/no-match complementを位置条件として独立 oracle と照合。scan 出力は first PCM position までの entry のみの関数であり、prefix 長 0..=23 と first-match positions 0..=22 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window proof が所有する（len 24 で first-match position 22 は scan が position 22 で止まるため bounded-length-23 proof の witness と一致）。proof 群の union で固定 24 entry 配列の任意 prefix（長さ 0..=24）の全振る舞いを覆う Input Domain 分割。bounded-length-20 tail-window proof では検出できない先頭 20 entry への scan 制限 mutationを len 24 prefix の position 23 で検出する | [1 local proof は Pass](../../evidence/al274-mp4-pcm-first-selection-bounded-len24/verification.md)、Property 全体は NotRun | 長さ 25 以降の scan、任意長 Vec/動的 Vec 表現、parser integration whole-call symbolic proof、sample table/payload conversion、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C1/C2/C5 prefix-transition connection / `mp4-pcm-connection` | production `append_chunk_samples`・`append_mp4_sample_bytes`・`append_decoded_pcm_sample` の 1 step/prefix transition。C1 は full scalar offset/size/sd を持つ 1 chunk/2 sample step、C2 は filter/range/copy/error precedence と prefix 非破壊、C5 は integer width16 3ch×2frame・float width32 2ch×2frame の全座標で wire window `sample_index * width`・output index・prefix 保持を証明。任意長は documented induction、4+ entries/multi-chunk/3ch/float stream は parser oracle で補完する | [4 local proof は Pass](../../evidence/al274-mp4-pcm-connection-proof/verification.md)、Property 全体は NotRun | 任意長 invariant の machine-checked theorem、4+ entries/任意 byte alphabet/大容量 stream の Kani exhaustive proof、長さ 25 以降の description scan、multi-chunk whole-table materialization、parser integration whole-call symbolic proof、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C1 append finite-prefix production refinement / `mp4-c1-production-seam` | production `append_chunk_samples` を直接呼び、既処理 2 tuple prefix、spc=2、残り sizes len=2/1、full u64 chunk base、full u32 size/sd で accept/reject、prefix 保存、sample offset `chunk_base + consumed`、partial push、idx 進行/非進行を独立 oracle と照合 | [1 local proof は Pass](../../evidence/al274-mp4-c1-production-seam/verification.md)、C1 arbitrary-length production connection は Required / NotRun、Property 全体は NotRun | 任意 prefix length、spc!=2、3+ remaining sizes、任意長 chunk loop composition、任意長 size exhaustion、capacity/usize/allocation、SMT artifact と Rust oracle の cross-language machine proof、parser integration whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C1 two-chunk append composition / `mp4-c1-chunk-loop` | production `append_chunk_samples` を proof-local shell で 2 回 `?` 合成し、empty prefix/idx=0、exact sizes len=2、spc 1+1、full u32 size/full u64 chunk base で cross-chunk `idx`/prefix carry、tuple ordering/content、overflow を含む first-error stop、accept 時 exact consumption を独立 oracle と照合。sd は固定 distinct nonzero representative | [1 local proof は Pass](../../evidence/al274-mp4-c1-chunk-loop/verification.md)、C1 arbitrary-length production connection は Required / NotRun、Property 全体は NotRun | production `build_chunk_map` loop 全体、3+ chunk、spc!=1、nonempty prefix、missing/trailing size exhaustion、full symbolic sd、capacity/usize/allocation、SMT artifact と Rust oracle の cross-language machine proof、parser integration whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C1 size-exhaustion / first-error ordering / `mp4-c1-size-exhaustion` | production `append_chunk_samples` を proof-local shell で 2 回 `?` 合成し、empty prefix/idx=0、exact sizes len=1、spc 1+1、full u32 size/full u64 chunk base で第2 chunk missing size、overflow 時の idx 非進行、caller first-error stop、tuple 非追加を独立 oracle と照合。sd は固定 distinct nonzero representative | [1 local proof は Pass](../../evidence/al274-mp4-c1-size-exhaustion/verification.md)、C1 arbitrary-length production connection は Required / NotRun、Property 全体は NotRun | 第1 chunk missing、trailing size exhaustion、production `build_chunk_map` loop 全体、3+ chunk、spc!=1、nonempty prefix、sizes len 0/2+、full symbolic sd、capacity/usize/allocation、SMT artifact と Rust oracle の cross-language machine proof、parser integration whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C1 caller-loop finite witnesses / `mp4-c1-caller-loop` | production `build_chunk_map` を直接呼び、first-error witness では第1 chunk overflow 後の `?` stop と map non-return、trailing witness では append 成功後の `idx != sizes.len()` rejection と map non-returnを検査。input は small/extremal finite witness に限定し、stsc は固定 valid shape、sd は固定 distinct nonzero representative | [2 local proof は Pass](../../evidence/al274-mp4-c1-caller-loop/verification.md)、C1 arbitrary-length production connection は Required / NotRun、Property 全体は NotRun | accepted ordered concatenation/index correspondence の独立 seam、production caller loop 全体、任意長 chunk/stsc/sizes、full scalar domain、B2b/B2c、arbitrary trailing、capacity/usize/allocation、cross-language machine proof、parser integration whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C1 caller accepted ordered concatenation / `mp4-c1-caller-success` | production `build_chunk_map` を直接呼び、fixed valid stsc `(1,2,1),(2,1,2)`、sizes len=3、2 chunk、`u8` 由来 size/base で accepted tuple列が independent finite oracleの ordered concatenation/index correspondence/exact consumptionと一致することを検査。sd は固定 distinct nonzero representative | [1 local proof は Pass](../../evidence/al274-mp4-c1-caller-success/verification.md)、C1 arbitrary-length production connection は Required / NotRun、Property 全体は NotRun | production caller loop 全体、任意長 chunk/stsc/sizes、3+ chunk、他の spc/stsc shape、full scalar domain、error/accept complement の任意順序合成、capacity/usize/allocation、cross-language machine proof、parser integration whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C1 arbitrary-prefix unit append transition / `mp4-c1-arbitrary-caller` | production `append_chunk_samples` を直接呼び、Kani allocation model 上の任意長・任意内容 prefix、任意 idx/size/scalar で spc=1 transition、missing/exact complement、overflow partial push、idx 非対称、prefix 保存を検査。cvc5 unit-chunk induction artifact は補助証拠 | [1 local proof は Pass](../../evidence/al274-mp4-c1-arbitrary-caller/verification.md)、C1 arbitrary-length production connection 全体と Property 全体は Required / NotRun | spc!=1、stsc expansion、production caller loop 全体、missing/trailing/error-accept arbitrary composition、`2^40` 超 object、allocation/reallocation、cross-language machine proof、parser integration whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C1 spc=1 caller-loop result induction model | independent cvc5 artifact が任意 finite zipped unit-chunk input について accepted/error exact complement、missing size/end overflow/trailing rejection、ordered concatenation/index correspondence、exact consumption を structural induction で検査。production caller loop/Vec/idx mutation への direct refinement は含めない | [model artifact は Pass](../../evidence/al274-mp4-c1-caller-loop-induction/verification.md)、production arbitrary-length caller-loop connection と Property 全体は Required / NotRun | production `build_chunk_map` outer loop/Vec growth/idx mutation の direct refinement、spc!=1、stsc expansion、allocation/usize/object layout、cross-language machine proof、parser integration whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C1 production caller adapter refinement / `mp4-c1-caller-adapter` | production `append_chunk_map_entry` / `finish_chunk_map` を直接呼び、spc=1 の 1 append transition を任意長・任意内容 prefix/full scalar で照合し、production outer-loop seam の非零代表 index pairing、direct first-error Result・accepted/trailing/empty finish を representative finite witnessで照合。`build_chunk_map` は mutable samples/idx state を outer loopで更新し、最初の error で short-circuit する | [2 local proof は Pass](../../evidence/al274-mp4-finite-shape-cost/verification.md)、C1 arbitrary-length production connection 全体と Property 全体は Required / NotRun | arbitrary prefix と index pairing の合成、production outer loop 全体の任意長合成、spc!=1、stsc expansion、direct loop frame contract、allocation/reallocation、`2^40` 超 object、cross-language machine proof、parser integration whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic |
| MP4-PCM-EXTRACT-007 C1 spc=2 outer-loop seam composition / `mp4-c1-spc2-outer-seam` | production `append_chunk_map_entry`・`append_chunk_samples`・`finish_chunk_map` を直接呼び、already-expanded `per_chunk` len4 fixed・positions 0..3 finite case split・target `spc=2`・decoy `spc=1` distinct scalar・sizes len2 exact/full u32・target base full u64・empty samples/idx initial stateで、same-index pairing、accepted 2 tuple ordered concatenation/cursor arithmetic/exact consumption、overflow accepted/rejected exact complement を照合 | [4 local proof は Pass](../../evidence/al274-mp4-finite-shape-cost/verification.md)、C1 arbitrary-length production connection 全体と Property 全体は Required / NotRun | arbitrary prefix composition、production outer loop 全体、Vec frame/allocation、arbitrary spc/spc>=3、missing/trailing synthesis、stsc expansion、sentinel conversion、cross-language machine proof、parser integration whole-call symbolic proof、diagnostics、I/O、公開 API 全体 no-panic |
| AVI-CHUNK-001 / `avi_chunk_step_exact` | RIFF chunk boundary/padding/progress | Pass | nested LIST/OpenDML/idx1 semantic |
| AVI-MOVI-003 / tag/entry/scan collection proof | decimal stream prefix、LIST/rec 判定、3 entry collect/skip/stop | local proof は Pass、Property 全体は NotRun | body boundary/lifetime composition、4件以上、実 Vec accumulation、無制限 iteration |
| AVI-STREAM-002 / kind/strh/strf/capture/presence proof | stream kind、strh/strf fixed header extraction、capture ordering、strh presence | local proof は Pass、Property 全体は NotRun | 任意長 nested walker、複数 strl、完全な declaration correspondence |
| AVI-TIME-004 / `avi_stream_start_tick_exact`、`avi_tick_advance_sampled_exact`、`avi_tick_advance_unsampled_exact`、`avi_stream_clock_initial_exact`、`avi_stream_clock_step_sampled_exact`、`avi_stream_clock_step_unsampled_exact` | 全 u32 start/scale 入力対の start tick と overflow exactness。全 u32 scale/sample-size/payload length と caller 事前条件を満たす remainder に対する 1 packet の商・剰余 exactness、remainder carry、i64 受理/拒否 complement(dwSampleSize != 0)と scale 固定 advance(dwSampleSize == 0)。初期 state の remainder 0、返却 pre-tick、post-state `checked_add`、remainder 受け渡しを含む 1 packet state composition | local proof は Pass、Property 全体は NotRun | 複数 packet の accumulation invariant、任意長 packet 列の termination/overflow invariant、stream separation/interleaving、PCM/parser integration |
| AVI-PCM-005 / audio strf declaration、wb concatenation、PCM integration | fixed WAVEFORMATEX header、3 packet/0..2 byte の first-audio wb copy、mono 1 sample の接続、Float32 の固定 stereo 2 frame と最初の左 channel の全 NaN、固定異常入力の優先順位 | 各局所 proof の結果は matrix を参照、Property 全体は NotRun | float 全域・任意 frame/channel/format/error combination は NotRun。任意長 copy、一般の dynamic Vec、parser 全体の symbolic proof は Deferred |

WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 は、下記の処理境界の適用により Required/NotRun とする。MP4-PCM-EXTRACT-007、AVI-MOVI-003、AVI-STREAM-002、AVI-TIME-004、AVI-PCM-005 は Property overall NotRun を維持する。MP4-TABLE-005 は finite-shape local proof の current fresh verdict が proof-cost decomposition 後に Pass へ戻ったため、bounded connection assembly の宣言範囲で Property overall Pass である。historical pre-refactor Pass/cost は current assurance の根拠ではなく、任意長/full integer table と whole-call symbolic proof は Deferred のままである。局所 Pass は各行の宣言範囲に限る。

MP4-PCM-EXTRACT-007 の [接続条件 C1–C6](../../evidence/al274-mp4-pcm-extract-boundary/boundary-analysis.md) では、範囲・固定幅変換と順序の一遷移を形式境界とし、有限形状、生成入力、実 parser 統合を区別する。[C1/C2/C5 prefix-transition connection](../../evidence/al274-mp4-pcm-connection-proof/boundary-analysis.md) は production seam の 1 step proof、documented induction、parser oracle の責務を分ける。

### 2026-12-04 assurance 境界の判断

[判断根拠と後続 slice](../../evidence/al274-assurance-boundary-decision/decision.md)に従い、MP4-PCM-EXTRACT-007 の C1/C2/C5 の任意有限列に対する prefix 保持・連結・index の machine-checked theorem と、production caller・固定幅 checked 算術への対応を Required とする。

[C5 の第一 slice](../../evidence/al274-mp4-arbitrary-length-theorem/boundary-analysis.md)で、受理済みの完全 frame、幅 1/2/3/4/8、channel 1..=65535、u64 で表現可能な byte 長を対象に、index と座標の全単射、wire window と進行の整数算術モデルを検査した。このサブ境界は Required / Pass。Rust の caller・固定幅算術への機械検査済み接続と、scalar dispatch・出力 prefix 保存の任意長合成は Required / NotRun。

[C1/C2 の継続 slice](../../evidence/al274-mp4-c1-c2-arbitrary-theorem/boundary-analysis.md)で、C2 の空の base と任意の 1 step の帰納義務を独立モデルで検査した。u64 offset/入力長、u32 size/description、任意有限 entry 数と位置関数の全 byte 値を対象とする。モデルは選択順、累積長、進行、prefix 保存、overflow を優先する最初の error を扱う。モデルは Required / Pass（Model）で、帰納の合成は文書に記す。C2 の Rust caller/range/Vec、固定幅累積長と capacity 上限の事前条件充足は Required / NotRun。4+ entries や全 byte alphabet の production Kani 網羅、parser whole-call、I/O と allocator はモデルの範囲外。Property overall は NotRun。Lean 等の手法の採否は未決定。[Sync Commit・mutation・費用](../../evidence/al274-mp4-c1-c2-arbitrary-theorem/verification.md)

[C1 spc=1 caller-loop result induction slice](../../evidence/al274-mp4-c1-caller-loop-induction/boundary-analysis.md)で、zipped unit-chunk input の任意有限 list に対し、accepted/error exact complement、missing size/end overflow/trailing rejection、ordered concatenation/index correspondence、exact consumption を cvc5 structural induction で検査した。モデルは Required / Pass（Model）。production `build_chunk_map` outer loop、mutable `idx`、Vec growth/reallocation への direct refinement、spc!=1、cross-language oracle equivalence、Property overall は Required / NotRun のままである。Kani loop contracts の直接適用は raw-pointer layout hack と Vec allocation symex cost が bottleneck であり、今回の Pass に timeout/resource limit/unknown は使っていない。[Sync Commit・counterexample injection・費用](../../evidence/al274-mp4-c1-caller-loop-induction/verification.md)

[C1 table→map の継続 slice](../../evidence/al274-mp4-c1-table-map-arbitrary/boundary-analysis.md)で、stsc run 展開、chunk 内 checked offset、cursor/map prefix、entries exhaustion の base と任意の 1 step を独立モデルで検査した。任意有限 run/chunk/sample、u64 chunk base、u32 size/spc/sd、任意の既処理 prefix を対象とし、sentinel `chunks + 1` が u32 に収まる成功領域に限る。モデルは Required / Pass（Model）で、帰納の合成は文書に記す。Rust の `chunk_samples`/`build_chunk_map`/`append_chunk_samples`、Vec、usize/u32 変換、invalid run の任意長 exact complement、最初の error での停止への接続は Required / NotRun だった。継続 slice では `append_chunk_samples` の 1 chunk/2 sample finite-prefix refinement だけが Required / Pass（implementation）になり、任意長 production connection、3+ chunk/任意 spc/nonempty prefix の chunk loop composition、size exhaustion は Required / NotRun のままである。4+ entries や multi-chunk の production Kani 網羅、parser whole-call、I/O と allocator はモデルの範囲外。Property overall は NotRun。[Sync Commit・mutation・費用](../../evidence/al274-mp4-c1-table-map-arbitrary/verification.md)と[production seam 証跡](../../evidence/al274-mp4-c1-production-seam/verification.md)

### PCM の処理境界と NaN 契約

WAV・MP4・AVI に共通して、呼出側に約束した操作と、各段階が受け渡す PCM 表現で契約を決める。同じ形式を入力と出力に指定しても、途中に精度変換があれば、数値経路には各変換の契約を適用する。呼出側に無変換転送を約束する経路は途中の表現にかかわらず全ビット保存が Required である。

| 処理境界 | 必須の事後条件 |
| --- | --- |
| 同一 PCM 形式の無変換転送 | サンプル語を数値として演算せず、指定範囲の frame/channel 順に全ビットを保存する。NaN の符号・payload・quiet bit、±0、subnormal、±∞、有限値を含む。同一エンディアンでは PCM payload のバイト列が一致する。エンディアンの並べ替えだけを行うときも、各サンプル語を宣言されたエンディアンで読んだ整数ビット列は一致する。ヘッダやメタデータは個別のコンテナ契約で判定する。 |
| 浮動小数点の精度変換 | 拡張・縮小の各段階で NaN → NaN を Required とする。signaling と quiet はともに NaN と判定し、その区別、符号、payload の保持は Accepted residual とする。非 NaN は既存の幅別精度・丸め・符号付きゼロ・subnormal・∞/overflow の規則を適用する。float → 整数には NaN 表現がないため、別途その符号化の非有限値規則を適用する。 |
| DSP・解析・再生 | 処理ごとに非有限値の契約を定める。DSP は NaN/±∞ の伝播・拒否・置換と処理状態への影響、解析は欠測・Validity・Provenance と集計の扱い、再生は出力前の拒否・置換・ミュートと通知を定義し、各境界の可観測結果を Required とする。処理単位の方針と検証は次の slice で確定する。 |

MP4 C2 の byte copy と AVI の first-audio `wb` 連結には内部の無変換転送契約を適用する。WAV/MP4 の f64 wire scalar は算術を伴わない局所サンプル語の同一性を検証済みである。現行の公開 API は三形式とも PCM を数値化して返す。公開無変換転送の設計と整数ワイヤ語 oracle による接続検証は Required/NotRun である。[処理境界別 coverage matrix](../../evidence/al274-kani-coverage-matrix/coverage-matrix.md)

WAV の [native negative witness](../../evidence/al274-wav-nan-bits-proof/verification.md) は、Float32 mono/48000 Hz/1 sample の固定 44 byte header + 4 byte payload を本番 reader/writer に通す。全体 decode と range read では、`0x7f800001` と `0x7fc00001` がどちらも `f64` bits `0x7ff8000020000000` になる。quiet bit の識別は decode の `f64::from(f32)` で最初に失われ、再 encode は `0x7fc00001` になる。各段階で NaN を維持したため、数値変換契約ではこの観測結果を許容する。無変換転送を約束する経路で同じ変化が起きれば、quiet bit 不保存の不具合となる。

旧 bit 同一性 assertion の Fail は証跡に残す。公開 Float32 経路は WAV reader/range reader と writer、MP4 `fpcm` 両 endian、AVI WAVEFORMATEX と 2 個の `wb` を固定の複数 frame/channel で実走済みである。AVI は parse 済み packet から実 WAVEFORMATEX decoder までの固定 stereo 2 frame の局所 proof も持つ。NaN 分類は独立した指数・仮数 bit mask で判定し、非 NaN は期待ビットと照合する。WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 の overall は Required/NotRun を維持する。[統合検証の証跡](../../evidence/al274-nan-classification-integration/verification.md)

同じ production scalar helper を呼ぶと、Kani 0.68.0 / CBMC 6.11.0 では `0x7f800001` と `0x7fc00001` がどちらも `0x7ff0000000000001` に広がり、`0x7f800001` に戻る。CBMC の NaN 固定表現と最初の入力の偶然の一致が SUCCESSFUL の原因である。定数と到達可能なシンボリック入力の両方で再現した。[診断証跡](../../evidence/al274-native-kani-float-semantics/verification.md)を参照する。

この診断結果は native の NaN sign/payload/quiet bit の保証および canonical registry/assurance pack の集計から除外する。各形式の whole-call symbolic proof と既存の Deferred 領域は従来の配分を維持する。MP4 C1/C2/C5 の任意長の production 対応は Required/NotRun である。旧 evaluation validator は AC14 の残件とする。

[C4/C5 の有限形状の追加境界](../../evidence/al274-mp4-pcm-float-order-proof/boundary-analysis.md) は、幅別の既存 float scalar proof に接続し、各 frame/channel 座標を wire offset に対応付ける。有限形状から任意長の prefix 不変条件や parser との接続は導かない。

### 未実装 Required の手法配分

既存の Property 要求は弱めない。一方で、残り scope をすべて Bounded Exhaustive local proof とみなすと、dynamic arbitrary length・parser integration・allocation/Vec 成長を Kani local proof に置く矛盾が生じる。そこで、Required の対象範囲は維持したまま、手法適合で次へ分解する。これは assurance を下げる再分類ではなく、Property 全体の要求をどの検証層で構成するかの境界確定である。将来的に Bounded Exhaustive Required を Property Tested または Deferred へ下げる提案が必要になった場合は、適用せず approval-required decision として扱う。

| 残り scope の種別 | 置く手法 | 対象例 | 現行 verdict |
| --- | --- | --- | --- |
| scalar/fixed-width/finite composition に分解できる算術・validation | Kani Bounded Exhaustive local | MP4-TABLE-005 の spc 3/4・sizes 3..4・小さい追加 shape、AVI-PCM-005 の固定幅 PCM conversion | NotRun(AVI-TIME-004 の one-step arithmetic と 1 packet state composition は Pass。`avi-clock-advance` / `avi-clock-composition` group、多 packet 累積は Lean 候補行のまま) |
| 3 entry/chunk/packet を超えるが、さらに小さい独立 seam へ分解できる有限 composition | cost 計測付きの bounded Kani local model。直接拡張しない | multi-chunk end-to-end materialization、4 entry 以上の stream-copy、複数 stsc entry跨ぎ | NotRun / cost evaluation required |
| 広い生成空間・parser integration・writer/reader round-trip・破損入力 | proptest/Fuzzing/統合テスト | MP4 full integer table と parser integration、PCM payload integration、長尺入力、writer output decode、corruption/truncation | Property Tested Pass のものと、接続条件不足で NotRun のものを区別する |
| MP4-PCM-EXTRACT-007 C5 の sample index ↔ frame/channel・wire window | 独立整数モデルを既存 Z3 で検査 | 完全 frame、対応 width、正の u16 channel、u64 表現範囲。offset bounds と進行 | モデル Required / Pass |
| MP4-PCM-EXTRACT-007 C2 の選択 entry 連結モデル | Z3 で独立モデルの帰納義務を検査し、文書で帰納を合成 | 空の base、skip/append/error、prefix と byte 位置、進行と累積長。容量上限は条件付き | モデル Required / Pass |
| MP4-PCM-EXTRACT-007 C1 table→map モデル | Z3 で stsc run 展開と sample append の base/step、table exhaustion の線形算術を検査し、文書で帰納を合成 | 任意有限 run/chunk/sample、sentinel が u32 に収まる成功領域、u64 offset、u32 size/spc/sd、任意の既処理 prefix | モデル Required / Pass |
| MP4-PCM-EXTRACT-007 C1 append finite-prefix production refinement | Kani で production `append_chunk_samples` と独立 finite-prefix oracle を照合 | 既処理 2 tuple prefix、spc=2、sizes len 3/4、full u64 base/full u32 size/sd。missing/overflow の partial push と idx 更新順を含む | implementation subboundary Required / Pass |
| MP4-PCM-EXTRACT-007 C1 two-chunk append composition refinement | Kani で production `append_chunk_samples` の 2 回合成と独立 finite composition oracle を照合 | empty prefix/idx=0、exact sizes len=2、spc 1+1、full u32 size/full u64 chunk base、固定 distinct sd representative。cross-chunk idx/prefix carry と first-error stop を含む | implementation subboundary Required / Pass |
| MP4-PCM-EXTRACT-007 C1 size-exhaustion / first-error ordering refinement | Kani で production `append_chunk_samples` の 2 回合成と独立 finite oracle を照合 | empty prefix/idx=0、exact sizes len=1、spc 1+1、full u32 size/full u64 chunk base、固定 distinct sd representative。第2 chunk missing、overflow 時 idx 非進行、caller first-error stop を含む | implementation subboundary Required / Pass |
| MP4-PCM-EXTRACT-007 C1 caller-loop finite witnesses | Kani で production `build_chunk_map` の first-error stop / trailing rejection を直接検査 | first-error は sizes len=1、spc 1+1、u64::MAX base overflow witness、trailing は 1 chunk append 成功後の overlong sizes witness。small/extremal finite domain | implementation subboundary Required / Pass |
| MP4-PCM-EXTRACT-007 C1 caller accepted ordered concatenation refinement | Kani で production `build_chunk_map` の accepted ordered concatenation/index correspondence/exact consumption を direct production caller で検査 | fixed valid stsc `(1,2,1),(2,1,2)`、sizes len=3、2 chunk、`u8` 由来 size/base、固定 distinct sd representative。chunk 内/cross-chunk ordering と `chunk_offsets[chunk_i]` 対応を含む | implementation subboundary Required / Pass |
| MP4-PCM-EXTRACT-007 C1 arbitrary-prefix unit append transition refinement | Kani で production `append_chunk_samples` と independent transition oracle を照合。補助 cvc5 artifact が unit-chunk arbitrary finite list induction を検査 | 任意長・任意内容 prefix（allocation model len `2^40` 以下）、`idx <= sizes.len()`、任意長/任意 u32 sizes、full u64 base/full u32 sd、spc=1。missing/overflow partial push/idx 非対称/prefix保存を含む。allocation/reallocation自体は含めない | implementation subboundary Required / Pass |
| MP4-PCM-EXTRACT-007 C1 spc=2 outer-loop seam composition | Kani で production outer-loop seam・intra-chunk transition・terminal finishを independent scalar oracle と照合 | already-expanded `per_chunk` len4 fixed、positions 0..3 exhaustive finite case split、target `spc=2`、decoy `spc=1` distinct scalar、sizes len2 exact/full u32、target base full u64、empty samples/idx initial state。arbitrary prefix allocation との合成は含めない | implementation subboundary Required / Pass |
| MP4-PCM-EXTRACT-007 C1/C2/C5 の任意長 prefix/連結/index invariant の production 対応 | machine-checked theorem。残る接続の手法は未選定 | table→map、選択 entry の順序付き連結、sample index→frame/channel の production 接続。I/O/allocator 自体は含めない | Required / NotRun |
| その他の任意長・任意回数の termination/accumulation/overflow invariant | Lean 等の候補。採否は未決定で Required assurance にはしない | 無制限 scan、長い packet 列の timing accumulation、u64 全域の不変条件、bit-level PCM conversion の数学的性質 | Unsupported / evaluation not run |
| 公開 API 全体 no-panic、diagnostics、I/O、allocation、formatter、深い walker、dynamic arbitrary length Vec の symbolic whole-call proof | 形式的検証を直接適用しない / Deferred | legacy whole-call proof が狙った範囲 | Deferred または NotRun。legacy timeout を Pass にしない |

production `decode_pcm_bytes` の mid-sample/mid-frame validation と fixed small integer stream order/interleaving proof は PR #313 で実装済みである。WAV-PCM-LAYOUT-006 の scalar validation exact-complement proof は PR #316、WAV-PCM-CONV-007 integer decode proof は PR #319、float decode exact/classification proof は PR #321 で Pass とした。writer の integer / float encode scalar も全 `f64` bit pattern を保ったまま実用予算内で Pass した（[integer](../../evidence/al274-wav-writer-integer-encode-proof/verification.md)、[float](../../evidence/al274-wav-writer-float-encode-proof/verification.md)）。次の候補は MP4/AVI residual の個別 boundary analysis である。mono/他 frame 数・任意長 stream への structural expansion は decode validation/ordering proof の residual として別途評価する。`mp4_extract_sample_bytes_first_error_bounded_exact` が 3 entry/10 byte/最大 6 byte output で max RSS 3526920 KiB に達した cost cliff を踏まえ、4 entry 以上・任意長 Vec・multi-chunk・parser integration へ直接拡張しない。

## proptest/Fuzzing/統合テストに委ねる範囲

次は Property Tested を主保証とする。

- writer/reader round-trip。符号化方式・channels/rate/sample length の広い組合せを探索する。
- 破損・切断入力で panic しないこと。mutation/truncation の組合せは入力空間が大きく、形式的 exhaustive より広域探索が有効である。
- MP4 box 構造、必須 box、skipped boxes、declared facts の統合整合。
- codec declaration/capability、compressed/missing audio の partial ingest。
- AVI video metadata/features、missing/undecodable auds の partial ingest。
- writer の header/backpatch/padding 全体。個別算術だけを Kani に切り出し、writer output decode round-trip は proptest primary にする。

proptest の Pass は exhaustive proof ではない。一方で、Kani proof が Pass しても proptest を不要にしない。local helper の証明と production integration の接続条件は別だからである。正規 property test は 14 件し、変更クレートの回帰 test とともに実施する。

Fuzzing は現行必須 lane ではない。導入する場合も Kani/proptest の代替ではなく、広い構造入力空間に対する継続的探索として位置付ける。

## Lean 等のより強い手法を検討する範囲

Lean の導入候補は、Kani の bounded model checking では任意長・任意回数を直接カバーできない算術的性質である。

- 任意長 chunk/box scan の termination と strict progress。
- AVI timing の remainder を含む累積算術、stream ごとの独立 clock、長い packet 列に対する不変条件。
- RIFF size、frame count、sample table count など、u64 全域で overflow しないことを不変条件として証明する計算。
- WAVEFORMATEX/PCM conversion の bit-level 正しさを、round-trip sampling ではなく仕様レベルで証明する領域。

ただし導入は未決定である。検討事項は、証明対象を production Rust とどう同期するか、Rust セマンティクスのモデル化コスト、CI 実行時間、専門性、証明のメンテナンス負荷である。結論が出るまで、Lean を Required assurance として扱わない。Kani local proof で代替できる部分は Lean 導入を待たずに進める。

## 形式的検証を適用しない範囲

次には形式的検証を適用しない、または直接の対象にしない。

- ユーザー向け diagnostic メッセージ本文、その localization、formatting 出力。
- OS ファイル I/O、file system failure、外部プロセス挙動。
- allocator 自身の正しさ、`std`/`core` の internal invariant。
- 未対応 codec の内部 semantics、製品契約外の codec 仕様。
- GUI/CLI 全体の振る舞い。これらは別の検証層で扱う。
- public API 全体 no-panic の symbolic proof。個別 local proof を転用しない。

これらは「保証不要」ではなく、手法が不適切または責務が別層という意味である。製品挙動は unit/integration/proptest で観測し、panic の可能性や未証明領域は ledger に残す。

## Stub、assume、Bound の監査規則

- `assume` は入力領域を狭める制約であり、証明範囲の一部として明記する。製品入力全域に対する証明へ読み替えない。
- `#[kani::unwind]` は証明対象の反復回数上限である。超過列は未証明として残す。
- stub は置換対象の semantics を変更し得るため、等価性または無関係性を proof oracle の独立性で再評価する。
- `fmt_format_empty` は、Result と error reason 文字列を検査しない 2 件の WAV legacy no-panic harness でのみ採用済みである。これは条件付き保証であり、formatting 自体、message 長依存 allocation、公開 API 全体 no-panic の証明ではない。allocation failure stub と MP4 writer fmt stub は却下された経緯を維持する。
- Mutation/truncation split では、「mutated」「truncated」「両方」の入力領域を混ぜない。proptest 側の property 名と Kani harness の入力領域を ledger で一致させる。

## 実行・集計の分離

- `spike_` harness は実験用であり、canonical proof と別に集計する。runner registryへ混入しない。
- Required local proof、legacy whole-call proof、spike proof、proptest を別系列として記録する。
- Required assurance pack は local proof group を単位に選択再実行する。`AL_KANI_HARNESS_GROUP` または `AL_KANI_HARNESSES` で必要範囲だけを選び、unknown harness は fail-closed `not_run` とする。group と subset の同時指定は拒否する現行 runner contract を維持する。
- legacy inventory は Required assurance 計算から外す。未指定の全件 lane は現行 runner semantics 上 legacy timeout を含む運用確認であり、assurance pack Pass の同義語ではない。
- Daily Full CI への集約は、PR 必須 blocking Kani lane を新設しない design contract である。本書は契約だけを定め、workflow・runner・並列化は変更しない。
- Kani 環境がない環境では `Unsupported`/`NotRun` を返す。runner exit 0 や CI job green を proof verdict と混同しない。
- 実行時間と peak memory は verdict とは別に `/usr/bin/time -v` 等で記録する。タイムアウト proof の wall clock は proof の実効コストではなく timeout 到達である。cache の温まり方、canonical entrypoint/direct runner、post-revert warm-cache の違いをまたいだ速度比・メモリ削減率は計算しない。

## Property 対応表

| ID / Property | 主な手法 | 現行 verdict | 未証明・残留リスク |
| --- | --- | --- | --- |
| WAV-SIG-001 RIFF/WAVE signature | Kani local + proptest | Pass | signature は decode capability を意味しない |
| WAV-RIFF-002 RIFF size/input length | Kani local | Pass | signature/read/seek、chunk scan、fmt/data/PCM、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| WAV-CHUNK-003 chunk boundary | Kani local + proptest mutation | Pass | 大きな chunk 数、未知 chunk semantic |
| WAV-SCAN-004 scan progress | Kani local | Pass | 4 valid chunk 以上、無制限 scan termination |
| WAV-FMT-005 fmt/data presence/order | generated/native parser oracle + selective Kani | Pass（Required selective local） | role/required chunks の full scalar・固定16 byte prefix。data extent/alignment、whole-call/任意回数 scan は proof 対象外。[証跡](../../evidence/al274-wav-selective-closure/verification.md) |
| WAV-PCM-LAYOUT-006 format/layout validation | Kani local + proptest mutation | Pass | data length/frame alignment、PCM conversion、Vec decode、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic |
| WAV-PCM-CONV-007 PCM conversion | Kani local + proptest round-trip + native 固定例 | scalar proof と公開 Float32 数値経路の固定例は Pass、Property 全体は Required/NotRun | 公開無変換転送の設計と接続は NotRun。任意入力での frame alignment・interleaving、Vec/sample loop、parser 全体、diagnostics、I/O、allocation、公開 API 全体 no-panic は未証明 |
| WAV-RANGE-008 range validation/byte offset/slice exactness | Kani local + proptest integration | Pass | I/O、allocation、PCM、diagnostic |
| WAV-WRITER-009 writer parameter/header/backpatch | proptest + native wire oracle + selective Kani | Pass（Required selective local） | 全5 encoding・全幅 parameter/length・固定44 byte header。I/O/任意長 sample loop は未証明。[証跡](../../evidence/al274-wav-selective-closure/verification.md) |
| WAV-ROUNDTRIP-010 writer/reader round-trip | proptest primary + native 固定例 | Required/NotRun。非 NaN proptest と NaN 分類付き Float32 round-trip の固定例は Pass | 公開無変換転送は NotRun。symbolic end-to-end / dynamic arbitrary length は Deferred |
| WAV-CORRUPT-011 corruption/truncation no-panic | proptest primary | Property Tested Pass / formal Deferred | whole-call Kani は timeout evidence のまま |
| MP4-SIG-001 MP4 signature | Kani local + proptest | Pass | free/mdat 先頭 MP4、decode capability |
| MP4-BOX-002 box header boundary | Kani local | Pass | box semantic、sample table、PCM |
| MP4-SCAN-003 box scan progress | Kani local | Pass | 4 valid box 以上、深い nesting |
| MP4-STRUCT-004 required boxes/facts | proptest primary | Property Tested Pass / formal Deferred | whole-structure formal proof 未実装 |
| MP4-TABLE-005 sample table arithmetic | Kani local + parser integration oracle | finite-shape local proof を含む current fresh verdict は Pass、Property 全体は bounded connection assembly の宣言範囲で Pass | 任意長/full integer table、5+ entry/chunk/sample、parser integration whole-call symbolic proof、PCM extraction/conversion |
| MP4-PCM-DECL-006 PCM codec declaration/capability | Kani local + proptest/concrete matrix | Pass | parser integration、sample table、PCM extraction/conversion、payload semantics、diagnostics、I/O、allocation |
| MP4-PCM-EXTRACT-007 PCM extraction arithmetic | Kani local + 独立モデル + proptest/parser oracle | scalar（float を含む）/stream-copy/decode validation・ordering/fixed 2/3-entry + bounded prefix 0..=4/0..=6/0..=8 first selection/bounded-length-12 tail-window（prefix 0..=12 union）/bounded-length-16 tail-window（prefix 0..=16 union）/bounded-length-18 tail-window（prefix 0..=18 union）/bounded-length-19 tail-window（prefix 0..=19 union）/bounded-length-20 tail-window（prefix 0..=20 union）/bounded-length-21 tail-window（prefix 0..=21 union）/bounded-length-22 tail-window（prefix 0..=22 union）/bounded-length-23 tail-window（prefix 0..=23 union）/bounded-length-24 tail-window（prefix 0..=24 union）/C1-C2-C5 prefix-transition/C1 append finite-prefix production refinement/two-chunk composition/size-exhaustion first-error local proof/caller-loop finite witnesses/caller accepted ordered concatenation finite refinement、C1 arbitrary-prefix unit append transition refinement、C1 spc=2 outer-loop seam composition、C1 spc=1 caller-loop result induction model と C1/C2/C5 独立モデルは Pass、Property 全体は NotRun | 任意長 invariant の production 接続、caller loop 全体、任意長 accepted ordered concatenation/index refinement、arbitrary spc/spc>=3/missing-trailing synthesis、第1 chunk/arbitrary trailing size exhaustion、4 entry 以上・任意 byte alphabet/大容量 stream の Kani exhaustive proof、長さ 25 以降の description scan、動的 Vec 表現上の scan、multi-chunk whole-table materialization、f32 → f64 の NaN sign/payload/quiet bit は Accepted residual。parser integration whole-call symbolic proof、compressed codec semantics |
| MP4-PARTIAL-008 partial ingest | proptest primary | Property Tested Pass / formal Deferred | formal proof は適用しない |
| MP4-ROUNDTRIP-009 round-trip | proptest primary | Property Tested Pass / formal Deferred | symbolic end-to-end Kani は Deferred |
| MP4-CORRUPT-010 corruption no-panic | proptest primary | Property Tested Pass / formal Deferred | whole-call Kani は Deferred |
| AVI-CHUNK-001 RIFF chunk/LIST boundary | Kani local | Pass | nested LIST/OpenDML/idx1 semantic |
| AVI-STREAM-002 strh/strf declaration | proptest primary + selective Kani | local proof は Pass、Property 全体は NotRun | 完全な declaration correspondence、任意長 walker |
| AVI-MOVI-003 movi packet id/kind/body | Kani local | local proof は Pass、Property 全体は NotRun | body boundary、4件以上、Vec accumulation、無制限 iteration |
| AVI-TIME-004 movi_order timing | Kani local + proptest integration | local proof は Pass、Property 全体は NotRun | 複数 packet の accumulation invariant、任意長 packet 列の termination/overflow invariant、stream separation/interleaving、PCM/parser integration |
| AVI-PCM-005 WAVEFORMATEX PCM decode | Kani local + proptest + deterministic parser test | 固定 stereo Float32 の NaN 分類は局所 proof と公開 decoder の固定例で Pass、Property 全体は NotRun | float 全域、任意 frame/channel/format/error combination は NotRun。任意長 copy・parser 全体は Deferred |
| AVI-VIDEO-006 video metadata/features | proptest primary | Property Tested Pass / selective formal partial | feature integration は proptest primary |
| AVI-PARTIAL-007 partial ingest | proptest primary | Property Tested Pass / formal Deferred | formal proof は適用しない |
| AVI-ROUNDTRIP-008 round-trip | proptest primary | Property Tested Pass / formal Deferred | symbolic end-to-end Kani は Deferred |
| AVI-CORRUPT-009 corruption no-panic | proptest primary | Property Tested Pass / formal Deferred | whole-call Kani は Deferred |

## Open decision

本 sliceでは次を決定しない。

- Kani runner、bounded/lazy/分割など tactical execution strategy の最終形。
- Lean 等の強い手法を導入するか、導入対象を何に限定するか。
- 4 要素以上の scan/iteration、nested walker、任意長 copy/dynamic Vec をどこまで local model で拡張するか。
- legacy whole-call proof を runner registry から物理削除する時期。代替 assurance と Required 判定が揃うまで退役判断は個別に行う。
- 既存 `docs/specs/formal-verification.md` との統合方法 → audio-lens#278 で解決済み。同書は Verification Specification として再構成され、per-Property の詳細は本書の対応表と coverage matrix が担う。

## RF 還元判定

Ruviform へ還元できる候補はあるが、本 slice では Issue 起票や既存 Issue 更新を行わない。候補は、固定長 Write+Seek sink / KaniSink、RIFF chunk boundary walker と WAVEFORMATEX/PCM conversion の検証済み共通契約、diagnostic error payload 分離の設計知見である。既存の ruviform 側関連 Issue が重複領域を担当するため、新規起票が必要と判断した場合は別途 Coordinator と確認する。
