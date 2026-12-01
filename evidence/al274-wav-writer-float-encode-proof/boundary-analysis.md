# WAV writer 浮動小数点スカラーの証明境界

## 製品契約と対象

WAV-PCM-CONV-007 のうち、`WavWriter::write_samples` が各サンプルで呼ぶ
`WavEncoding::encode_sample` の Float32 / Float64 分岐を対象とする。
両分岐を `f64 -> [u8; 4]` / `f64 -> [u8; 8]` の非公開関数に抽出し、
既存のキャストと little-endian 直列化をそのまま移す。proof はこの製品関数を
直接呼ぶ。`Vec` への追加、diagnostics、I/O、allocation は境界外とする。

- Float64 は算術変換を行わない。局所命題は `f64::from_bits` で与えたビット列と出力ワイヤのビット同一性であり、NaN パターンも入力から除かない。上流の演算や writer 全体で NaN の符号・ペイロードを保存する製品保証は追加しない。
- Float32 は非 NaN 入力を IEEE 754 roundTiesToEven で丸める。表現域の上端を越えて丸められた値は符号付き無限大、下端では subnormal または符号付きゼロとなる。入力の ±Inf と ±0 の符号も維持する。
- Float32 の NaN 入力では、出力の指数全 1 かつ仮数非ゼロだけを検査する。Rust の[浮動小数点キャスト](https://doc.rust-lang.org/reference/expressions/operator-expr.html#numeric-cast)と[NaN のビット規則](https://doc.rust-lang.org/std/primitive.f32.html#nan-bit-patterns)は、符号・ペイロード・quiet bit の一意な結果を保証しない。この分類をビット同一性とは呼ばず、NaN の個別ビットを保証する製品契約には変更しない。

## 入力領域と独立 oracle

候補は `wav_writer_float32_sample_exact` と `wav_writer_float64_sample_exact` の
2 本。各 proof は独立の任意 `u64` を `f64::from_bits` で解釈する。
`2^64` パターン全域を扱い、assume、入力除外、stub、ループは置かない。
Float32 の NaN 分岐と非 NaN 分岐は排他的で全域を覆う。初期案では実行単位を
これ以上分割しない。分割する場合も各領域の合併が全域となることが条件である。

両 oracle は、実際の出力 byte を位置ごとの 256 の累乗で合成する。
Float64 は合成結果を入力ビット列と照合し、Float32 は入力整数から計算した
符号・指数・仮数と照合する。
oracle は浮動小数点キャストや標準ライブラリの endian 変換を使わない。

Float32 の有限入力に対し、binary64 のバイアス付き指数を `E` とする。
`E < 873` は最小 binary32 subnormal の半分未満なので符号付きゼロに丸まる。
`873 <= E < 897` では、暗黙の先頭 1 を含む 53 bit 仮数を
`2^(926 - E)` で割り、binary32 の subnormal 単位に丸める。
`897 <= E <= 1150` では `2^29` で割り、24 bit 精度に丸める。
どちらも、余りが半単位を越える場合、または半単位と等しく商が奇数の場合だけ
商を 1 増やす。この加算の桁上がりが、最大 subnormal から最小 normal、
または最大有限値から無限大への遷移も表す。非 NaN で `E > 1150` の場合は
無限大になる。符号は絶対値の計算と分けて検査する。

## 検出能力と採用条件

Float32 / Float64 それぞれの製品関数で byte 順を反転する mutation を入れ、
対応する等式 assertion の反例を求める。適用前・適用後・復元後の SHA-256 を
保存し、復元後に元の byte 列で canonical lane を再実行する。

ここまでの保証範囲を変えずに、Kani の solver cost を先に計測する。
目標は 1 proof 5 分以内・4 GiB 未満、採用上限は 1 proof 10 分以内・
4 GiB 未満とする。採用には、raw `VERIFICATION:- SUCCESSFUL`、
mutation の `VERIFICATION:- FAILED`、byte-for-byte 復元、
復元後 canonical lane の Pass がすべて必要である。予算超過・環境不在・
未確定の反例は Pass にせず、runner の全件実行の意味も変えない。

## 未証明範囲

WAV-PCM-CONV-007 全体、Float32 の writer/decode における NaN の個別ビット、
Float64 writer 全体での NaN ペイロード・符号の保存、WAV-WRITER-009
（パラメータ・header・backpatch・padding）、frame interleaving、
Vec/sample loop 順序、reader/writer round-trip 合成、parser integration、
diagnostics、I/O、allocation、公開 API 全体の no-panic、MP4/AVI residual は
この局所証明の対象外である。既存の writer round-trip proptest は維持する。
