# AVI-PCM-005 の WAVEFORMATEX 接続境界

`decode_layout` は音声を要求したときに `decode_first_avi_audio` を呼ぶ。
この関数は最初の `auds` を選び、同じ index の `wb` を mux 順に連結し、
非空時にその stream の `strf` と連結結果を `decode_waveformatex` へ渡す。
音声 stream がない場合は `None`、連結結果が空なら `strf` を検査する前に
`InputUnavailable` を返す。公開側の表示文言、型付き failure、音声非要求時の
bypass は `decode_layout` が扱う。

| Harness | 選択する領域 | 独立 oracle |
| --- | --- | --- |
| `avi_audio_integer_conversion_bounded_exact` | mono 8 kHz の U8/S16/S24/S32 それぞれで、1 sample の全 wire bit pattern。最初の audio index は 0 または 1 | wire 値を unsigned で読み、U8 の midpoint または signed 幅の modulus を引く。変換した f64 の bit、宣言、出力 sample 数を確認 |
| `avi_audio_float_conversion_bounded_exact` | 同じ stream 形状で IEEE float32/64 の +0、−0、+1.5、−2.5 | それぞれの期待 f64 bit を固定し、符号付きゼロを含めて照合 |
| `avi_audio_decode_precedence_bounded_exact` | 空の `strf` を持つ1 stream（`vids`/`auds`）と、`wb` なし／空の `wb` 1個の直積 | 音声なしは `None`。音声ありは不正な `strf` を検査する前に `InputUnavailable` |

成功領域は2 stream・4 packet。選択 stream の sample を先頭1 byteで
分割し、間に他 stream の `wb` と選択 stream の `zz` を置く。
U8 は後半の `wb` が空になる。index 0 の場合は次の `auds` に
不正な宣言を置き、index 1 の場合は前の `vids` に不正な宣言を置く。
`strf` は16 byte。成功領域は幅と stream 位置を構造的に分岐する。
異常領域は有限ケースの selector のみ symbolic とする。短い宣言と
非空 payload を含めた領域、宣言種別・packet・stream の直積は予算内に
完了しなかった。
全 selector は値を列挙するか剰余で全射にし、`assume`、stub、unwinding
assertion の無効化は使わない。Runner timeout は600000 ms/proof、
設計予算は各600秒かつピーク RSS 4 GiB 未満。

既存の [wb 連結 proof](../al274-avi-wb-concatenation-proof/boundary-analysis.md)
は3 stream・3 packet の選択と順序を網羅する。ここで固定した packet
配置は、実 decoder まで同じ選択で届くことを調べるために使う。
[WAV scalar proof](../al274-wav-pcm-conversion-proof/) と
[WAV float proof](../al274-wav-float-conversion-proof/) の結果は
AVI の判定へ転記しない。

公開 `decode_avi` 経由の deterministic test は、利用可能な後続音声があっても
先頭の音声を保持すること、音声 failure の型と文言、video/timing の保持を確認する。
未対応 encoding と不正 layout が同時にあるときの優先、不正 block align と
mid-frame の優先も固定ケースで照合する。
複数 channel/frame、float 全域（NaN を含む）、任意長 `strf` と
非空 payload の error precedence の形式的検証は **NotRun**。
任意長 copy、一般の dynamic Vec、walker と
動的 parser/decoder の合成、whole-call symbolic proof は **Deferred**。
AVI-PCM-005 の Property overall は **NotRun** を維持する。
