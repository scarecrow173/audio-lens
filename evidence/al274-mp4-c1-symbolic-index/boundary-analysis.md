# MP4-PCM-EXTRACT-007 C1 symbolic index boundary analysis

対象 Issue は `Refs #274`。dispatch 時点の `origin/main` は `93b6092a3cc4e4b7d556721dbc25a75daa86cd65` であり、C1-PC-OL1a（representative fixed index `chunk_i=2` の production outer-loop seam witness）は統合済みである。この文書は production code・proof harness・runner へ手を付ける前の boundary freeze を記録するもので、MP4-PCM-EXTRACT-007 Property overall や whole-loop production connection の Pass を主張しない。

## 1. 現行 evidence から確定する残り boundary

現行 coverage matrix と `evidence/al274-mp4-c1-production-connection/boundary-analysis.md` / `verification.md` を照合すると、C1 production connection の残り boundary は次の系列である。各項目は独立した Required / NotRun であり、本 slice の Pass を他項目へ転用しない。

| series ID | boundary | 現行状態 |
| --- | --- | --- |
| `C1-PC-OL1a` | already-expanded `per_chunk` 長4・`spc=1`・representative fixed index `chunk_i=2` の production outer-loop seam witness | Pass 済み。本 slice の symbolic index proof の representative instance として扱う |
| `C1-PC-OL1b` | already-expanded `per_chunk` 長1..=4・`spc=1`・symbolic index quantification | 本 slice の固定対象 |
| `C1-PC-OL2` | arbitrary prefix allocation / adapter state frame と outer-loop index pairing の合成 | Required / NotRun。OL1a で verdict 未到達が計測済みだが本 slice では再試しない |
| `C1-PC-OL3` | whole outer-loop arbitrary-length composition / induction、複数 iteration、terminal result への合成 | Required / NotRun |
| `C1-PC-ALLOC` | dynamic Vec growth / allocation / reallocation / object-layout frame | Required / NotRun |
| `C1-PC-SENTINEL` | `usize` / `u32` sentinel conversion、`chunks + 1` の成功/失敗 exact complement | Required / NotRun |
| `C1-PC-SPC` | `spc != 1` の intra-chunk sample loop composition | Required / NotRun |
| `C1-PC-STSC` | `chunk_samples` の stsc expansion、invalid run exact complement | Required / NotRun |
| `C1-PC-XLANG` | independent SMT/model artifact と Rust Vec/memory model の cross-language equivalence | Required / NotRun |

OL1a の measured blocker は、symbolic index と arbitrary prefix allocation を同一 step proof に合成した場合に、backing array 経由の `spc` 読出しが solver 上で定数へ畳み込まれず、symex 分岐と post-process cost が増大して CBMC verdict へ到達しなかったことである。dynamic backing array、conditional initialization、target-entry assume、slice range 除去を試しても exit 1/15 であり、program expression は 45,561 steps から 46,259–48,796 steps、post-process は 3.9s 級から 15s 級へ増加した。この事実から、本 slice は symbolic `chunk_i` の quantification だけを arbitrary prefix allocation や whole-loop composition と合成せずに分離する。

## 2. Boundary freeze: `C1-PC-OL1b`

- ID: `C1-PC-OL1b`
- 名前: symbolic index quantification（`spc=1`、finite expanded input、empty initial state）
- 対象: already-expanded `per_chunk` の長さ 1..=4 の finite input shape（全 entry `spc == 1`、decoy entry は distinct `sd` / offset scalar）について、symbolic `chunk_i`（`0 <= chunk_i < per_chunk.len()`）で、production seam `append_chunk_map_entry` が `(spc, sd)` と `chunk_offsets` を同じ index で pair し、`ChunkMapBuilder::append_chunk` transition をちょうど1回適用すること。

### 2.1 初期 boundary input

- `per_chunk` は `chunk_samples` が正常に expansion した結果という仮定の boundary input とする。stsc expansion 自体は証明しない。
- `per_chunk.len() == table.chunk_offsets.len()`。
- `per_chunk.len()` は 1..=4 の finite 範囲。長さ領域は symbolic length quantification、または 1/2/3/4 の exhaustive finite case split のいずれかで覆う。どちらを採用したかは verification evidence に記録する。
- 全 entry は `spc == 1`。
- 対象 entry の `sd` と offset は symbolic または symbolic から導かれる scalar とし、非対象 entry は wrong-entry use を観測できる distinct scalar にする。scalar collision で mutation が見えなくなる表現は使わない。
- builder state は empty initial `Building` または `Rejected`。
- arbitrary prefix allocation はこの boundary に含めない。symbolic index × arbitrary prefix の合成が OL1a で計測済みの blocker だったため、意図的に分離する。

