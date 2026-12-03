# MP4/AVI Property assurance assessment

本書は MP4/AVI について、Property 起点の検証構成と未証明領域が Issue #274 の受入条件を満たすだけ明示されているかを評価する。入力は `coverage-matrix.json` と `docs/specs/formal-verification-boundary.md` であり、proof は再実行していない。

## 全体の判定

**構成の定義はあるが、Required 検証の完了は不十分である。** MP4/AVI の 19 Property すべてに requirement state、必要保証、手法、境界、接続条件、未証明 scope がある。Required な proptest primary lane も Property Tested Pass として記録されている。一方で、MP4 2 件、AVI 4 件の core Property は local proof が Pass でも Property overall は NotRun である。これらは close に必要な assurance が揃っていない。

`Property Tested Pass / formal Deferred` は、proptest primary の構成に従って Required 検証が実行され、whole-call/end-to-end symbolic proof は Deferred に置かれた状態である。Required な selective/local proof の NotRun とは扱いを分ける。`Accepted residual` は MP4-PCM-EXTRACT-007 の f32 NaN sign/payload/quiet bit だけであり、NaN 分類と f64 wire exactness は維持されている。

## MP4 property rows

| Property | verdict | 実施済み | 未証明・意図的残差 | 判定 |
| --- | --- | --- | --- | --- |
| MP4-SIG-001 signature 判定 | Pass | `format_signature_detection_bounded_exact`、signature proptest | ftyp を持たない legal ISO-BMFF は現行契約で未検出 | Required evidence は Pass。残りは契約上の限定として明示済み |
| MP4-BOX-002 box header boundary | Pass | `mp4_box_header_step_exact` と共有 boundary proof | semantic box type 解釈 | Required local proof Pass。semantic は別 Property |
| MP4-SCAN-003 box scan progress | Pass | 高々 3 valid box の bounded scan proof | 多数 box、深い nesting の performance | Required local proof は宣言 bound 内 Pass。任意長 termination は Lean candidate で Required ではない |
| MP4-STRUCT-004 required boxes/facts | Property Tested Pass / formal Deferred | structural round-trip proptest | fragmented MP4、edit list、multi-run table の完全網羅 | 主保証は Property Tested。formal Deferred であり NotRun ではない |
| MP4-TABLE-005 sample table arithmetic | local proof Pass / Property overall NotRun | stsc/chunk-map 14 proof Pass | stts/ctts time accumulation、multi-chunk end-to-end、spc 3/4、sizes 3..4、3+ sample/chunk/stsc entry、full integer table、parser integration、PCM extraction/conversion | **close blocker**。局部 proof はあるが Required な table arithmetic 全体と接続条件が未完了 |
| MP4-PCM-DECL-006 declaration/capability | Pass | declaration classification と width 2 proof Pass、proptest/concrete matrix | parser integration、sample table、PCM extraction/conversion、payload semantics、diagnostics、I/O、allocation | 宣言/capability の Required selective matrix は Pass。後段 Property へ転用しない |
| MP4-PCM-EXTRACT-007 extraction/conversion | local proof Pass / Property overall NotRun | scalar range/conversion、stream-copy、decode validation/ordering、float scalar/order 16 proof Pass | 4+ entries、任意長/大容量 stream、multi-chunk、f32 NaN sign/payload/quiet bit（Accepted residual）、alphabet 外 float stream、mono/3+ channel、1/3+ frame、parser integration、compressed codec semantics | **close blocker**。C1–C6 の Required 接続証拠が揃わない。Accepted residual だけは close blocker として扱わない |
| MP4-PARTIAL-008 partial ingest | Property Tested Pass / formal Deferred | compressed audio observation proptest | 全 compressed codec の実 decode 能力 | 製品契約は observation。formal proof は適用しない/Deferred |
| MP4-ROUNDTRIP-009 round-trip | Property Tested Pass / formal Deferred | writer/reader round-trip proptest | 広い spec 空間の形式的網羅 | 主保証は Property Tested。symbolic end-to-end は Deferred |
| MP4-CORRUPT-010 corruption no-panic | Property Tested Pass / formal Deferred | arbitrary bytes/mutation/truncation proptest | 複合 corruption、実尺、全構造の形式網羅 | 主保証は Property Tested。whole-call Kani は Deferred |

## AVI property rows

