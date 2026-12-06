# MP4-TABLE-005 finite-shape boundary analysis

## Boundary freeze

> MP4-TABLE-005 finite-shape end-to-end proof-cost decomposition. Target harness: `mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact`. Fixed input shape: stsc 3 entries, 4 chunks, 5 samples, u8 bounded scalar composition. Preserve obligations: accept/reject exact complement, ordered concatenation/index correspondence, offset/cursor arithmetic, exact consumption, malformed/overflow rejection semantics as represented by the existing harness oracle. Cost budget: fresh current verdict within 600 s/proof and under 4 GiB RSS. Decomposition/splitting is allowed only when the union of child harnesses covers the original input domain and oracle obligations; no timeout/inconclusive result counts as coverage. Exclusions remain Required/NotRun and must not be claimed: stsc expansion widening, arbitrary prefix, whole-loop/Vec allocation generalization, cross-language equivalence, parser whole-call, C2/C5, and Property overall.

## 境界の確定

この slice の対象は、MP4-TABLE-005 の fixed-shape end-to-end harness `mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact` に限定する。入力形状は stsc 3 entries、4 chunks、5 samples、size/offset scalar は u8 bounded composition である。証明義務は accept/reject exact complement、ordered concatenation/index correspondence、offset/cursor arithmetic、exact consumption、malformed/overflow rejection semantics であり、これらは既存 harness oracle が表現する範囲に限る。

証明対象外は freeze のとおりであり、stsc expansion widening、arbitrary prefix、whole-loop/Vec allocation generalization、cross-language equivalence、parser whole-call、C2/C5、Property overall をこの slice の Pass 範囲に混入しない。timeout、OOM、inconclusive solver record、coverage を減らす bound 削減、oracle weakening は Pass/coverage に数えない。

## 入力材料パスの確認

Coordinator 指定の補助材料パス `evidence/al274-kani-coverage-matrix/finite-shape-reconciliation.md` は、dispatch 時点の main `993e055da3051d3ff5d403e3fc63cceb84647271` には存在しない。現行 main での正本は `evidence/al274-mp4-c1-spc2-outer-seam/finite-shape-reconciliation.md` であり、この slice ではそちらを参照した。過去 evidence は読んだが編集していない。historical pre-refactor Pass/cost を current coverage に転用しないという判断も、この正本 reconciliation に従う。

## 採用した境界調整

採用案は、harness 分割ではなく semantic-preserving production seam 調整である。`build_chunk_map` の outer-loop body seam `append_chunk_map_entry` は残し、証明義務と入力形状は変えずに、proof-cost を増大させた `ChunkMapBuilder` enum state machine を取り除いた。

変更前は、各 iteration が `ChunkMapBuilder` を move し、`Building { samples, idx }` または `Rejected(error)` を再構成した。変更後は、pre-refactor implementation と同じく `samples` と `idx` を caller frame の mutable state として保持し、`append_chunk_map_entry` がそれらを借用して 1 chunk 分を追加する。`build_chunk_map` は `?` で最初の error により short-circuit し、terminal exact-consumption check は `finish_chunk_map` に集約した。

外部から観測できる意味は変えていない。`samples` は `build_chunk_map` の local state であり、error 時の partially appended state は caller へ露出しない。`Rejected` absorbing state は公開契約ではなく、最終的に同じ error を返すための内部表現だった。したがって、first error を返す結果レベルの malformed/overflow rejection semantics は direct `Result` short-circuit で保持される。

## Coverage preservation

fixed-shape target harness自体は分割していない。したがって子 harness の union coverage artifact は不要であり、元の input domain と oracle obligation を同じ harness がそのまま検証する。u8 bounded scalar width、stsc assignment、sample/chunk 数、accept/reject complement、ordered concatenation、offset/cursor arithmetic、exact consumption の assertion は削っていない。

C1 regression harness は production seam の表現変更に追従させた。`ChunkMapBuilder::Rejected` の absorbing そのものを検査する assertion は、同じ内部表現が存在しなくなったため残せない。ただし、malformed/overflow rejection、index pairing、ordered concatenation、exact consumption、missing/trailing rejection は、direct `Result`、mutable prefix state、`finish_chunk_map` に対する assertion として保持した。これは internal representation の coverage を同じ形で主張するものではなく、外部結果レベルの rejection semantics を保持する coverage-preserving seam 調整である。

## 不採用案

- timeout 延長や runner 並列度変更: proof-cost の支配因を除去せず、runner semantics の変更を第一手段にしないという slice 条件に反するため不採用。
- oracle weakening / assertion 削除 / unwinding assertion 無効化: 証明義務を消すため禁止。
- input domain の暗黙の縮小や coverage を減らす bound 削減: fixed shape 自体は既に u8 bounded であり、これ以上狭めると freeze に反するため不採用。
- 子 harness 分割: decomposition 選択肢として比較したが、今回は production seam 調整で元 harness が予算内に入った。分割すると接続条件と union coverage artifact が増えるため、第一案にはしない。
- proof-local abstraction / function contract / verified stubbing: production implementation との接続を弱める风险があり、今回は semantic-preserving seam 調整で十分だったため不採用。
- solver 恒久変更: kissat/bitwuzla の既往結果は timeout/inconclusive であり、恒久 solver 変更は Ask first の範囲。今回は不要だった。

## 残る境界

この slice が示すのは fixed-shape end-to-end harness の current fresh verdict が予算内に入ることだけである。arbitrary prefix、whole-loop/Vec allocation 一般化、stsc expansion widening、parser whole-call、C2/C5、Property overall は引き続き Required/NotRun または Deferred の残り境界であり、Pass とみなさない。
