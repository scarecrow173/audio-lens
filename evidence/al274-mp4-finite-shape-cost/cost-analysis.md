# MP4-TABLE-005 finite-shape proof-cost analysis

## 計測の正本

- historical pre-refactor: `evidence/al274-mp4-table-residual-proof/kani-finite-shape/kani-mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact.txt`
- current pre-change: `evidence/al274-mp4-c1-spc2-outer-seam/regressions/mp4-table-finite-shape/attempt2/kani-mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact.txt`
- current post-change: `evidence/al274-mp4-finite-shape-cost/kani-target-post-refactor/kani-mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact.txt`

stored raw logs の正本では historical は 127977 steps / 5535 VCC である。Coordinator gate summary の 127936 steps は raw log と 41 steps だけ表記が異なるが、本 evidence では raw log の 127977 steps を正本として一意に記録する。どちらの表記でも、builder refactor 後に 163936 steps / 6727 VCC へ増えたという判断は変わらない。

## State-space comparison

| condition | verdict | steps | generated VCC | remaining VCC | Runtime Symex | Runtime Convert SSA | wall elapsed | max RSS |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| historical pre-refactor | Pass | 127977 | 5535 | 815 | 4.36868 s | 0.428076 s | 35.127 s runner elapsed | 3610864 KiB |
| current pre-change | NotRun / verification result未到達 | 163936 | 6727 | 1428 | 5.89698 s | 0.67147 s | 約60 s で incomplete | unmeasured |
| current post-change | Pass | 128707 | 5989 | 858 | 5.24736 s | 0.584188 s | 47.657 s runner elapsed | 3514068 KiB |

post-change は pre-change に対して steps が 21.5%、generated VCC が 11.0%、remaining VCC が 39.9% 減少した。steps は historical との差が 0.6% まで戻った。generated VCC は historical より 8.2% 多いが、outer-loop seam `append_chunk_map_entry` を維持したままであり、この残差は seam 保持の cost として受け入れる。

## 支配因の分類

| 候補 | 判定 | 根拠 |
| --- | --- | --- |
| enum `ChunkMapBuilder` / consuming state machine | 支配因 | enum と move 再構成だけを除去し、outer-loop seam・入力形状・oracle を維持した post-change で steps/VCC が historical 近傍まで戻り、fresh Pass が得られた。 |
| `Vec` / error move | 支配因の一部 | `Building { samples, idx }` と `Rejected(error)` の move 再構成が Vec frame と error object を symex 上の大きな state へ合成していた。直接 mutable borrow はこの copy/reconstruction を回避する。単独効果は分離計測していない。 |
| first-error absorbing branch | 寄与因 | absorbing branch は error 後も loop state を運ぶ内部表現を必要とした。direct `?` short-circuit は外部結果を変えずにこの分岐状態を除去する。早期 break だけの timeout 実験は inconclusive であり、単独支配因とは断定しない。 |
| outer-loop frame | 非支配因 | indexed outer-loop seam `append_chunk_map_entry` は残したまま cost が下がった。outer loop の存在自体ではなく、builder state の運び方が問題だった。 |
| object layout / symex 分岐 | 派生因 | enum tag・Vec/error object の layout は symex 分岐を増やすが、独立した primary cause とは分離できなかった。 |
| solver 時間 | 結果側の増分 | remaining VCC 増加に伴う downstream effect であり、proof-cost 増大を最初に作った production change ではない。 |

## 補助 profiling の扱い

45 s / 60 s の短い timeout 実験は verification verdict ではなく、compile/cache warmup と段階到達の確認に使った補助証拠である。60 s retry raw log では target harness の `Checking harness`、Runtime Symex、step/VCC、Convert SSA まで到達し、post-change state space が 128707 steps / 5989 VCC へ戻っていることを確認できたが、timeout なので coverage には数えない。canonical evidence は `KANI_JOBS=1 AL_KANI_TIMEOUT_MS=600000` の mise lane による post-change Pass である。

## Budget judgment

post-change target harness は 47.657 s、3514068 KiB であり、600 s/proof と 4 GiB 未満の budget を満たす。3514068 KiB は約 3.35 GiB であり、4 GiB 未満である。wall time は cache/WSL 条件に依存するため historical との速度比を保証根拠にはしない。budget 判定には同一 runner・同一環境の fresh measurement を使う。
