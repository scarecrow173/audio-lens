# MP4 PCM decode validation/order proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 のうち、production `decode_pcm_bytes` が所有する mid-sample/mid-frame validation と、fixed small integer stream における wire byte 列から output sample 列への ordering/interleaving boundary である。本 slice は MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。PR では `Refs #274` を使い、Issue を close しない。

base は dispatch 時点に fetch した `origin/main` = `1ef0d4534afe8867f86d22343c26ce47a6ea266e` である。`git merge-base --is-ancestor 1ef0d4534afe8867f86d22343c26ce47a6ea266e origin/main` は exit 0 だった。探索 JSON `G:/repositry/audio-products/.devin/dispatch-specs/al274-formal-next.explore.json` は read-only で確認し、12 件の verification task と lease を照合した。run id は探索 JSON と Dispatch preamble のいずれにも明示されていないため、evidence では `unspecified` と記録する。

## 1. Property と製品リスク

MP4 の PCM payload は sample byte stream を sample width 単位へ区切り、frame 内では channel interleaving の順序を保って output sample 列へ写す必要がある。validation を誤ると、途中で切れた sample/frame を正常な音声として出力する、または正常入力を拒否する。ordering/interleaving を誤ると、左右 channel や frame 時系列が入れ替わり、container 構造は正しいのに音が壊れる。

この slice が所有する Property は次の 2 つである。

1. **MP4-PCM-EXTRACT-007e decode validation composition。** production `decode_pcm_bytes` が呼ぶ pure validation seam が、宣言した bounded representative domain で supported width、mid-sample、mid-frame の accept/reject exact complement と error precedence を満たす。
2. **MP4-PCM-EXTRACT-007f fixed small integer stream ordering/interleaving。** production `decode_pcm_bytes` が、2 channel・2 frame・8/16/24/32-bit integer の fixed small stream で、wire byte 列を sample index `frame * channels + channel` の output sample 列へ写す。各 sample の integer-scale value は independent oracle に一致する。

proptest、unit test、integration test は production integration と deterministic regression を担う。proof は parser integration、dynamic arbitrary length、3+ frame、3+ channel、float32/float64 conversion、multi-chunk table、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic を証明済みとみなさない。

## 2. 現行 production 契約の診断

実装前に `crates/al-media/src/mp4.rs` の production path を read-only で照合した。

- `decode_pcm_bytes` は先に `pcm_sample_width` で `(float,bits)` の supported width を解決する。unsupported width は `MediaError::input_unavailable("unsupported PCM width {bits}-bit float={float}")` であり、data length より先に評価される。
- supported width は integer 8/16/24/32 bit = 1/2/3/4 byte、float 32/64 bit = 4/8 byte である。
- data length が width の倍数でなければ `MediaError::malformed("PCM sample data ends mid-sample")`。
- さらに data length が `width * channels` の倍数でなければ `MediaError::malformed("PCM sample data ends mid-frame")`。
- `sample_rate` は decode validation に参加しない。zero sample rate は extraction selection 側の capability/malformed observation gate で扱われる。本 slice は decode seam の入力に含めない。
- `channels == 0` も extraction selection 側で decode へ進めないが、private `decode_pcm_bytes` 自体の現行 arithmetic では frame width が 0 になる。Rust `usize::is_multiple_of(0)` は左辺 0 のときだけ true であり、positive length は mid-frame になる。この private behavior を勝手に再定義しない。proof oracle は zero channel を explicit にモデル化する。
- conversion loop は validation 後に `data.chunks_exact(width)` を wire order のまま進み、integer では `decode_pcm_integer_sample` を呼んで `Vec<f64>` へ push する。frame/channel の入れ替えや time ordering の再配置は行わない。frame validation だけが channel interleaving の前提を検査する。
- error 文言、error 種別、sample format 判定、f64/native PCM precision、対応形式、正常/異常系の振る舞いは変更しない。

