# MP4-PCM-EXTRACT-007 C1/C2 の任意長境界

C2 の独立モデルでは、任意の有限 entry 列に対する選択順、累積長、最初の error、既存 prefix 保存の帰納義務を検査する。Z3 に渡すのは空の base と任意の 1 step の反例照会である。帰納の合成は下記の論証で行う。C2 の Rust 接続と C1 の table→map は Required / NotRun を維持する。

## C2 のモデルと帰納

entry は decode order の `(offset: u64, size: u32, sd: u32)`。`sd_index` は任意の `u32` とする。入力長は `0..=u64::MAX`、entry 数と累積出力長は非負の数学的整数とする。source と既存出力 prefix は位置を引数に取る関数で表す。関数の値に制限を置かないため、全 `u8` を含む。source は全 step で共通とする。

| 帰納義務 | モデルの条件 |
| --- | --- |
| Base | 処理件数と出力長は 0。処理件数 0 の prefix は空で、entry が 0 件ならそのまま完了する。 |
| Skip | description が異なる entry は成功扱いで消費し、出力長と全 prefix 位置の値を保つ。offset overflow を含む任意の未選択 entry に適用する。 |
| Append | 選択 entry の `offset + size` が u64 と入力の両方に収まれば、処理件数を 1、出力長を `size` 増やす。既存 prefix を保存し、有効な source 位置と新しい suffix の位置は順序を保つ全単射になる。各位置の値は元の source と同一。空 range でも処理件数は進む。 |
| Error | 選択 entry の u64 加算 overflow が入力終端超過より優先する。現在位置で停止し、出力長と全 prefix 位置の値を保つ。任意の先行 entry が成功しているという帰納仮定から、記録した位置が最初の error になる。 |

`k` 件が成功したとき、出力長は先頭 `k` 件の選択 size の総和であり、全出力位置は選択 range の連結と一致する。Append で追加される位置は旧出力の終端から始まるので、重複・重なりのある input range も entry 順のまま連結される。次の成功 step は全ての先行 entry の成功と出力の不変条件を保ち、未処理件数 `entry-count - k` を 1 減らす。したがって有限列を処理すると、全件を消費するか最初の error で止まる。error 時に残る prefix は抽象状態であり、公開結果として返す値には含まれない。

Z3 は量化子なしの整数線形算術と位置関数（QF_UFLIA）で各義務を検査する。前述の帰納に必要な任意位置を自由定数で表す。entry 数による列挙や unwind はない。5 件目で出力が入力長を超える例は領域の witness である。Kani が 5 件を網羅したことや Rust の任意 byte alphabet に対する検査を示すものではない。

## C2 の production 接続に必要な条件

`extract_sample_bytes` は空の `Vec<u8>` を作り、`ChunkMap.samples` を順に走査する。接続の事前条件は、C1 の map が decode order に並び、C6 の呼出側が選択 index を渡し、`data` が全 step で同一であること。実際の `data.len()` は対象の `usize` で表現可能である。選択 entry の checked end が `data.len()` 以内なら、非負の start も end 以下なので `usize` に収まる。

`append_mp4_sample_bytes` の事後条件は、未選択時の無変更、選択成功時の slice 追加、選択失敗時の error 分類と無変更である。既存の range proof と有限形状の Kani prefix proof がこの接続を補完する。Rust 全域への接続には、`mp4_sample_byte_range` の固定幅演算・変換・診断写像、`extend_from_slice` の任意 prefix に対する事後条件、caller の `?` による最初の error での停止と部分結果の破棄を機械検査する必要がある。

有効 range の反復で累積長は入力長を超え得る。整数モデルは `size ≤ limit - out_len` を各成功 append の事前条件とすれば、更新後も `out_len ≤ limit` を保つことを検査する。実際の `Vec<u8>` では表現と capacity の上限（`isize::MAX` 以下）に加え allocation の成功が必要になる。入力 range の妥当性からこの事前条件が満たされることや allocation 成否は証明していない。

## C1 の production 接続に必要な条件

| 境界 | 次の証明に必要な条件 |
| --- | --- |
| `chunk_samples` | 空の offsets と空 run を受理する。非空時は 1 から始まる昇順の run、正の samples-per-chunk と description、offsets の chunk 数と一致する被覆を示す。末尾 sentinel `chunks as u32 + 1` の表現可能性を caller の入力境界に接続する。各成功 run は未被覆の chunk に進む。 |
| `append_chunk_samples` | chunk 内の開始 offset は chunk base と先行 sample size の和。各成功 step は cursor と tuple 数を 1 増やし、既存 tuple を保存する。size 0 でも cursor は進む。size 不足は push より先に判定し、push 後の checked add は最終 sample でも失敗し得る。overflow の内部部分状態を caller の成功結果に含めない。 |
| `build_chunk_map` | 空の map と cursor 0 から開始し、展開結果と offsets が同長であることを使って chunk 順を保つ。cursor が消費した size 数に等しく、map はその順序で連結した tuple 列になる。先行する run validation、最初の append error、余った size の末尾 error の優先順を示す。 |

C1 の任意長 multi-chunk、C2 の production 任意長接続、C5 production refinement は Required / NotRun。parser whole-call の symbolic proof、I/O、allocator、公開 API 全体 no-panic は既存の境界に従う。NaN の Accepted residual は既存仕様を適用する。実行と費用は [検証記録](verification.md)を参照。
