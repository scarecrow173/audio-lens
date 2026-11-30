# WAV writer の整数サンプル変換境界

## 製品契約と接続

`WavWriter::write_samples` が `WavEncoding::encode_sample` を呼ぶ。整数
3 分岐の変換とバイト生成だけを `encode_pcm_s16`、`encode_pcm_s24`、
`encode_pcm_s32` に抽出する。各関数は `f64` から固定長の `[u8; N]`
（N = 2、3、4）を返し、Vec、診断、I/O を扱わない。既存の変換式は
変えず、24 bit は従来どおり下位 3 byte を返す。

入力は正規化振幅ではなく native-scale `f64`。有限値は最寄り整数へ丸め、
ちょうど半整数ならゼロから遠い方を選ぶ。正負の飽和端点はそれぞれ
`2^(w-1)-1` と `-2^(w-1)`。`+Inf` と `-Inf` は各端点に飽和し、
NaN は Rust の整数 cast に従い 0 になる。正負のゼロと subnormal
も 0 になり、整数出力は入力のゼロ符号を保持しない。バイト列は幅
`w` の two's complement 表現を下位 byte から順に並べる。

## 候補 proof と独立 oracle

初回は `wav_writer_integer_sample_width16_exact` /
`wav_writer_integer_sample_width24_exact` /
`wav_writer_integer_sample_width32_exact` の 3 harness。各 harness は
任意の `u64` を `f64::from_bits` に渡す。全 `2^64` bit pattern が入力で、
`assume`、stub、ループ、入力軸の分割はない。

期待値は IEEE 754 binary64 の指数・仮数から整数部と 1/2 の位の bit を
求める。biased exponent が 1022 未満なら大きさは 1/2 未満、指数が
`1023+w-1` 以上なら丸め前から飽和域にある。中間領域では仮数を右へ
シフトし、最上位の捨て bit が 1 の場合にだけ整数部へ 1 を足す。
この判定は、ちょうど半整数も半整数より大きい端数も切り上げる。
中間領域から端点を越える場合は符号別の上限に収める。NaN は指数と
fraction から判別し、無限大は飽和分岐に含める。浮動小数点から整数への
cast、`round`、浮動小数点 `clamp`、`to_le_bytes` は oracle に使わない。実際の byte
を `1, 256, 65536, 16777216` の重みと最上位 byte の符号で再構成し、
期待する整数と比較する。この表現は幅内で一対一なので、等値は全 byte
と順序を確定する。

単一 proof が高コストなら、符号と指数の互いに排他的な領域を
候補とする。NaN/無限大・絶対値 1/2 未満・中間領域・飽和域の和集合
が全 bit pattern を覆うことを条件とし、代表値の抽出はしない。

## 採用条件と除外範囲

1 proof 当たり 5 分以内を目標、10 分以内かつ peak RSS 4 GiB 未満を
採用上限とする。候補単独の成功後、production の S24 byte 取り出し位置を
ずらし、整数値の照合 assertion が失敗することを確認する。変更前後の
SHA-256 を比較して原状復帰を確認し、復帰後にも全候補を実走する。

実測では、分割なしで 3 proof とも予算内に収まり、S24 mutation を検出し、
同一バイトへの復帰後に 3/3 Pass を確認した。条件と測定値は
[verification.md](verification.md) を参照する。

float writer encode と NaN payload/sign、WAV-WRITER-009、frame
interleaving、Vec writer loop、reader/writer round-trip 全体、parser、
診断、allocation、I/O、公開 API 全体の no-panic、MP4/AVI は対象外。
Ruviform の normalized f32 writer policy は native-scale f64 の oracle
として使用しない。
