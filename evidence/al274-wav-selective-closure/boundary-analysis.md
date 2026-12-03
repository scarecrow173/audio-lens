# WAV selective formal closure

Refs #274。対象は WAV-FMT-005 と WAV-WRITER-009 の Required selective local assurance。

## データと責務

二案を比較した。parser/writer 全体を symbolic Cursor で実行する案は I/O、Vec、診断の状態を再び含む。採用した案は production が使う純粋な判定・固定 header・finish 計算を切り出し、同じ実装へ Kani を接続する。proof 専用の製品実装コピーは置かない。Boundary Discipline に従い、公開 error の組立てと I/O は shell に残す。

| Property / group | production seam | 入力領域・bound | oracle |
| --- | --- | --- | --- |
| WAV-FMT-005 / wav-fmt | wav_chunk_role | 全 [u8;4] tag、両 presence bool、全 u64 body length。反復なし | byte ごとの tag 同一性、重複優先、4096 byte 上限、unknown ignore |
| WAV-FMT-005 / wav-fmt | waveformatex_accepts_body_len / waveformatex_declaration_fields → wav_required_chunks | 全 usize body length、16 byte 全 bit pattern、両 presence bool、全 u64 offset/length。反復なし | fmt length 下限、全 LE fields、presence/zero channels/zero rate/missing data の優先、extent の透過保持 |
| WAV-WRITER-009 / wav-writer-structure | WavWriterHeader::new/bytes | encoding 5 種全て、全 u16 channels、全 u32 rate。固定 44 byte header | 独立 u64 product による overflow 分類と LE wire field、signature、placeholder |
| WAV-WRITER-009 / wav-writer-structure | WavWriterFinish::new | 全 u64 data length。反復なし | RIFF 保守上限 4294967258、奇偶 padding、RIFF/file size 同一性、data size exact |

WAV fmt の宣言 byte field は既存 `avi_audio_strf_declaration_bounded_exact` と共通の production helper を用いる。fmt 本体長 16 byte 未満の拒否は `waveformatex_accepts_body_len` が担い、その既存 proof と native regression が補完する。body >4096 の拒否は新規 role proof に含む。

唯一の assume は encoding selector <5 で、公開 enum の全 variant を過不足なく表す。stub、製品実装の cfg(kani) 置換、unwinding assertion 無効化はない。unwind 45 は fixed byte copy と標準ライブラリの有限処理向けで、可変 chunk/sample loop を含まない。最終 proof は既定 solver を使う。

## 接続条件

`wav_layout` は既存 chunk-boundary 検査後、現在の Option presence と実 tag/body length を `wav_chunk_role` に渡す。Fmt 成功時だけ parse/格納し、Data 成功時だけ extent を格納する。相手側の presence は順序制約に使わず、fmt→data と data→fmt の両方を許す。完了時に両 Option を `wav_required_chunks` に渡す。その後の data extent/frame alignment 検査は従来の `WavDataLayout::new` が担い、この Property の proof に含めない。任意回数の scan 合成を machine-checked induction と呼ばない。公開 parser regression と生成 0..12 chunks / unknown body 0..7 bytes の proptest が両順序、missing、duplicate、error precedence、unknown skip を観測する。

writer は header の各 slice を従来と同じ 13 write_all 呼出に渡す。finish は plan の pad/RIFF/data size を従来の seek/write 順序と patch offset 4/40 に渡す。固定 wire oracle が 5 encoding × 0..3 mono samples の全 bytes を比較する。大容量境界は scalar proof で検証し、実ファイルの巨大確保は行わない。

## 除外・残留リスク

whole-call/end-to-end symbolic proof、dynamic arbitrary length、任意回数の chunk/sample loop、diagnostics、I/O 成否、allocation、公開 API 全体 no-panic は Deferred/未証明領域。固定 header proof は公開 writer 全体の無条件証明ではない。round-trip、PCM conversion、frame/interleaving は既存の別 Property で、本 slice から保証を移さない。WAV-PCM-CONV-007 overall、MP4/AVI、AC14、Issue close は変更しない。

## 予算と再実行

`AL_KANI_HARNESS_GROUP=wav-fmt` または `wav-writer-structure`、`AL_KANI_TIMEOUT_MS=600000`、`AL_KANI_LOG_DIR=evidence/al274-wav-selective-closure/kani/<group>` を設定し `mise run test-formal-kani`。600 秒は proof ごとの実行予算で、Timeout/OOM/環境不在は Pass にしない。raw SUCCESSFUL、exit 0、timedOut=false、elapsed、GNU time peak RSS を照合する。

fmt/parser の共有検査変更時は wav-riff、wav-chunk-scan、wav-range、wav-pcm-layout と native parser suite を再実行する。writer header/finish 変更時は新 group と native wire/property suite を再実行する。PCM encode helper を変更していないため conversion family 全体の再実行を本 slice の変更検証に含めない。

既存 85 member の controlled pack cost は当時の集合の測定であり、新 89 member pack の wall time と読み替えない。追加 4 member の独立 selective cost と mutation/post-revert cost を保存する。89 member 同時 pack は未測定であり、既存 pack と足して controlled wall time を作らない。