### 2.2 期待する接続

- `Building` input では symbolic `chunk_i` の全値について、対象 entry の `(spc, sd)` と `chunk_offsets[chunk_i]` が同じ index で pair され、既存 adapter step refinement と同じ state transition になる。
- accepted 時は 1 tuple だけが追加され、二重 append・欠損 append・wrong-entry use がないことを、terminal `ChunkMap` の exact tuple列と必要な場合の内部 len/idx 観測で検査する。
- `Rejected` input では absorbing no-op を保つ。後続 entry が valid でも `Building` へ戻らず、error が上書きされないことを検査する。
- index pairing のずれ、wrong-entry use、double append、error 後の再実行を検査対象にする。error 後の内部的な再実行回数は externally visible state だけでは完全には観測できないため、single-call seam 構造と mutation evidence を併せて記録し、観測不能な内部呼出回数まで Pass と読み替えない。

### 2.3 明示的に除外するもの

次は本 boundary の Pass に読み替えず、coverage matrix と evidence に Required / NotRun のまま残す。

- arbitrary prefix allocation、adapter state frame との合成
- whole outer loop の arbitrary-length composition / induction
- 複数 iteration の合成、terminal result theorem
- Vec frame / allocation / reallocation
- `spc != 1` の intra-chunk sample loop
- `chunk_samples` の stsc expansion、invalid run exact complement
- `usize` / `u32` sentinel conversion
- cross-language memory-model equivalence
- parser whole-call
- C2 / C5
- Property overall

### 2.4 実装・canonical lane の方針

runner と `mise.toml` は lease 外なので変更しない。canonical Pass を主張する artifact は既存 registry で選択可能な `mp4-c1-caller-adapter` lane を通す。既存 `mp4_c1_caller_adapter_step_arbitrary_prefix_exact` と `mp4_c1_caller_adapter_terminal_contract_bounded_exact` を weakening しない。

第一候補は、低 cost の terminal harness `mp4_c1_caller_adapter_terminal_contract_bounded_exact` 内の representative fixed index witness を、finite input shape 上の symbolic index proof へ strengthening することである。fixed `chunk_i=2` / len4 instance は symbolic proof の特殊 case なので、symbolic proof が Passすれば representative case を厳密に含意する。harness 名と lane 登録は変更せず、runner 変更・新規 harness 登録は行わない。

production `mp4.rs` の変更は proof harness のみとし、公開 API、sample 生成順、error precedence、error message、parser 契約、production seam `append_chunk_map_entry` の意味論を変えない。恒久 production change が必要になった場合は、test-only proof では接続できない理由、semantic preserving 根拠、代替案を採用しない理由をこの文書へ追記する。現時点では必要と判断していない。

## 3. cost-bounded proof design

主要リスクは CBMC cost / nontermination である。次の制約で proof を設計する。

1. fixed input shape を維持する。`per_chunk` len 1..=4・全 entry `spc=1` の finite shape から外れず、入力 domain を広げる方向で cost を解決しない。
2. 重い arbitrary-prefix step harness へ合成しない。terminal harness側で、empty initial state、small fixed backing arrays、distinct scalar oracle、small unwinding を使う。
3. proof ごとに wall time、solver time、peak RSS、exit code、lane verdict を evidence に記録する。`AL_KANI_TIMEOUT_MS=600000` を上限とし、timeout 延長で解決しない。
4. verdict 未到達・timeout・resource limit・WSL instability は Pass にしない。WSL instability が疑われる場合は `wsl --shutdown` と間隔を空けた retry を実施してから InfrastructureFailure と分類する。
5. Pass できない場合は、symbolic index read/write 結合、loop unwinding、object layout、symex 分岐のどれが支配的 blocker かを measured evidence 付きで分解する。proof-local shell だけの再証明や finite witness の量産で完了としない。

## 4. mutation verification plan

mutation verification は core evidence とする。少なくとも1つ、production seam の index pairing を壊す semantic mutation を選び、assertion failure で検出できることを示す。第一候補は `chunk_offsets[chunk_i]` を `chunk_offsets[0]` へ変える mutation であり、`chunk_i != 0` の symbolic case で wrong offset が観測できる。runner error、compile error、timeout、unwinding assertion は検出証拠にしない。

mutation 後は SHA-256 と `cmp` で byte-for-byte revert を示し、post-revert canonical lane を再実行する。有効な mutation 検出証拠が得られない場合は slice を partial とし、PR 本文と evidence に incomplete と残リスクを明記する。
