# MP4 PCM float stream ordering の検証境界

MP4-PCM-EXTRACT-007 の C4/C5 のうち、浮動小数点 PCM の幅別 dispatch と固定形状の順序を検査する。フレームや左右チャンネルが入れ替わると、PCM が正常に復号されても時系列やチャンネル別の解析結果が誤る。

## 対象と接続条件

production `decode_pcm_bytes` を直接呼ぶ。関数は `pcm_decode_validation` の受理幅で `chunks_exact` を前から走査し、幅 4 または 8 の配列を対応する float helper に渡し、結果を `Vec<f64>` に追加する。フレームとチャンネルの順序は入力に由来し、ループは並べ替えない。既存の `mp4_pcm_float32_sample_exact` と `mp4_pcm_float64_sample_exact` が helper 単体で全 wire bits と両 endian の変換を検証する。前者は非 NaN の widened bit 同一性と NaN 分類、後者は NaN を含む wire bit 同一性を担う。本 slice では、受理された入力での dispatch と順序を production 経路で検査し、全域 scalar proof の保証を置き換えない。

## 入力領域と命題

| 軸 | 領域 |
| --- | --- |
| 宣言 | `float = true`、`signed = true`、`channels = 2`、`sample_rate = 48000` |
| 幅と長さ | float32 は 4 byte × 4 sample = 16 byte、float64 は 8 byte × 4 sample = 32 byte |
| 順序 | 2 frame、各 frame に 2 channel。`big_endian` は全 `bool` |
| バイト | 各位置が独立に `{00, 01, 7f, 80, fe, ff, 55, aa}` のいずれか |

各バイトは独立した symbolic selector の下位 3 bit から構成する。全組合せは幅ごとに `2 × 8^16` と `2 × 8^32`。`assume`、NaN 除外、stub、proof 用の production 置換は使わない。alphabet は各位置を区別でき、両 endian・両幅で符号付きゼロ、subnormal、normal、NaN を作れる。無限大は float32 の領域に含むが、float64 では `f0` が alphabet にないため stream の領域外であり、既存の全域 scalar proof が扱う。異なる NaN 同士や同値のサンプル同士は出力から区別しない。

両幅で受理、4 sample、対応する Float32/Float64 ラベルを要求する。検査する出力は `(frame, channel) = (0,0), (0,1), (1,0), (1,1)` に対して `i = frame * 2 + channel` の位置で、wire 上の `i * width` から始まる 1 scalar の変換結果と一致すること。非 NaN は f64 の bit 同一性を、NaN はその位置での分類だけを要求する。NaN の sign/payload/quiet bit や、分類が等しい NaN 間の個体識別は命題に含めない。

oracle は frame/channel 座標から期待する出力 index と開始 offset を算出し、wire byte を整数の桁へ組み立てる。期待する f32 非 NaN の widening は既存 scalar proof の符号・指数・仮数に基づく整数 oracle を使う。f64 は組み立てた wire bits を期待値とする。production の `chunks_exact`、`from_*_bytes` による浮動小数点変換、float helper は oracle から呼ばない。

Kani の実行単位は `mp4_decode_pcm_float_stream_order_width32_bounded_exact` と `mp4_decode_pcm_float_stream_order_width64_bounded_exact` の 2 件。幅で互いに素な分割とし、両 endian・全バイト組合せ・四座標を各幅で覆う。production の反復は 4 回、oracle の整数組み立ては幅回までとし、終了確認を含む unwind bound を幅 32/64 でそれぞれ 5/9 とする。任意長 prefix の帰納法は含まない。

## 検出能力と採用予算

primary mutation は production の float 分岐でのみ、出力への追加順を wire sample の逆順に変える。幅ごとの値・分類 assertion で失敗を検出する。compile error や既存 proof の失敗は検出証拠としない。実行前に保存したバイト列を戻し、SHA-256 と `cmp` を照合して canonical lane を再実行する。

採用条件は各 proof 600 秒以内、最大 RSS 4,194,304 KiB 未満、unwinding assertions 有効のまま成功すること。実測は raw log および ledger に記録し、未計測は合格としない。3 entry/10 byte の stream-copy proof の前例（259.420 秒、3,526,920 KiB）を踏まえ、この形状を動的な Vec や extraction へ拡張しない。予算を満たせない場合は同じ領域・命題を維持する分割を検討し、それでも未達なら canonical に採用しない。

## 残余

MP4-PCM-EXTRACT-007 全体は NotRun のまま。C1/C2 の任意長 chunk-map/stream-copy、multi-chunk、mono/3+ channel、1/3+ frame、任意長 Vec/stream、parser integration/C6、compressed codec semantics、診断、I/O、allocation、公開 API 全体 no-panic は未証明。f32 NaN の bit 同一性は既存の Accepted residual のまま維持する。AVI residual、MP4-TABLE-005 closure、WAV-FMT-005、WAV-WRITER-009、Property/pack 完全 cost matrix、legacy proof の退役、runner/Daily CI と文書責務の再構成は別作業。
