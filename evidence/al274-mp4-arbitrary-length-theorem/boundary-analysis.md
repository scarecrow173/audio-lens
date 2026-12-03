# MP4-PCM-EXTRACT-007 C1/C2/C5 の任意長証明境界

C5 の **sample index と frame/channel・wire window の算術対応**を第一 slice とする。既存の WSL2 Z3 で独立した整数モデルの反例不存在を確認した。モデル境界は Required / Pass（Theorem Proved）、Rust のループ・scalar・出力 prefix への任意長接続は Required / NotRun とする。C1 と C2 の任意長合成も Required / NotRun を維持する。

## 手法の比較

| 手法 | この slice で確認できること | 判定 |
| --- | --- | --- |
| Rust typestate / model test | 幅・channel の事前条件を型で表現し、生成入力で caller と独立 oracle を比較できる | typestate は Rust の乗算範囲や sequence invariant を証明しない。既存 parser oracle を補完証拠として維持する |
| Kani の構造的な 1 step | Rust の有限幅演算と具体的な helper の 1 回の遷移 | 既存 group は Vec shape と byte alphabet が有界。任意の prefix と caller の帰納仮定を表現するには別の abstraction と妥当性証明が必要。loop unwind の拡大には既知の cost cliff がある |
| 独立 SMT モデル | 可変のフレーム数と channel 数に対する整数の bounds と全単射、wire window の一致 | 既存 Z3 の補助実験を採用。query に列長 unwind はない。算術モデルの検査であり、Rust への refinement を検査するには別の証明が必要 |
| Lean 等での theorem | list の構造帰納、停止・prefix 保存、Rust の事前条件への接続補題 | 採否は未決定。今回の算術モデルを恒久依存や CI へ追加する判断は含まない |

## C5 — 算術モデルと production seam

`N` を byte 長、`W ∈ {1,2,3,4,8}` を sample width、`1 ≤ C ≤ 65535` を channel 数、`F ≥ 0` を frame 数とする。モデルは数学的整数で評価し、production の表現上限として `N ≤ 2^64−1` を置く。64-bit `usize` で表現可能な長さを含む。実際の slice 長はこの範囲内にある。入力 byte の値はモデルに現れない。

- `pcm_sample_width_value` の成功時の幅は上記集合に入る。`parse_mp4` は zero channel を decode より先に扱う。`pcm_decode_validation` の評価順は unsupported width → mid-sample → mid-frame。算術モデルは受理済みの `N % (C·W) = 0` から `F = N / (C·W)`、`N = F·C·W` を検査する。拒否時の分類は既存 C3 検証の領域である。
- `decode_pcm_bytes` の `sample_count = N / W = F·C` と `0..sample_count` を照合する。任意の反復 index `i` について `0 ≤ i·W < i·W+W ≤ N`、`i+1 ≤ sample_count`、`i·W+W = (i+1)·W` を検査する。`decode_pcm_sample_at` の乗算・加算の表現可能性と slice の範囲がこの不等式から従う。frame stride `C·W` も 1..=524280 に収まる。空入力のとき count は 0。
- frame `f` と channel `c` の有効座標に対して `i = f·C+c` を定義する。逆写像は `(i / C, i % C)`。両方向と各座標の範囲を検査する。Rust の一次元 offset と frame を先に配置する独立な式 `f·(C·W)+c·W` が一致し、双方の終点は同じ `W` を足した位置となる。
- ループの未証明 invariant は、反復 `k` の直前に `samples.len() = k` で、すべての `j < k` について `samples[j]` が座標 `(j/C,j%C)` に対応する scalar 結果であること。`append_decoded_pcm_sample` の `Vec::push` と C4 の dispatch を、空の base・成功 step・loop 終了へ接続する必要がある。NaN は C4 の数値分類契約で比較し、Accepted residual の sign/payload/quiet bit は維持する。

## C1/C2 — 次の証明に必要な境界

| 接続 | 独立モデルと caller の証明義務 | 検証状態 |
| --- | --- | --- |
| C1 table → map | chunk 番号を覆う `stsc` run を番号順に取り、各 chunk の `stsz` 区間を割り当てる。chunk 内のサンプルの開始 offset は chunk base + その chunk の先行 size の総和。各成功 step 後の cursor と出力長は消費した size 数に等しく、既出 tuple は保存される。ゼロ size は offset を進めず cursor は進む。run validation が sample mapping に先行し、step 内では size 不足 → tuple の内部追加 → checked offset addition → cursor 更新の順。overflow は最終 sample でも error になり、内部 tuple を含む部分 map は caller に返らない。残余 size は全 chunk の成功後に拒否する。 | Required / NotRun。run 末尾の `chunks as u32 + 1` の表現可能性、`per_chunk` と offsets の同長、cursor と checked add の保持、nested loop の終了の機械検査が残る。既存 multi-chunk は固定 shape または parser テスト。 |
| C2 選択 entry の順序付き連結 | 先頭 `k` entry のうち selected description の有効 range を decode order で連結した byte 列を prefix とする。空の base と skip / append / error を区別する。skip は range を計算しない。selected entry では u64 end の overflow → usize/入力終端境界 → slice append の順。最初の selected error の時点で prefix を変えず停止し、部分結果を返さない。重複・重なりや空 range があっても input offset で並べ替えない。 | Required / NotRun。任意 byte alphabet に対する pointwise prefix 保存・suffix の同一性、4+ entries、任意の entry walk と累積長の表現可能性は未証明。range が有効でも範囲の反復により累積長は入力 byte 長を超え得る。I/O と allocator 成否は証明対象外。 |

C1/C2/C5 をつなぐ parser whole-call、I/O と allocator、既存の Deferred 領域は従来の分類を維持する。検査コマンド、cost、mutation は [検証記録](verification.md) に記載する。
