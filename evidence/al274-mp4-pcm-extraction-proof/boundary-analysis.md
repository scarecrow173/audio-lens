# MP4 PCM scalar extraction / integer conversion proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 のうち、solver/memory boundary を避けた最初の scalar/fixed-width subboundary である。本 slice は MP4-PCM-EXTRACT-007 全体の Pass 化ではない。dynamic Vec concatenation、複数 sample ordering/copy、float conversion、frame alignment/interleaving、parser integration、compressed codec semantics、multi-chunk end-to-end materialization は証明しない。

Dispatch Spec に転記された slice design を operative input とし、行番号・既存実装は dispatch base `1425a28ee25b131019886c2d200f387c385845e8` の実コードで再確認した。

## 1. Property と製品リスク

MP4 PCM extraction は sample table が決めた file offset/size から payload byte を切り出し、codec declaration が決めた endianness/sign/width に従って integer PCM を integer-scale `f64` へ写す。ここを誤ると、別 sample や file 外の byte を音声として扱う、offset overflow を wrapped position として扱う、 endianness や sign extension を取り違える、unsigned PCM の center offset を失う、または 24-bit PCM の符号拡張を壊す。

この slice が所有する Property は次の 2 つである。

1. **MP4-PCM-EXTRACT-007a sample byte range decision。** production `extract_sample_bytes` が使う 1 sample の `(offset, size, data_len)` 判定について、full `u64` sample offset、full `u32` sample size、full `usize` data length に対し、`offset + size` overflow、`end <= data.len`、`usize` range 写像の exact accept/reject complement を証明する。
2. **MP4-PCM-EXTRACT-007b integer scalar conversion。** production `decode_pcm_bytes` の integer conversion が使う 1 sample fixed-width conversion について、8/16/24/32-bit、LE/BE、signed/unsigned-offset の wire byte → integer-scale value 写像を独立 oracle と exact に照合する。

proptest、unit test、integration test は production integration と deterministic regression を担う。proof は parser integration、複数 sample、payload concatenation、frame/channel interleaving、float conversion、compressed codec、diagnostics、I/O、allocation、公開 API 全体 no-panic を証明済みとみなさない。

## 2. production seam と接続条件

proof harness は production scalar seam を直接呼ぶ。proof-only implementation として range 判定や byte conversion を複製しない。

採用した production seam は次である。

- `mp4_sample_byte_range(offset, size, data_len)`。`extract_sample_bytes` の inline range 判定を behavior-preserving に抽出し、range error kind を overflow / extends-past-end に分類する。`extract_sample_bytes` はこの seam の結果を既存どおり `MediaError::Malformed` の同じ文言へ写像し、一致した range の byte だけを連結する。
- `decode_pcm_integer_sample(bytes, signed, big_endian, bits)`。`decode_pcm_bytes` の integer branch から 1 sample の fixed-width conversion を抽出する。`decode_pcm_bytes` は width/frame validation と Vec accumulation を保持し、各 `chunks_exact(width)` の 1 sample をこの seam へ渡す。

production 接続条件は次である。

- sample table locating は既存の `build_chunk_map` boundary に留まる。本 slice はその output `(offset, size, sd)` が既に得られた後の range 判定だけを検証する。
- codec declaration/capability は既存の MP4-PCM-DECL-006 boundary に留まる。本 slice は `layout.bits`/`signed`/`big_endian` が既に得られた後の integer conversion だけを検証する。
- extraction の sample filtering、複数 sample iteration、`Vec` concatenation、conversion の mid-sample/mid-frame validation、channel/frame semantics、parser integration は proof の外である。

## 3. exact input domain と proof family

### 3.1 sample byte range proof

proof `mp4_sample_byte_range_exact` は次の full scalar domain を対象にする。

- sample offset: full `u64`
- sample size: full `u32`
- data length: full `usize`

`kani::assume` は置かない。独立 oracle は `u128` へ拡張した `offset + size` を使い、次を exact に判定する。

- `end_wide > u64::MAX` なら overflow reject。
- `end_wide <= u64::MAX` でも `usize` に写せない、または `end > data_len` なら extends-past-end reject。
- それ以外は accept であり、返る range は `offset..end` に等しい。

`usize` と `u64` の幅関係を暗黙に仮定しない。oracle は `usize::MAX` を `u128` へ widened して表現可能域を判定する。

### 3.2 integer scalar conversion proof family

integer conversion は bit width ごとに structural split し、4 proof とする。

