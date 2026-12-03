# al#274 assurance 境界の判断

## 対象と結論

目的は MP4-PCM-EXTRACT-007 の必要保証と WAV f32 NaN の契約境界を確定し、受入条件を維持することである。参照 main は `3ee3e308`、PR #351 の WAV selective closure を含む。Issue [#274](https://github.com/scarecrow173/audio-lens/issues/274) は tracking のまま残す。

| 対象 | 判断 | 要求状態と結果 |
| --- | --- | --- |
| MP4-PCM-EXTRACT-007 C1/C2/C5 任意長合成 | documented induction + parser oracle だけでは不十分。machine-checked theorem と production 対応が必要 | Required / NotRun。local proof Pass / Property overall NotRun を維持 |
| WAV-PCM-CONV-007 Float32 NaN sign/payload/quiet bit | Accepted residual にせず、同形式再 encode の既存 lossless 契約を維持 | Required/unproven / NotRun。Property overall NotRun を維持 |
| MP4 f32 NaN sign/payload/quiet bit | 既存の Accepted residual を維持 | NaN 分類の local Pass は維持。bit exactness は未証明 |

両 Property の overall verdict が変わらないため、Task Spec §3 に従い generated coverage matrix は更新しない。既存 matrix の未証明 scope と overall NotRun を維持する。matrix 内の「flip 可否は Coordinator 判断へ残す」は判断前の記録であり、本書と boundary spec が今回の判断を補う。proof verdict、Sync Commit、historical ledger、cost 実測値は更新しない。

## MP4 の判断根拠

元の[抽出境界](../al274-mp4-pcm-extract-boundary/boundary-analysis.md)は、caller の事前条件充足と上位 Property への接続を要求している。[connection boundary](../al274-mp4-pcm-connection-proof/boundary-analysis.md)と[実走記録](../al274-mp4-pcm-connection-proof/verification.md)は局所証拠だが、帰納ステップの領域に次の限定がある。

| 接続 | 実際の step proof | 任意長合成までの不足 |
| --- | --- | --- |
| C1 table→map | prefix 2 sample、spc=2、sizes.len=4、idx=2。append 側の offset/size/sd は全 scalar | 任意 idx/count/spc の checked 演算と、table/caller の事前条件を保持する一般ステップ |
| C2 map→copy | source 8 bytes、prefix 0..2 bytes、最大2 byte append、有限 range class と byte alphabet | 任意 prefix/source length/entry 列の選択・順序付き連結と最初の失敗の一般ステップ |
| C5 scalar→frame/channel | integer width16 3ch×2frame、float width32 2ch×2frame、有限 byte alphabet と固定 prefix 値 | 全対応幅・任意の受理済み channel/frame 数に対する index/stride/prefix と caller の対応 |

局所の全 scalar proof があっても、有限 shape の接続 proof が全 index に一般化する証拠にはならない。parser oracle は fixed proof 外の到達性・実装接続を観測するが、任意長の全列を網羅しない。ここで overall Pass にすると、未取得の上位形式保証を sampled evidence で置き換える。POLICIES.md §6.3–6.5 と Issue #274 の保証非低下条件に従い、その選択は採用しない。

必要な theorem は、空 prefix の base、任意の有効 prefix の保存、1 step の suffix 対応、checked failure 時に不正な成功結果を返さないこと、有限反復の合成である。C1 は count/index/offset、C2 は filter/連結/最初の失敗、C5 は `i = frame * channels + channel` と `i * width` の対応を担う。モデルで証明する場合も Rust の有限整数・checked 演算・同じ production transition を呼ぶ loop への対応を別途示す。

Lean は候補であり、この slice で依存追加や theorem 実装は行わない。形式化の方法は後続設計で選ぶ。I/O、OOM/allocator 自体、diagnostics、compressed codec、公開 API 全体 no-panic を theorem の対象に追加しない。C3 の8 length shape と C6 の2-entry scan の限界も残し、C1/C2/C5 theorem の取得だけで無条件に overall Pass としない。全 C1–C6 assembly を再評価する。

MP4-TABLE-005 の既存 overall Pass は bounded connection assembly に対する判断である。抽出の C1–C6 全体や任意長 theorem への転用はしない。その verdict と proof 意味論は変更しない。

## WAV の判断根拠