`pcm_supported_width` と `pcm_sample_width_value` の fixed scalar width/capability matrix は既存 `mp4_pcm_capability_width_exact` が所有する。本 slice はその保証を重複主張せず、production decode validation composition と stream ordering/interleaving を新たに接続する。

## 3. production seam と接続条件

proof は proof-only copy、production 置換、`cfg(kani)` による製品実装置換を作らない。実装では、現行 `decode_pcm_bytes` の先頭にある width/mid-sample/mid-frame 判定だけを private pure arithmetic/planning seam へ分解し、production `decode_pcm_bytes` がその seamを実際に呼ぶ。seamは allocation、I/O、diagnostic formatting、error 文言生成を持たない。`MediaError` への写像は shell に残し、文言と error 種別を現行どおりに保持する。

接続条件は次である。

- production `decode_pcm_bytes` が validation seamを最初に呼び、unsupported width → mid-sample → mid-frame の precedence を変えないこと。
- integer conversion loop が production `decode_pcm_integer_sample` を使うこと。1 sample の wire byte → integer-scale value 写像は既存 `mp4_pcm_integer_sample_width{8,16,24,32}_exact` が full symbolic byte storage で所有する。本 slice の stream proofは byte alphabetを限定し、scalar conversionの全 byte 域を重複主張しない。
- production extraction path は `build_chunk_map` → `extract_sample_bytes` → `decode_pcm_bytes` である。sample stream materialization/copy composition は既存 `mp4-pcm-stream-copy` group の boundary に留まり、本 slice はその後の decode validation/order だけを見る。
- `Vec` allocation と `Vec::push` 自体の allocator/標準ライブラリ invariant は証明対象外である。stream proof は fixed small input 上で production result vector の長さと内容を観測し、allocation一般や公開 API 全体 no-panic を主張しない。

## 4. validation proof の exact input domain

harness 名は `mp4_decode_pcm_validation_bounded_exact` とする。

### scalar axis

- `float`: full bool。
- `bits`: full u16。unsupported complement を含む。
- `channels`: full u16。`0`、small channel、large channelを同一 axis で扱う。
- `sample_rate`: decode seamの入力ではないため対象外。

### data length bounded representative domain

data length は任意長全域ではなく、width/channels から構成する 8 個の structural representative のいずれかとする。`w` は supported width matrix に一致する byte width、unsupported width の shape 構成時だけ `1` を使う。

| case | data length | 意図 |
| --- | --- | --- |
| 0 | `0` | empty stream。zero/nonzero channel の accept boundary |
| 1 | `1` | width > 1 で mid-sample、width 1 では sample-aligned |
| 2 | `w` | exact 1 sample。channel数によって mid-frame/accept が分かれる |
| 3 | `w + 1` | width > 1 で mid-sample。width 1 では 2 sample |
| 4 | `w * channels` | exact 1 frame。channels 0 では 0 |
| 5 | `w * (channels + 1)` | channels > 1 では frame-unaligned、channels 1 では 2 sample/2 frame相当、channels 0 では positive length |
| 6 | `w * channels * 2` | exact 2 frame。channels 0 では 0 |
| 7 | `w * channels * 2 + 1` | width > 1 では mid-sample、width 1 では sample-alignedだが frame alignmentは channels依存 |

selector は full u8 の下位 3 bitで 0..7 へ写像する exact reparameterizationであり、`kani::assume` は使わない。この domain は full scalar axis と組み合わせた finite structural domainであり、長さ全域や大容量 stream へ一般化しない。

### oracle と exact complement

independent oracle は production seamや `is_multiple_of` を写さず、width matrix、整数除算の余り、zero channel の explicit rule から次を構成する。

1. unsupported widthなら常に `UnsupportedWidth`。
2. supported widthで data lengthが widthで割り切れなければ `MidSample`。
3. widthで割り切れるが frame widthで割り切れなければ `MidFrame`。channels 0 では data length 0のみ frame-aligned、positive lengthは mid-frame。
4. 上記以外は `Accept(width)`。

