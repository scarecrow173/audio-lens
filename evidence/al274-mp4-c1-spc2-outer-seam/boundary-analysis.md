# MP4-PCM-EXTRACT-007 C1 spc=2 outer-loop seam boundary analysis

対象 Issue は `Refs #274`。dispatch 時点の `origin/main` は `7ff19f2003d8bb968f2fa59d460680b02cc30cb1` であり、C1-PC-OL1a（PR #381）、C1-PC-OL1b（PR #382、merge `9fcde51f98f463e61c2fc340f2ae9479aa1ce502`）、PR #383/#384 が統合済みである。dispatch 時点に open PR と同名 remote branch `proof/274-mp4-c1-spc2-outer-seam` は確認できなかった。この文書は production code・proof harness・runner registry へ手を付ける前の boundary freeze を最初の成果物として記録するもので、MP4-PCM-EXTRACT-007 Property overall や whole-loop production connection の Pass を主張しない。

## 1. Boundary freeze（一字一句転記）

> spc=2 intra-chunk transition composed with OL1b finite outer-loop index seam. Inputs: already-expanded per_chunk len 4 fixed, positions 0..3 exhaustive finite case split, target entry spc=2 + decoy spc=1 distinct sd/offset, sizes len=2 exact, sizes full u32, target base full u64, empty initial Building/Rejected. Proof obligations: same-index pairing, accepted 2-tuple ordered concatenation/cursor arithmetic/exact consumption, overflow accepted/rejected exact complement, Rejected absorbing. EXCLUSIONS stay Required/NotRun: arbitrary prefix composition, whole-loop composition, Vec frame/allocation, arbitrary spc/spc>=3/missing-trailing synthesis, stsc expansion, sentinel, cross-language, parser, Property overall. Position case split is the cost design against state explosion — no transfer to other len/arbitrary-length claims.

## 2. 補助的な日本語展開

上の freeze と矛盾する場合は freeze を優先する。

- ID: `C1-PC-SPC2-OL1`
- 名前: spc=2 intra-chunk transition × finite outer-loop index seam composition
- production subject: `append_chunk_samples`、`ChunkMapBuilder::append_chunk` / `finish`、`append_chunk_map_entry`、`build_chunk_map` outer loop の呼出し context。
- `per_chunk` は already-expanded len 4 fixed とし、stsc expansion 自体は入力の外に置く。`chunk_i` position 0,1,2,3 を exhaustive finite case split で覆い、各 case 内では `chunk_i` を constant にする。heterogeneous spc を symbolic index read の後ろに置かないのは、OL1a で計測された dynamic backing array/spc read の state explosion を避ける境界内 cost designである。len 4 boundary 内では exhaustive だが、他 len や arbitrary-length をこの Pass に含めない。
- 対象 entry は `spc=2`、`sd` は full u32 symbolic。非対象 entry は `spc=1` で、wrong-entry use を観測できる distinct `sd` / offset scalar とする。
- `sizes` は len 2 exact、2件の size は full u32 symbolic。missing/trailing size exhaustion は本 boundary に入れない。対象 chunk base は full u64 symbolic。u128 independent oracle で first/second sample end overflow を計算する。
- initial builder は empty `Building`（capacity 2, idx=0）または `Rejected`。arbitrary-length / arbitrary-content prefix allocation は入れない。`Vec::with_capacity(2)` の fixed small allocation は使うが、growth/reallocation frame は対象外。
- accepted transition では exactly 2 tuple が target `sd` で ordered concatenation として追加され、1件目 offset=`chunk_base`、2件目 offset=`chunk_base + sizes[0]`、exact consumption `idx=2` になること。decoy entry の tuple/sd/offset が混入しないこと。
- accepted/rejected exact complement: first end も second end も u64 に収まる場合だけ accepted map へ進み、どちらかの overflow では `finish` が map を返さず最初の malformed error を返すこと。adapter が `Rejected` へ collapse した後の内部 partial Vec state は externally visible でないため、この boundary では direct append proof 側の既存保証に留め、adapter proof の義務に読み替えない。
- `Rejected` initial state では valid な spc=2 entry を渡しても absorbing no-op であり、`Building` へ戻らず error が上書きされないこと。
- 既存 OL1a/OL1b harness の spc=1 symbolic index quantification、arbitrary-prefix step proof、terminal contract を weakening しない。
- 明示的除外は Pass に読み替えず、coverage matrix と evidence に Required/NotRun のまま残す。`C1-PC-SPC2-OL1` の Pass を arbitrary prefix composition、whole-loop composition、Vec frame/allocation、arbitrary spc/spc>=3/missing-trailing synthesis、stsc expansion、sentinel、cross-language、parser、Property overall へ転用しない。

## 3. 現行 evidence から確定する残り boundary 系列

現行 coverage matrix、`evidence/al274-mp4-c1-production-connection/boundary-analysis.md`、`evidence/al274-mp4-c1-symbolic-index/boundary-analysis.md` を照合すると、C1 production connection の残り boundary は次の系列である。各項目は独立した Required / NotRun であり、本 slice の Pass を他項目へ転用しない。

