# MP4-PCM-EXTRACT-007 C1 production connection boundary analysis

対象 Issue は `Refs #274`。dispatch 時点の `origin/main` は `7e1203765bd9b2f89760f824176c960dc010795d` であり、PR #368/#369/#374 統合済みである。この文書は production code・proof harness・runner へ手を付ける前の boundary freeze を最初に記録するもので、C1 production connection 全体や MP4-PCM-EXTRACT-007 Property overall の Pass を主張しない。

## 1. 現行 coverage と未接続 boundary

2026-12-05 時点の `evidence/al274-kani-coverage-matrix/coverage-matrix.md` では、MP4-PCM-EXTRACT-007 の connection assembly において C1/C2/C5 の任意長 production 接続が Required / NotRun である。C1 については adapter step/terminal refinement が Pass でも、少なくとも次が未接続である。

1. production outer loop の arbitrary-length composition/frame
2. dynamic Vec growth/allocation/reallocation と outer-loop invariant frame
3. `usize`/`u32` sentinel conversion（`chunks + 1` を含む）
4. `spc != 1` の intra-chunk sample loop composition
5. `chunk_samples` の stsc expansion と invalid run exact complement
6. independent SMT/model artifact と Rust memory model の cross-language equivalence

この slice は whole-loop arbitrary-length theorem を一度に狙わない。残り boundary の分解系列を次の通り固定する。

| series ID | boundary | 現行状態 |
| --- | --- | --- |
| `C1-PC-OL1` | production outer-loop single-iteration/index refinement（spc=1、expanded per-chunk input） | 本 slice の固定対象 |
| `C1-PC-OL2` | outer-loop arbitrary composition/frame、terminal result への合成 | Required / NotRun |
| `C1-PC-ALLOC` | Vec growth/allocation/reallocation、capacity/usize object-layout frame | Required / NotRun |
| `C1-PC-SENTINEL` | `usize`/`u32` sentinel conversion、`chunks + 1` の成功/失敗 exact complement | Required / NotRun |
| `C1-PC-SPC` | `spc != 1` の intra-chunk sample loop composition | Required / NotRun |
| `C1-PC-STSC` | `chunk_samples` の stsc expansion、invalid run exact complement | Required / NotRun |
| `C1-PC-XLANG` | independent SMT/model artifact と Rust Vec/memory model の cross-language equivalence | Required / NotRun |

この系列は evidence 上の分解順であって、後続 boundary を Pass と読み替えない。`C1-PC-OL1` が Passしても `C1-PC-OL2` 以降は Required / NotRun のまま残す。

## 2. Boundary freeze: `C1-PC-OL1`

- ID: `C1-PC-OL1`
- 名前: production outer-loop single-iteration/index refinement（spc=1、expanded per-chunk input）
- 対象: production `build_chunk_map` の outer loop が、already-expanded `per_chunk` の 1 entry について `chunk_i`、`per_chunk[chunk_i]`、`table.chunk_offsets[chunk_i]` の対応を保ち、既存 production `ChunkMapBuilder::append_chunk` transition をちょうど 1 回適用すること。

### 2.1 初期 boundary input

`per_chunk` は `chunk_samples` が正常に expansion した結果という仮定の boundary input とする。したがって stsc expansion 自体はここで証明しない。

- `per_chunk.len() == table.chunk_offsets.len()`。
- 対象 entry は `spc == 1`。
- builder state は既存 adapter proof と同じく `Building { samples, idx }` または `Rejected`。
- `samples`/`sizes`/`idx` は既存 proof の allocation/object-layout boundary と矛盾しない範囲を優先する。具体的には `samples` は Kani allocation model 上の任意長・任意内容 prefix で spare capacity 1、`sizes` は任意長・任意 `u32`、object layout は `2^40` 以下、`Building` の production invariant として `idx == samples.len()` かつ `idx <= sizes.len()` を使う。
- outer-loop index pairing を独立に検査するため、expanded input は長さ `1..=4` の slice shape、対象 `chunk_i` はその範囲内の symbolic index とする。対象以外の entry は `spc != 1` または distinct な `sd`/offset を持つ decoy とし、first/middle/last に近い representative positions で wrong-entry 使用を観測可能にする。この finite input shape は arbitrary-length composition の証明ではない。