- `mp4_pcm_integer_sample_width8_exact`
- `mp4_pcm_integer_sample_width16_exact`
- `mp4_pcm_integer_sample_width24_exact`
- `mp4_pcm_integer_sample_width32_exact`

各 proof は fixed symbolic byte storage を持ち、当該 width の先頭 byte 列だけを conversion へ渡す。endianness (`big_endian`) と signedness (`signed`) は full bool symbolic とする。width split の union は 8/16/24/32-bit × LE/BE × signed/unsigned-offset の 16 組合せを覆う。`kani::assume` は置かない。

独立 oracle は production の shift/sign-extension 式を写さない。wire byte を positional weight `256^i` の整数和として `u128` で再構成し、signed では最上位 bit を見て `2^bits` を引く二補数 oracle、unsigned-offset では `2^(bits-1)` を引く offset oracle で integer-scale value を計算する。production seam の出力と exact に一致することを検査する。

## 4. solver/memory boundary と boundary 決定

PR #304 の記録では、multi-chunk end-to-end materialization は direct proof が 8.7〜20.4 GiB 級へ達し、len2/chunks3 validation でも 2.60 GiB / 146 s に達した。本 slice はその境界を拡張しない。dynamic `Vec`、複数 sample、table expansion、payload copy を symbolic input に入れず、range 判定と fixed-width scalar conversion だけを対象にする。

integer conversion の `f64` 出力 exactness は未実測である。600 秒・4 GiB に収まらない場合は、oracle や入力領域を弱めず、byte→raw integer と raw integer→signed/unsigned-offset integer のさらに小さい scalar step へ分解するか、Required NotRun として evidence を残す。timeout/memory failure を Pass にしない。

## 5. 健全性条件

- `kani::assume` は置かない。
- fmt/alloc/IO stub、proof 専用の production 置換、function contract は使わない。
- unwinding assertions は canonical invocation で有効なままとする。
- input narrowing ではなく fixed-width structural split、production seam extraction、explicit residual NotRun で cost を扱う。
- timeout/resource abort は製品反例と混同しない。raw log、RSS、中止理由を残す。

## 6. runner と予算

runner の `mp4-pcm-extraction` group は range decision 1 proof と integer scalar conversion 4 proofの計 5 proof を選択する。registry 総数は 61 件である。既存 env-detect、WSL mirror、per-harness sequential execution、timeout semantics、elapsed ms、raw log、`/usr/bin/time -v` max RSS、verdict schema、fail-closed、group/subset 排他、既定全件挙動は変えない。

`AL_KANI_TIMEOUT_MS=600000` を canonical budget とし、1 proof 10 分以内・ピーク RSS 4 GiB 未満を設計予算とする。legacy timeout proof を含む全件 lane はこの slice の必須検証にしない。

## 7. mutation plan

Able to Fail 証拠として、proof oracle が検出すべき production semantics を一時的に壊す semantic mutation を行う。実施する mutation は integer conversion の unsigned centering subtraction を除去する mutationである。予備候補は sample byte range の overflow reject を wrapping 化する mutationである。期待は `mp4-pcm-extraction` lane が exit 1 / verdict `fail` / 少なくとも 1 件の対象 proof で `VERIFICATION:- FAILED` になることである。diagnostic-only mutation、runner error、harness compile error、無関係 proof だけの失敗は検出証拠にしない。確認後は保存した byte-for-byte copy で復元し、hash と `cmp` が一致することを確認して post-revert canonical lane を再実行する。

## 8. 未証明領域

この slice で証明しない residual NotRun scope は次である。

- dynamic `Vec` concatenation、複数 sample ordering/copy、payload concatenation、frame/channel alignment/interleaving、3 件以上 sample、任意長 payload copy
- float32/float64 conversion、NaN/Infinity、compressed codec semantics
- multi-chunk end-to-end materialization、`spc` 3/4、`sizes` len 3/4、3+ samples、`stts`/`ctts`、parser integration、compressed codec semantics
- sample table box parser completeness、diagnostics、I/O、allocation、公開 API 全体 no-panic
- WAV residual、AVI residual、shared PCM conversion seam の cross-format 再設計、Lean/runner tactical redesign、legacy proof retirement、完全 cost matrix

## 9. RF 還元判定

fixed-width PCM byte conversion は形式的には reusable な候補だが、現行 Ruviform 側には byte decode helper の責務がなく、AudioLens の WAV pre-normalization integer-scale contract に結び付く。本 slice では Ruviform 側ファイルや Issue を変更しない。実装後に真に reusable な契約が独立していると判明した場合は、重複実装で隠さず RF issue 候補として報告する。
