# MP4-TABLE-005 residual proof boundary analysis

## 目的

MP4-TABLE-005 residual closure の第一 sliceとして、stts/ctts time accumulation、spc 3/4、sizes len 3/4、3+ sample/chunk/stsc entry、multi-chunk end-to-end、parser integration oracle のうち、Kani で実用的に闭じられる範囲を閉じる。Property overall Pass や公開 API 全体 no-panic を主張しない。

## 採用した seam 分割

| seam | production 対象 | 証明するもの | 明示的に除外するもの |
| --- | --- | --- | --- |
| time accumulation | `dts_series` / `cts_series` / `pts_series` | 4 run entry・counts `[0,2,1,3]` の DTS/CTS 展開。DTS は full `i64` delta の内部関数 superdomain で逐次 checked accumulation と overflow exact complement。PTS は同長 3 sample で full `i64` 入力の checked addition exact complement | 任意長 run table、stts parser が実際に生成する u32 非負 domain に限った full integer table、allocation/I/O/diagnostic |
| stsc finite shape | `chunk_samples` | 3 stsc entry・4 chunk、first/spc shape `[(1,1),(2,2),(3,1)]`、full u32 sample-description index の valid/invalid complement と per-chunk expansion | first/spc の全 integer combination、5+ entry/chunk、任意長 expansion |
| append finite shapes | `append_chunk_samples` | `(spc,sizes.len)` = `(3,3),(3,4),(4,3),(4,4)`。full u32 size・full u64 offset・full u32 sd、offset overflow exact complement、push/idx progress | spc 5+、sizes len 5+、任意長 stream、caller が保持する Vec の長さ invariant |
| multi-chunk composition | `build_chunk_map` | 3 stsc entry・4 chunk・5 sample・fixed assignment `[1,2,1,1]`。u8 bounded size/chunk offset。chunk boundary ごとの offset accumulation と sample ordering。full-width overflow exact complement は append seam に分離 | 任意長/全 integer table、5+ sample/chunk、stsd integration、PCM conversion |
| parser integration oracle | `decode_mp4` + synthetic writer | 3 stts/ctts/stsc entry、4 chunk、5 sample、variable sample sizes の実 MP4 で DTS/PTS、packet lengths、PCM byte ordering を観測 | Kani による parser whole-call proof、全 codec、diagnostics、I/O、allocation、公開 API 全体 no-panic |

`pts_series` は parser inline の計算を behavior-preserving に抽出した production seam である。`cts_series` / `pts_series` は iterator pipeline ではなく明示 loop に揃えた。`cts_series` は合計 count に対して capacity を確保し、出力列・error contract・ allocation failure の公開契約を変えない。これは製品契約の変更ではなく、Kani が展開する iterator adapter を減らす verifiability refactor である。

## Cost cliff と回避

初期 trial では、iterator pipeline 版 `pts_series` の len 3 proof が Pass だったが 88.689 s・3,222,860 KiB を要し、4 GiB 設計上限に近かった。明示 loop 版では同じ proof が 9.745 s・382,016 KiB で Pass した。さらに full u32 size/full u64 offset を持つ direct multi-chunk composition trial は Pass でも 142.354 s・8,515,780 KiB を要し、4 GiB 設計上限を超えたため canonical proof とはしない。end-to-end composition は u8 bounded scalar に狭め、full-width overflow exact complement は append seam に残す seam 分割とした。

## 接続条件

- parser は `stts`/`ctts` の declared count を file length で制限し、`stsz` count と一致することを確認してから table を使う。
- `pts_series` の proof は同長入力だけを対象にする。長さ一致は parser 側の既存検査が caller precondition として保証する。
- `build_chunk_map` は `chunk_samples` と `append_chunk_samples` を production path で呼ぶ。proof-only の写しは使わない。
- parser integration oracle は synthetic writer 経由の実 `decode_mp4` で接続を観測するが、これは Kani proof の代替ではなく補完保証である。

## 残る NotRun / 未証明領域

- 任意長・full integer sample table の termination/accumulation invariant。
- stsc first/spc の全 integer combination、5+ entry/chunk、spc 5+、sizes len 5+。
- stsd/sample-description correspondence、PCM extraction/conversion、compressed codec semantics。
- parser whole-call、diagnostics、I/O、allocation、公開 API 全体 no-panic の symbolic proof。

これらは本 slice で Pass としない。任意長 invariant が Required のまま必要なら、Kani の bounded composition ではなく Lean 等の採否を別途判断する。