| series ID | boundary | 現行状態 |
| --- | --- | --- |
| `C1-PC-OL1a` | already-expanded `per_chunk` 長4・`spc=1`・representative fixed index `chunk_i=2` の production outer-loop seam witness | Pass 済み |
| `C1-PC-OL1b` | already-expanded `per_chunk` 長1..=4・`spc=1`・symbolic index quantification | Pass 済み |
| `C1-PC-SPC2-OL1` | `spc=2` intra-chunk transition × finite outer-loop index seam composition | 本 slice の固定対象 |
| `C1-PC-OL2` | arbitrary prefix allocation / adapter state frame と outer-loop index pairing の合成 | Required / NotRun |
| `C1-PC-OL3` | whole outer-loop arbitrary-length composition / induction、複数 iteration、terminal result への合成 | Required / NotRun |
| `C1-PC-ALLOC` | dynamic Vec growth / allocation / reallocation / object-layout frame | Required / NotRun |
| `C1-PC-SENTINEL` | `usize` / `u32` sentinel conversion、`chunks + 1` の成功/失敗 exact complement | Required / NotRun |
| `C1-PC-SPC` | arbitrary `spc`、`spc>=3`、missing/trailing synthesis を含む intra-chunk sample loop composition | Required / NotRun（本 slice は `spc=2` fixed exact sizes のみ） |
| `C1-PC-STSC` | `chunk_samples` の stsc expansion、invalid run exact complement | Required / NotRun |
| `C1-PC-XLANG` | independent SMT/model artifact と Rust Vec/memory model の cross-language equivalence | Required / NotRun |
| parser / Property overall | parser whole-call、C2/C5、MP4-PCM-EXTRACT-007 Property overall | Required / NotRun |

OL1b の成功は empty-state terminal harness 側への分離によるものであり、arbitrary prefix × index pairing の measured blocker は解消されていない。`evidence/al274-mp4-c1-symbolic-index/boundary-analysis.md` が記録するとおり、dynamic backing array、conditional initialization、target-entry assume、slice range 除去を試しても exit 1/15 であり、program expression は 45,561 steps から 46,259–48,796 steps、post-process は 3.9 s 級から 15 s 級へ増加した。本 slice はこの blocker を arbitrary prefix composition へ拡張せず、empty initial state・len4 fixed・constant position case splitに限定する。

## 4. 実装・canonical lane の方針

第一候補は、新規 `#[cfg(kani)]` harness を `crates/al-media/src/mp4.rs` に追加し、`tools/run-formal-kani.mjs` の runner registry へ新規 selective group `mp4-c1-spc2-outer-seam` だけを登録する canonical shape である。timeout、mise task semantics、runner の並列度・環境検出・mirror・終了契約は変更しない。既存 `mp4-c1-caller-adapter` terminal harness へ詰め込む案は runner diff を避けられるが、mutation/canonical lane が約5 GiB級の arbitrary-prefix step proofを再実行するため採用しない。

production semantic change は予定しない。`crates/al-media/src/mp4.rs` の変更は `#[cfg(kani)]` harness / proof-local oracle に限定し、production `append_chunk_samples`、`ChunkMapBuilder`、`append_chunk_map_entry`、`build_chunk_map`、parser、公開 API、error precedence/message、sample 生成順を変更しない。production change が必要に見えた場合は実装前に STOP して Coordinator へ ask する。

## 5. cost-bounded proof design

主要リスクは CBMC cost / state explosion である。次の制約で設計する。

1. allocation-free fixed arrays、fixed-capacity builder、len4 fixed、constant position case splitを使う。symbolic index × heterogeneous spc にはしない。
2. standalone target proof は 30–180 s/proof・2 GiB 未満を設計目標とする。4 GiB 接近・600 s timeout・verdict 未到達の場合は Pass にせず、position case split を harness split へ分解するか、measured evidence 付きで blocker を報告する。timeout extension で解決しない。
3. hard bound は `AL_KANI_TIMEOUT_MS=600000`、`KANI_JOBS=1`。複数 Kani lane を parallel に起動しない。unwinding assertion failure は Pass/mutation detection に使わない。
4. 既存計測（spc=2 finite-prefix direct append proof 27.537 s / 459496 KiB、OL1b terminal harness post-revert 77.437 s / 3465944 KiB等）は見積もり材料であり、成功根拠にしない。
5. WSL2 環境の不安定が疑われる場合は、InfrastructureFailure と分類する前に `wsl --shutdown`、`KANI_JOBS=1` 維持、間隔を空けた retry を実施し、回数・間隔・結果を evidence に記録する。

## 6. mutation verification plan

mutation verification は core evidence とする。primary mutation は `append_chunk_samples` の intra-chunk cursor を壊す mutation（各 sample で offset cursor を chunk base へ戻す）とし、accepted spc=2 case の 2件目 offset assertion が `VERIFICATION:- FAILED` になることを期待する。secondary candidate は index pairing mutation（`chunk_offsets[chunk_i]` を `chunk_offsets[0]` へ変える）だが、OL1b と重複するため第一選択ではない。

mutation 検出は runner/compile error、timeout、unwinding assertion ではなく assertion failureによる必要がある。mutation lane が incomplete なら retry-first policy に従う。mutation 後は SHA-256 と `cmp` で byte-for-byte revert を示し、post-revert canonical target lane を再実行する。有効な検出証拠が得られないまま終わった場合、slice は partial とし、PR 本文と evidence に incomplete と残リスクを明記する。
