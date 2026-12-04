# MP4-PCM-EXTRACT-007 C1 production seam boundary analysis

対象は Issue #274 の MP4-PCM-EXTRACT-007 C1（sample table → chunk map）について、独立 Z3 table→map モデルと production Rust の間にある refinement gap を、検証可能な境界へ分解することである。本 slice は Property overall Pass や Issue close を目的にしない。`Refs #274` とし、公開 API、parser 契約、error kind/message、samples 生成順、production semantic は変更しない。

base は `f8be2bd98caaa37d9145aaa8cd52fbd388d0b41b`（PR #361 merge 済み `origin/main`）である。PR #361 の独立モデル `evidence/al274-mp4-c1-table-map-arbitrary/c1-table-map.smt2` は Required / Pass（Model）だが、production Rust への任意長接続は Required / NotRun だった。本 slice はその gap の一部だけを閉じる。

## 1. 3 境界への分解

### B1. `append_chunk_samples` finite-prefix append seam

production concrete state は次である。

- `samples: &mut Vec<(u64, u32, u32)>`: 既処理 map prefix と追加後 prefix。
- `sizes: &[u32]`: global sample size table。
- `idx: &mut usize`: global `sizes` の消費位置。
- `chunk_offset: u64`: 現在 chunk の先頭 byte offset。
- `spc: u32`: この chunk の sample 数。
- `sd: u32`: sample description index。

独立モデルの抽象状態は次である。

- map prefix は位置関数または tuple 列。
- `map_len = idx` は成功した sample 追加数。
- `consumed` は現在 chunk 内で確定した size の数学的総和。
- sample offset は `chunk_base + consumed`。
- status は `Success` / `MissingSize` / `OffsetOverflow`。

本 slice の coupling invariant は、proof 入口で `samples.len() == idx == 2`、`spc == 2`、現在 chunk 内 `consumed == 0`、残り current sizes が `sizes[2..]` に対応することである。成功 step 後も、追加済み prefix が変わらず、sample offset が cursor 更新列ではなく `chunk_base + consumed` の独立算術と一致し、`idx` と map length が同じ回数だけ進むことを検査する。

事後条件は次である。

- accept/reject は独立 oracle status と exact complement である。
- `MissingSize` では新規 tuple を追加せず、`idx` を進めない。
- `OffsetOverflow` では production が tuple を push してから checked-add error で停止するため、tuple は追加されるが `idx` は進まない。oracle も同じ partial push semantics を持つ。
- 成功した sample だけ `consumed` と `idx` が進み、既処理 prefix 2 件は byte-for-byte tuple equality で保存される。

この B1 subboundary を本 slice の machine-checked artifact Pass 対象にする。対象 harness は `mp4_c1_append_chunk_model_refinement_bounded_exact`、runner group は `mp4-c1-production-seam` である。

未証明部分は、任意 prefix length、任意 `spc`、3 件以上の残り sizes、複数 chunk、capacity/`usize` overflow/allocator、error diagnostic 文言、SMT artifact と Rust oracle の cross-language 等価性の machine proof である。proof-local Rust oracle は SMT モデルの語彙に対応付けた独立 oracle だが、SMT ファイル自体と Rust oracle の同値性を theorem prover で結んだわけではない。

### B2. chunk loop composition

production concrete state は `build_chunk_map` が持つ。

- `chunk_samples` が返す per-chunk `(spc, sd)` 列。
- `chunk_offsets` と per-chunk 列の個数一致。
- 初期 `samples = []`、`idx = 0`。
- 各 chunk boundary での B1 append transition。
- 最終 `idx == sizes.len()` の exact exhaustion check。

抽象状態は stsc run 展開後の chunk 列、map prefix、`idx`、chunk 内 status である。必要な合成条件は、各 chunk が `consumed = 0` で始まり、B1 invariant を保ったまま同じ production append transition を呼び、最初の error で map 全体を返さず、最後まで成功した場合にだけ ordered concatenation を返すことである。

既存 `mp4-table-chunk-map` / `mp4-table-finite-shape` proof は empty/single/count mismatch、representative finite multi-chunk、append arithmetic を machine-checked evidence として持つ。しかし、独立 Z3 モデルの arbitrary finite chunk 列から production `build_chunk_map` への machine-checked refinement theorem は本 slice でも NotRun のままである。documented induction は assurance kind を上げない。

未証明部分は、任意長 chunk 列、任意 stsc run 列、invalid run の任意長 exact complement、最初の error 以降の停止、Vec allocation/capacity、`usize`/`u32` 変換、parser whole-call symbolic proof である。

### B3. size exhaustion / first-error ordering