[`WavEncoding`](../../crates/al-media/src/wav.rs) は「decoded file を同形式に encode すると lossless」と記している。[旧仕様](../../docs/specs/formal-verification.md)もこの往復契約を根拠としている。MP4 は入力 binary32 を binary64 native-scale にする抽出契約であり、同形式再 encode を所有しない。製品契約の責務が異なるため、MP4 の residual 判断を WAV に適用しない。

[float decode](../al274-wav-float-conversion-proof/verification.md)と[float writer encode](../al274-wav-writer-float-encode-proof/verification.md)は、Float32 NaN の分類を保証する。符号・ペイロード・quiet bit の往復保存は含まない。非 NaN の値や NaN 分類の Pass を、NaN bit 保存の Pass に読み替えない。

今回は lossless の NaN 例外を新設せず Required/unproven に保持する。これは NaN の任意の出力 bit 写像を新しく指定する判断ではない。後続では source Float32 bits→decode→同形式 writer→wire bits の往復と、途中の f64→f32 変換を区別して調べる。再現可能な反例が確認されれば Fail を記録する。変換規則から保証できない場合も、自動で Accepted residual にしない。対象 domain、観測できる差、代替契約、互換性影響を示し、別途契約承認を得る。

WAV overall には NaN 以外に writer/reader 接続、frame interleaving/sample ordering、layout と parser 接続の未証明領域もある。PR #351 の WAV-FMT-005 / WAV-WRITER-009 selective Pass は維持するが、WAV-PCM-CONV-007 の合成へ自動転用しない。

## 次の dispatch と lease 候補

| 順序 | slice と完了条件 | lease 候補 | 検証 |
| --- | --- | --- | --- |
| 1 | WAV NaN 往復の保証可能性と reader/writer 接続。入力 bit と既存 lossless 契約の関係、反例または証明、frame/sample 接続の残件を特定 | `wav.rs` の float decode/encode と harness、`formal_wav.rs` の関連 oracle、WAV-PCM-CONV-007 row、専用 evidence | selective float conversion/writer groups、`mise run test al-media`、`mise run test-formal`、意味 mutation と復元。Fail/NotRun を保持 |
| 2 | MP4 C1/C2/C5 任意長 theorem の設計・最初の proof slice。C2 選択 entry の ordered concatenation を第一候補とし、checked range proof と production loop の対応を示す | `mp4.rs` の `append_mp4_sample_bytes` / `extract_sample_bytes` と関連 harness、専用 theorem/model/evidence、MP4-PCM-EXTRACT-007 row | 手法選定と依存承認を先行。machine-check 実走、production 対応、既存 stream-copy/connection 選択実行と mutation |
| 3 | C1 table prefix と C5 index/stride の任意長合成。個別の domain/overflow を定義 | `append_chunk_samples` / `build_chunk_map`、`append_decoded_pcm_sample` / `decode_pcm_bytes`、関連 harness と専用 evidence | 選定した theorem lane、対応する Kani group、parser oracle と mutation。C3/C6 残件を含め overall を再評価 |

lease は候補であり本 worker は取得・dispatch しない。WAV/MP4 と AVI PCM が同じ conversion seam を触る場合や、matrix/boundary spec を同時更新する場合は Coordinator が直列化する。Lean 等の依存追加は Ask first のままである。

## AC14 と未対応

直接関係する boundary spec の「MP4 overall の判断待ち」「f32 NaN residual の形式未限定」「MP4-TABLE-005 overall NotRun」という古い記述を修正した。formal-verification.md に同じ判断への導線を追加した。

- 旧 `al274-closeout-evaluation/validate-closeout.mjs` と historical ledger は未変更。現行判定との同期・旧 validator の廃止/維持判断は Coordinator の別 slice に残す。
- historical reassessment の priority 2 WAV selective closure は PR #351 済み。本書の次 dispatch に再掲しない。
- docs index は Coordinator が統合時に整備する。
- AVI proof closure、controlled 89-member cost 再測定、Issue close は対象外。
- Runtime Verification、Formal Verification、Rust build/test は NotRun。docs/evidence-only のため追加実行していない。
- pstack の独立 swarm、Comment Sicko、cross-model trail review は未実施。Dispatch の「自分で行う・subagent 禁止」を優先した。独立レビュー結果を主張しない。

ローカル検証は [verification.md](./verification.md) に記録する。統合検証証拠は merge 後の main SHA に対する必須 CI を Coordinator が確認するまで NotRun とする。