### 2.2 期待する接続

- `Building` input では、既存 adapter step refinement と同じ state transition になる。size presence/no-overflow exact complement、accepted 時の `idx+1`・tuple append・prefix保存、error 時の `Rejected` collapse を検査する。
- `Rejected` input では absorbing no-op を保つ。後続 entry が valid でも `Building` へ戻らず、error が上書きされないことを検査する。
- index pairing のずれ、対象以外の entry の使用、accepted transition の二重 append、error 後の再実行を検査対象にする。
- accepted transition では len/idx/tuple/prefix の変化が 1 append と exact に一致するため、二重 append を assertion failure として検出できる。error で state が collapse した後の内部的な再実行は adapter の externally visible state からは観測できないため、single-call seam構造と mutation evidence を併せて記録し、観測不能な内部呼出回数まで Pass と読み替えない。

### 2.3 明示的に除外するもの

次は本 boundary の Pass に読み替えず、coverage matrix と evidence に Required / NotRun のまま残す。

- whole outer loop の arbitrary-length composition/induction
- 複数 iteration の合成
- terminal result theorem
- `spc != 1` の intra-chunk sample loop
- `chunk_samples` の stsc expansion
- `usize`/`u32` sentinel conversion
- invalid stsc run exact complement
- dynamic Vec growth/allocation/reallocation 全体
- cross-language memory-model equivalence
- parser whole-call
- C2/C5
- Property overall

### 2.4 実装・canonical lane の方針

runner と `mise.toml` は lease 外なので変更しない。canonical Pass を主張する artifact は既存 registry で選択可能な `mp4-c1-caller-adapter` lane を通す。既存 `mp4_c1_caller_adapter_step_arbitrary_prefix_exact` の adapter transition 検査を弱めず、production outer-loop body から抽出した minimum-necessary seam 経由の index pairing/absorbing no-op 検査へ拡張できるかを最初に検討する。新規 harness を runner 未登録のまま追加しても canonical Pass と呼ばず、その場合の direct `cargo kani` は補助証拠に限定する。

production `mp4.rs` を変更する場合は outer-loop body seam の抽出に限定し、公開 API、sample 生成順、error precedence、error message、parser 契約を変えない。恒久 production change が必要な場合は、test-only proof では接続できない理由、semantic preserving の根拠、代替案を採用しない理由をこの文書へ追記する。

## 3. production seam の最小変更と semantic preserving 根拠

この boundary を test-only proof で接続できない理由は、既存 adapter proof が `builder.append_chunk(...)` を直接呼ぶため、caller が `per_chunk[chunk_i]` と `table.chunk_offsets[chunk_i]` を同じ index で pair していることを検査できないためである。finite caller witness は `build_chunk_map` 全体を呼ぶが、chunk 数・stsc・size shape を固定した witness であり、already-expanded input に対する 1 iteration/index refinement を分離できない。

そこで production `build_chunk_map` の loop body だけを `append_chunk_map_entry` へ抽出する。抽出先は `per_chunk[chunk_i]` と `chunk_offsets[chunk_i]` を同じ `chunk_i` で読み、既存 `ChunkMapBuilder::append_chunk` を 1 回呼ぶ。loop は同じく `0..per_chunk.len()` の昇順で 1 entry ずつ処理する。旧実装も `per_chunk.iter().enumerate()` の昇順で同じ index の `chunk_offsets` を読んでいたため、sample 生成順、適用回数、error precedence、error message、panic 境界、公開 API、parser 契約は変わらない。`chunk_samples`、terminal `finish`、Vec capacity 初期化、MediaError 生成位置も変更しない。

