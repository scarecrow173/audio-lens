# MP4 PCM float scalar conversion の証明境界

## 必要保証と実装接続

MP4-PCM-EXTRACT-007 のうち、指定されたバイト順で浮動小数点サンプルを一つ読み、精度を失わず `f64` にする処理を対象とする。`decode_pcm_bytes` は既存の width と frame の validation を通過した後、4 または 8 バイトの slice を配列へ変換する。その後の既存の `from_*_bytes` と `f64::from` の式だけを private scalar helper へ移し、製品と proof の両方から同じ関数を呼ぶ。validation、slice の切り出し、sample loop、`Vec`、format label と診断は移さない。

| Harness | 入力領域 | 主張 |
| --- | --- | --- |
| `mp4_pcm_float32_sample_exact` | `[u8; 4] × bool` の全 `2^33` 通り | 非 NaN の全入力で IEEE 754 binary32 → binary64 の結果ビットと一致する。NaN の全入力では出力が NaN であることのみを主張する。 |
| `mp4_pcm_float64_sample_exact` | `[u8; 8] × bool` の全 `2^65` 通り | endian に従って復元した binary64 の wire bits と出力 bits が一致する。NaN の sign、payload、quiet bit も含む。 |

各幅に一つの harness を置き、`false` = little-endian、`true` = big-endian の両方を各 harness に含める。入力領域の分割、assume、stub、製品式の proof 専用置換はない。NaN と非 NaN は assertion の分岐であり、入力除外ではない。

Rust の [`f32` の NaN 規則](https://doc.rust-lang.org/std/primitive.f32.html#nan-bit-patterns)では、float cast が NaN の sign、payload、quiet bit を固定する契約はない。一方、binary64 の `from_*_bytes` と `to_bits` は算術を行わず、ビットを保存する。既存 MP4 decode の widening と native 精度を維持し、f32 NaN のビット保存は新たな製品契約にも証明条件にも加えない。

## 独立 oracle と検出確認

wire bits は各バイトに endian に応じた桁重みを与えて整数として組み立てる。binary32 は sign、指数、fraction を整数で抽出する。正規数の指数 bias 差は 896、fraction の桁差は 29。非正規数の最高位を `h` とすると値の指数は `h - 149`、binary64 の biased exponent は `h + 874` になる。符号付きゼロと無限大は別に構成する。NaN は入力・出力間の payload を比較せず、出力の指数が全 1 で fraction が非ゼロかを確認する。

mutation は製品 helper の big-endian 分岐を幅ごとに little-endian へ置換する。oracle は変えず、両 proof の `VERIFICATION:- FAILED` と失敗 assertion を確認する。元のバイト列を復元し、SHA-256 の一致と post-revert lane の成功を確認する。native 回帰は `decode_pcm_bytes` からの接続、format label と精度を確認する。

## 採用条件と未証明領域

各 harness と選択 lane に 600 秒以内、観測 peak RSS に 4 GiB 未満を採用条件とする。まず正式 registry 外の試行で raw success、時間、RSS を確認し、その後 mutation・復元・再成功が揃った場合だけ正式 group へ登録する。timeout、OOM、測定不能、環境不足は採用条件を満たさない。3 entry stream-copy の既測定 259.420 s / 3,526,920 KiB と異なり、この試行には可変長コピーも allocation も含めない。

この局所証明は f32 NaN payload/sign/quiet bit、writer NaN bit 保存、WAV-WRITER-009、float frame alignment/interleaving、4 entry 以上、任意長 Vec/stream、multi-chunk、MP4 table/stts/ctts、parser integration、compressed codec、診断、I/O、allocation、公開 API 全体 no-panic、AVI residual を証明しない。既存の writer/reader round-trip、partial ingest、corruption proptest は変更せず、独立した回帰保証として扱う。Ruviform に新たな共通契約を要求しない。

登録前の実走は 2/2 成功、合計 17.776 s、最大 320,652 KiB。両 mutation の失敗、バイト単位の復元、復元後 2/2 成功を確認したため、入力分割や runner の実行戦術変更を加えずに採用した。[検証結果](verification.md)。