oracleは error precedenceをこの順序で独立に決める。proofは actual/expected の equalityだけでなく、accept/reject variant complementと accept時 widthを確認する。任意長入力全般や、zero channelの公開API到達性を証明したとは読み替えない。

## 5. fixed small integer stream proof family

harness名は widthごとに次の4件とする。

- `mp4_decode_pcm_integer_stream_order_width8_bounded_exact`
- `mp4_decode_pcm_integer_stream_order_width16_bounded_exact`
- `mp4_decode_pcm_integer_stream_order_width24_bounded_exact`
- `mp4_decode_pcm_integer_stream_order_width32_bounded_exact`

width別 splitは solver cost と unwind boundを抑える structural splitであり、保証の弱体化ではない。各 proof は integerのみを対象にし、`float=false`、bitsはwidthに固定する。float32/float64 conversion bit-exactnessは対象外。

### stream shape domain

- channels: 2。
- frames: 2。
- sample数: `channels * frames` = 4。
- data length: `width * channels * frames`、最大16 byte (width32のとき)。

補助 probe では 1/2 channel・1/2 frame の shape selector を持つ構成が width8 でも 5 分時点で RSS 5.1 GiB を超え、設計予算を超過した。shape を dynamic symbolic から width ごとの fixed 2 channel/2 frame へ structural split するのは、入力 narrowing ではなく cost cliff に対する境界分解である。ordering/interleaving の代表境界は stereo 2 frame に固定し、1 channel/mono shape や他の frame 数は未証明 scope に残す。
- endianness: full bool。
- signed/unsigned-offset: full bool。
- sample_rate: 48000固定。decode validationには参加せず、capability gateは対象外。
- wire byte content: symbolic selectorの下位3 bitを `{0x00,0x01,0x7f,0x80,0xfe,0xff,0x55,0xaa}` の representative alphabetへ写像する。alphabetは符号端、zero center、positive/negative、交互bit patternを含む。任意byte全組合せは既存 scalar conversion proofの領域であり、本 proofは ordering/interleaving compositionに限定する。
- width32以外でも固定16 byte storageを作るが、実際に観測されるのは `width * channels * frames` byteまでである。 trailing storage は sliceの外なので exact reparameterizationである。

### oracle と interleaving semantics

oracleは productionの `chunks_exact` loopや `decode_pcm_integer_sample`を写さない。frame index `f`、channel index `c`から output sample index `f * channels + c` を独立に構成し、その sampleの wire byte開始位置を `sample_index * width` とする。各 sampleのexpected integer-scale valueは、endianness、sign/unsigned offset、byte weightを別形で構成する independent arithmeticから計算する。

production `decode_pcm_bytes`の `Ok` resultについて、output vector lengthが `channels * frames` に一致し、各 output indexの値が oracleに一致することを確認する。比較は固定位置へ分解し、slice equalityや可変長memcmpに依存しない。`kani::assume`、fmt/alloc/IO stub、proof-only copy、unwinding assertion無効化は使わない。

カバーしないのは 3+ frame、3+ channel、17+ byte stream、dynamic arbitrary length、float conversion、NaN/Infinity、複数sample table entryに跨るstream、parser integration、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panicである。

## 6. runner groupと予算

runnerの `mp4-pcm-decode` groupは次の5 proofを選択する。

1. `mp4_decode_pcm_validation_bounded_exact`
2. `mp4_decode_pcm_integer_stream_order_width8_bounded_exact`
3. `mp4_decode_pcm_integer_stream_order_width16_bounded_exact`
4. `mp4_decode_pcm_integer_stream_order_width24_bounded_exact`
5. `mp4_decode_pcm_integer_stream_order_width32_bounded_exact`

実装後の registry総数は68件、canonical local proofは49件、legacy inventoryは19件のままとする。matrix validator、runner、`mise.toml`、formal spec、verify skillの件数・group名・再実行方法をこの実装へ同期する。