代替案として新規 runner 登録を伴う独立 harness、proof-local shell、whole-loop direct induction がある。新規 runner は lease 外なので canonical Pass にできず、proof-local shell では production index pairing を検査できない。whole-loop direct induction は前回 evidence の dynamic Vec frame/allocation/symex cost が未解決である。したがって minimum-necessary seam 抽出を採用する。将来用の extension point、公開 API、追加抽象化は作らない。

## 4. 入力表現の計測済み分解メモ

初回実装では、対象 index へ動的書込みした fixed backing array で expanded input を作り、decoy entry の `spc` を 2..5 とした。この表現では dynamic index write/read の結合が solver 上で弱く、`append_chunk_samples` の spc loop が iteration 4 まで展開された。canonical lane は step harness が exit 15 / verification verdict なし、terminal harnessのみ Passという incomplete であり、Pass として扱わない。raw log は `kani-canonical-pre-mutation/` に残す。

そこで boundary 自体は変更せず、入力表現だけを conditional initialization へ修正し、全 entry の `spc` を 1、decoy は distinct `sd`/offset とした。対象 entry が `spc == 1` という freeze 条件は維持し、wrong-entry 使用は distinct scalar で観測する。この変更は入力 domain を狭めるのではなく、spc!=1 を明示的に除外した freeze に合わせて制御不能な symex 分岐を除去するものである。whole-loop arbitrary composition、spc!=1、Vec frame は引き続き対象外である。

## 5. 派生 boundary C1-PC-OL1a

計測済み blocker に基づき、freeze を破棄せず次へ分解する。

- ID: `C1-PC-OL1a`
- 対象: already-expanded `per_chunk` 長4・`spc=1`・非零代表 index `chunk_i=2` の 1 entry について、production outer-loop seam が同じ index で `(spc, sd)` と `chunk_offsets` を pair し、adapter transition をちょうど1回適用すること。builder state は empty initial `Building` と `Rejected`。arbitrary prefix allocation boundary との合成は OL1a に含めない。
- 分解理由: symbolic `chunk_i` では backing array 経由の `spc` 読出しが CBMC 上で定数1へ畳み込まれず、`append_chunk_samples` loop が unwinding bound へ到達した。入力 conditional initialization と target-entry assume でも解消せず、step harness は verdict 未到達の exit 1 / exit 15 だった。したがって indexing quantification が最初の blocker と確定し、代表 nonzero index refinement を先に Pass させる。
- 残り: symbolic index quantification、whole outer-loop composition/induction、複数 iteration、Vec frame/allocation、spc!=1、stsc expansion、sentinel conversion、cross-language equivalence、parser whole-call は Required/NotRun。OL1a の Pass をこれらへ転用しない。

## 6. C1-PC-OL1a artifact の配置確定

symbolic index を固定 index へ分解しても、arbitrary-prefix step harness に outer-loop index pairing を直接合成すると CBMC が solver 開始前に終了し verdict が出なかった。conditional array、target-entry assume、slice range 除去のいずれでも incomplete であり、program expression は元 proof の 45,561 steps から 46,259–48,796 steps へ増加、post-process は 3.9s 級から 15s 級へ増えた。さらに一部実行は compile 段階で exit 1 となり、WSL/cargo cache 並行利用の infrastructural noise も観測された。これらは Pass ではない。

したがって OL1a の canonical artifact は、既存 arbitrary-prefix adapter step proof を弱めず維持したまま、低 cost の terminal harness側へ representative nonzero index seam witness を追加する。step harness は従来どおり direct `append_chunk` の arbitrary-prefix transition を証明し、terminal harnessは production seam が非零代表 index 2 で `(spc, sd)` / `chunk_offset` を pair すること、overflow sticky error、Rejected absorbing、accepted/trailing/empty finish を証明する。arbitrary prefix と outer-loop index pairing の合成は OL1a では接続せず、C1-PC-OL1 residual として Required/NotRun に残す。