| Property | verdict | 実施済み | 未証明・意図的残差 | 判定 |
| --- | --- | --- | --- | --- |
| AVI-CHUNK-001 RIFF chunk/LIST boundary | Pass | `avi_chunk_step_exact` と共有 boundary proof | nested LIST/OpenDML/idx1 semantic | Required local proof Pass。semantic は別 Property |
| AVI-STREAM-002 strh/strf declaration | local proof Pass / Property overall NotRun | kind、strh、video/audio strf、capture/presence 8 proof Pass | 完全な declaration correspondence、任意長 nested walker、複数 strl、longer table/dynamic Vec、packet body boundary、timing/PCM/video integration | **close blocker**。 selective local の実績はあるが correspondence と integration が未完了 |
| AVI-MOVI-003 movi packet id/kind/body | local proof Pass / Property overall NotRun | tag、entry decision、3 entry scan collection、stream kind 4 proof Pass | body boundary/lifetime composition、4+ entry、実 Vec accumulation、無制限 iteration、nested walker 全体、tag/body 完全合成、timing/PCM/video integration | **close blocker**。bounded composition から production integration への接続が不足 |
| AVI-TIME-004 movi_order timing | local proof Pass / Property overall NotRun | start tick、1 packet advance、初期 state と 1 packet clock composition 6 proof Pass | 複数 packet accumulation invariant、任意長 packet 列 termination/overflow、stream separation/interleaving、PCM/parser integration | **close blocker**。PR #334 は 1 packet composition を Pass したが、列全体の invariant は残る |
| AVI-PCM-005 WAVEFORMATEX PCM decode | local proof Pass / Property overall NotRun | audio strf declaration、3 packet/0..2 byte wb concatenation 2 proof Pass | PCM conversion semantics、任意長 copy、dynamic Vec、missing/empty behavior、walker/error precedence、parser integration | **close blocker**。WAV 側 PCM conversion proof を共有できるかの接続条件も未解決 |
| AVI-VIDEO-006 video metadata/features | Property Tested Pass / selective formal partial | video strf declaration proof と integration proptest | 非 DIB/圧縮 video、画像処理全体 | Required assurance は Property Tested。selective formal partial は追加保証であり、core close blocker ではない |
| AVI-PARTIAL-007 partial ingest | Property Tested Pass / formal Deferred | missing/undecodable auds proptest | 全 codec capability | 主保証は Property Tested。formal proof は適用しない/Deferred |
| AVI-ROUNDTRIP-008 round-trip | Property Tested Pass / formal Deferred | writer/reader round-trip proptest | 広い spec 空間の形式的網羅 | 主保証は Property Tested。symbolic end-to-end は Deferred |
| AVI-CORRUPT-009 corruption no-panic | Property Tested Pass / formal Deferred | arbitrary bytes/mutation/truncation proptest | 複合 corruption、実尺、全構造の形式網羅 | 主保証は Property Tested。whole-call Kani は Deferred |

## 実行済み・未実行・意図的残差の分類

| 分類 | MP4/AVI の現状 | close 判定への影響 |
| --- | --- | --- |
| 実行済み Pass | signature、box/chunk boundary、scan、PCM declaration、MP4/AVI 各 local proof、roundtrip/corruption/partial ingest の proptest | 必要保証として定義された範囲では有効。ただし local proof Pass を Property overall Pass に転用しない |
| 未実行 NotRun | MP4-TABLE-005、MP4-PCM-EXTRACT-007、AVI-STREAM-002、AVI-MOVI-003、AVI-TIME-004、AVI-PCM-005 の Property overall と接続 proof | **close blocker** |
| 意図的 Deferred | structural facts、partial ingest、roundtrip、corruption の whole-call/end-to-end symbolic proof | 主保証が Property Tested である限り close blocker ではない。Required formal と混同しない |
| Accepted residual | MP4 f32 NaN sign/payload/quiet bit | 契約上保証しない残留。close blocker ではないが、NaN 分類と f64 wire exactness を弱めない |
| Unsupported | 現行 coverage matrix に Unsupported verdict の canonical local proof はない | なし。Lean candidate 行の `Unsupported / evaluation not run` 表記は、実態として evaluation not run であり後続の語彙整理対象 |

## 構成は AC を満たすだけ明示されているか

明示性は概ね十分である。MP4/AVI 各 Property に、必要保証、手法、粒度、境界、実行予算、接続条件、未証明 scope が記録されている。特に MP4-PCM-EXTRACT-007 は C1–C6 に分解され、何が足りないかが追跡できる。

不足しているのは明示ではなく実証である。MP4-TABLE-005、MP4-PCM-EXTRACT-007、AVI-STREAM-002、AVI-MOVI-003、AVI-TIME-004、AVI-PCM-005 は Required な保証の一部が NotRun のままである。したがって AC7 は一部充足であり、AC13 の close 判定を止める。
