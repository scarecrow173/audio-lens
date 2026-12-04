# MP4-PCM-EXTRACT-007 C1 table→map の任意長境界

C1 の独立モデルでは、任意の有限 run/chunk/sample 列に対する table→map invariant の帰納義務を検査する。Z3 に渡すのは、stsc run 展開の base/step、chunk 内 sample append の base/step、table 全体の exhaustion へつなぐ線形算術である。列長で unwind しない。モデルは Required / Pass（Model）とするが、production Rust の任意長接続は Required / NotRun のままである。

## モデルと入力領域

対象 artifact は [c1-table-map.smt2](c1-table-map.smt2)、checker は [check-c1-table-map.sh](check-c1-table-map.sh) である。既存 WSL2 Z3 5.3.3 で QF_UFLIA の反例照会を行う。u64/u32 の上限は数学的整数の区間として表し、位置・cursor・長さは負でない整数とする。sample byte 値、I/O、allocator、診断文字列はモデルに入れない。

stsc 側の成功領域は、chunk 数を `chunks < 2^32`、run 数を正の有限整数、各 run の `first_chunk` を `1..=chunks`、samples-per-chunk と sample-description index を `1..=u32::MAX` とする。末尾 sentinel `chunks + 1` が u32 に収まる領域だけを扱う。空 table、run validation の失敗分類、`chunks` の usize/u32 変換はこのモデルの成功 invariant には含めない。

sample append 側は、chunk base `0..=u64::MAX`、size `0..=u32::MAX`、正の samples-per-chunk、任意の既処理 prefix を対象とする。`consumed` は同じ chunk内で先行する sample size の総和を表す数学的な補助状態であり、production が保持する offset cursor とは別に置く。帰納仮定は `sample_offset = chunk_base + consumed`、`map_len = idx`、`idx <= sizes_len` である。base では空 prefix・cursor 0・chunk 内 consumed 0 を採用できる。

## 機械検査した帰納義務

| 義務 | checker query | 内容 |
| --- | --- | --- |
| stsc base domain | `stsc-base-domain` | 1 始まりの run と空 prefix の領域が充足可能である |
| stsc step | `stsc-run-step-progress` | 有効 run の幅 `next_first - first` は正で、append 後の frontier は `next_first - 1`、chunk 数を超えない |
| stsc prefix | `stsc-prefix-preservation` | 既処理 assignment の任意位置を変えない |
| stsc suffix | `stsc-suffix-assignment-and-chunk-window` | 追加 suffix は現在 runの `(spc, sd)` を持ち、対応する 1-based chunk 番号は `[first, next_first)` に入る |
| stsc completion | `stsc-final-cover` / `stsc-nonfinal-frontier` | 最終 run で frontier が `chunks` に達し、中間 run では次 run の直前で止まる |
| append base domain | `append-base-domain` | 空 prefix、cursor 0、size 0 の成功領域が充足可能である |
| append step | `append-success-progress-cursor-and-offset` | 成功時に idx/map tuple 数/in-chunk を 1 進め、offset cursor は `offset + size`、抽象和との対応 `next_offset = base + next_consumed` を保つ |
| cursor/map invariant | `append-cursor-map-invariant` | `map_len = idx` と `idx <= sizes_len` を成功 step で保存する |
| append prefix/suffix | `append-prefix-preservation` / `append-suffix-tuple` | 既存 tuple を保存し、新規 tuple は現在 offset/size/sd を持つ |
| zero size | `append-zero-size-progress` | size 0 でも offset は進めず、cursor は進む |
| final sample checked add | `append-final-sample-is-checked` | chunk 最終 sample でも `offset + size` の u64 overflow を成功扱いしない |
| error ordering | `append-missing-size-priority` / `append-overflow-classification-and-partial-tuple` | size 不足は push より先、overflow では内部 tuple が残るが idx は進まないことを区別する |
| table composition | `table-chunk-progress-and-cursor-map-invariant` | 成功 chunk が `spc` 件を消費・追加するとき、cursor と map 長の対応と進行を保つ |
| entries exhaustion | `table-final-exact-exhaustion-accepts` / `table-trailing-size-reject` | 最終 chunk 成功後の受理は `idx = sizes_len` に一致し、残余 size を拒否する |

反例照会が `unsat` の行は、その条件を満たす反例が QF_UFLIA モデル内にないことを示す。`sat` の行は、空でない入力領域と代表 witness の存在を示す。有限列への合成は、空の base と各 step の保存則から行う数学的帰納であり、その合成自体は SMT の query ではなく本文の証明責務として残る。

## production seam へ接続するための条件

| seam | 必要な事前条件 | モデルが示す事後条件 | 未接続の義務 |
| --- | --- | --- | --- |
| `parse_stsc` / `chunk_samples` | entry 数と chunk 数は有限。非空成功時は先頭 run が 1、run が狭義昇順、spc/sd が正。`chunks + 1` が u32 に収まる | 成功 run 列では assignment frontier が単調に進み、最終的に全 chunk をちょうど覆う。既存 assignment は run 追加で変わらない | Rust の `usize`/`u32` 変換、空 table と invalid run の任意長 exact complement、Vec 実体への refinement |
| `build_chunk_map` の chunk loop | `chunk_samples` の出力と `chunk_offsets` が同長で、両者が同じ chunk 順を表す。各 chunk は空の chunk-local `consumed` とその chunk base から始まる | 成功 chunk ごとに `spc` 件の size を消費し、`spc` 件の tuple を既存 map の後ろへ追加する。先行 tuple は変わらない | production が同じ transition を全 chunk に適用すること、最初の append error で停止して部分 map を返さないことの Rust 接続 |
| `append_chunk_samples` | 各 step 開始時に `sample_offset = chunk_base + consumed` と `map_len = idx` が成り立つ | 成功時は tuple が `(offset, size, sd)`、次 offset が `offset + size`、cursor/map が 1 進む。size 0 でも cursor は進む。最終 sample でも checked add が必要 | `Vec::push`、checked add、cursor 更新、early return の固定幅 Rust 意味論への refinement |
| size exhaustion | 全 chunk が成功したあとに残った size 数を調べる | 受理は `idx = sizes_len` と一致し、残余 size は拒否する | size 不足 error、offset overflow error、trailing size error の優先順を caller の `?` と最終判定へ機械検査で写像する |

この artifact は、production seam の 1 step proof `mp4_chunk_map_prefix_step_bounded_exact` と finite-shape proof を置き換えない。逆に、それらの bounded Pass を任意長証明へ転用もしない。C1 production arbitrary-length connection、multi-chunk whole-table materialization、4+ entries/5+ samples の Kani exhaustive proof、parser whole-call、I/O、allocation、公開 API 全体 no-panic は Required / NotRun または従来の Deferred のままである。

## C2/C5 との残りの関係

C2 の選択 entry 連結モデルと C5 の整数算術モデルは既に Pass である。C1 のこのモデルは、C2 が消費する `(offset, size, sd)` tuple 列の生成側 invariant を与えるが、C1 の map が Rust `ChunkMap.samples` として構築されること、C2 の caller が同じ decode order で読むことは未接続である。Property overall は NotRun を維持する。検査コマンド、mutation、cost、Sync Commit は [検証記録](verification.md) に記載する。