既存の env-detect、WSL mirror、per-harness sequential execution、timeout semantics、elapsed ms、raw log、`/usr/bin/time -v` max RSS、verdict schema、fail-closed、group/subset排他、既定全件挙動は変えない。legacy timeout proofを含む全件 laneはこのsliceの必須検証にしない。

実用予算は1 proof 600秒以内・peak RSS 4 GiB未満、選択再実行10〜20分である。予算を超える場合は入力構造やoracleを弱めず、validation/orderをさらに structural splitするか、width/shapeを小さい seamへ分解するか、Required NotRun evidenceで止める。timeout/resource abortはFail/PassではなくNotRun evidenceとして記録する。

## 7. mutation plan

primary mutationは production validation seamの frame strideを `width * channels` から `width` へ壊す変更である。これは frame-unaligned inputを acceptするため、validation accept/reject complementを直接壊す。期待は `mp4-pcm-decode` lane exit 1、verdict `fail`、少なくとも `mp4_decode_pcm_validation_bounded_exact` で `VERIFICATION:- FAILED` である。stream ordering proofは aligned inputだけを使うため、このmutationを検出しないことがあるが、無関係 proofのPassは検出証拠に使わない。

diagnostic-only mutation、runner error、harness compile error、別proofだけの失敗は検出証拠にしない。確認後は保存した byte-for-byte copyで完全 revertし、hash/cmpを記録して post-revert canonical laneを再実行する。post-revert evidenceをcanonical evidenceとする。

## 8. behavior preservation regression

lease内の `crates/al-media/src/mp4.rs` inline testに、少なくとも次を追加する。

- unsupported widthが length errorより先に返ること。
- mid-sampleがmid-frameより先に返ること。
- supported width/channelsの accept、mid-sample、mid-frame representative。
- zero channelの現行 private behavior（empty accept、positive length mid-frame）が変わらないこと。
- 2 channel/2 frameの integer streamで wire byte順、frame-major/channel-fastest sample index、endianness、signed/unsigned offsetが維持されること。

`crates/al-media/tests/`はlease外なので変更しない。proptest/unit testは弱めない。

## 9. 未証明領域

このsliceで証明しない residual NotRun scopeは次である。

- MP4-PCM-EXTRACT-007 Property全体のPass。
- 任意長 data、3+ frame、3+ channel、17+ byte stream、任意 byte alphabet、multi-chunk end-to-end materialization、4+ entry stream-copy。
- float32/float64 conversion bit-exactness、NaN/Infinity。
- parser integration、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic。
- WAV/AVI residual proof、完全な旧新cost matrix、runner/Daily tactical redesign、Lean adoption、Issue close。

## 10. RF還元判定

汎用化できる検証支援やPCM validation/conversion seamが見つかった場合でも、本sliceではRuviform側ファイルやIssueを変更・起票しない。候補と理由はPR本文と完了報告でCoordinatorへ渡す。既存 ruviform#1015はClosedであり、重複起票はしない。実装前時点では新規RF還元対象を確定していない。


## 10. 実測に基づく boundary 確定

2026-11-30 の canonical lane は 5 proof すべて Pass、合計 84.794 s、最大観測 RSS 507316 KiB だった。post-revert lane も 5 proof すべて Pass、合計 89.121 s、最大観測 RSS 507660 KiB だった。mutation lane は frame stride を `width` へ縮めた変更を validation proof が `VERIFICATION:- FAILED` で検出した。stream ordering proof は aligned inputだけを使うためこの mutationを検出せず Pass したが、これは無関係 proof の Passであり検出証拠には使わない。

初期の 1/2 channel・1/2 frame symbolic shape probe は width8 で 5 分時点に RSS 5.1 GiB を超えたため abort した。これは製品反例ではなく solver resource boundaryである。fixed stereo/two-frame への structural split は proof の対象 boundary を明示的に分けるものであり、mono、3+ channel、1/3+ frame、任意長 stream の保証へ転用しない。