production concrete state は `sizes.get(*idx)`、partial push 後の `checked_add` error、`build_chunk_map` の trailing `idx != sizes.len()` 拒否である。

抽象状態は `MissingSize`、`OffsetOverflow`、最終 exhaustion である。必要な対応は、missing size が mutation なしで最初の error として返ること、overflow error が tuple partial push と `idx` 非進行の順序を保つこと、最終的な残余 size を caller が拒否することである。

本 slice の B1 proof は `sizes.len()==3`（missing）と `sizes.len()==4`（exact）の exact complement、ならびに checked-add overflow の partial push/`idx` 非進行を machine-checked evidence にする。trailing mismatch の empty/single representative は既存 proof が持つ。ただし、任意長 table に対する size exhaustion、最初の error 以降の非実行、invalid run の exact complement は NotRun のままである。

## 2. B1 proof の入力領域と bound

`mp4_c1_append_chunk_model_refinement_bounded_exact` は次を symbolic にする。

- 既処理 2 tuple prefix: 各 field は full `u64/u32/u32`。
- current sizes 2 件: full `u32`。
- `sizes.len()`: `exact_sizes: bool` による 3 または 4 の exact finite reparameterization。先頭 2 件は既消費で値を観測しないため 0 に固定する。
- `chunk_offset`: full `u64`。
- `sd`: full `u32`。
- `spc`: 2 に固定。
- 初期 `idx` と prefix length: 2 に固定。

`kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。`#[kani::unwind(5)]` は 2 sample step、oracle loop、最終 4 tuple 照合を覆う。unwinding assertion を無効化しない。production `append_chunk_samples` を直接呼ぶ。

これは 1 chunk/2 sample finite-prefix refinement であり、C1 arbitrary-length production connection 全体ではない。

## 3. 接続条件

B1 proof を C1 production connection へ使うための残りの接続条件は次である。

1. `build_chunk_map` が各 chunk boundary で同じ production `append_chunk_samples` を呼ぶこと。
2. caller が `idx` と `samples` prefix をリセット・並び替え・複製せず、B1 の入口 invariant を保つこと。
3. per-chunk `(spc, sd)` が stsc 展開の対応する chunk と一致すること。
4. 最終 exhaustion と error propagation が B3 の caller 契約を満たすこと。
5. allocation/capacity/`usize` 変換が失敗しないこと、または失敗を契約内 error へ写像すること。

1 の callee 同一性は proof が production function を直接呼ぶことで確認できるが、2–5 の任意長合成は未証明である。したがって B1 Pass を C1 arbitrary-length production connection Pass と読み替えない。

## 4. mutation plan

対象 mutation は production semantic mutation 2 件とする。

- `append_chunk_samples` で tuple push 直後に `*idx += 1` を行い、その後に checked-add overflow を判定する。正しい production では overflow error 時に `idx` が進まない。
- `append_chunk_samples` で各 sample 開始時に offset cursor を chunk base へ戻し、2 個目以降の sample offset に consumed size を反映しない。

いずれも B1 の refinement assertion が失敗するはずである。期待は lane exit 1、lane verdict `fail`、raw Kani log の `VERIFICATION:- FAILED` である。runner error、compile error、timeout、unwinding assertion は検出証拠にしない。

確認後は保存した byte-for-byte copy で `crates/al-media/src/mp4.rs` を完全 revert し、`cmp` exit 0 と SHA-256 一致を記録する。post-revert canonical lane を再実行し、その結果だけを canonical evidence とする。

## 5. regression と cost

同じ production seam を使う既存 group `mp4-pcm-connection`（4 proof）と `mp4-table-chunk-map`（14 proof）を再実行する。新規 proof の設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。timeout や resource limit は Pass にしない。cost は同じ WSL/Kani/CBMC/runner 条件の選択 lane 内でのみ比較し、旧 whole-call timeout や controlled assurance-pack 完了時間へ補間しない。

## 6. verdict 更新方針

- B1 finite-prefix append refinement: Required / Pass（Bounded Exhaustive, implementation）。
- C1 arbitrary-length production connection: Required / NotRun。
- B2 chunk loop arbitrary composition: Required / NotRun（finite representative evidence はあるが arbitrary refinement ではない）。
- B3 arbitrary size exhaustion/first-error ordering: Required / NotRun（B1 の missing/overflow local ordering と既存 trailing representative は Pass）。
- MP4-PCM-EXTRACT-007 Property overall: NotRun。

coverage matrix、formal verification docs、evidence ledger には assurance kind、input domain、production seam、未証明領域、cost、Sync Commit をこの分類のまま同期する。
