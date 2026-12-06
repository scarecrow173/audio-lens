# MP4-TABLE-005 finite-shape decomposition design

## 比較した設計

1. 子 harness 分割: accept/reject、ordered concatenation、cursor arithmetic、exact consumption を複数 proof へ分ける方法。接続条件と union artifact が増え、今回は元 harness を維持したまま cost を下げられるため不採用。
2. coverage-preserving input domain split: u8 scalar composition をさらに場合分けする方法。fixed shape 自体を分割する必要がなく、union 証明の複雑さだけが増えるため不採用。
3. 証明義務を保つ bound 設計: 既に u8 bounded scalar composition に限定済みであり、これ以上の bound 削減は coverage を減らす风险があるため不採用。
4. proof-local abstraction / function contract / verified stubbing: production connection を弱める风险がある。Kani の function contract/stubbing で Vec frame を隠す方法は、production implementation との接続を別途証明する必要があり、この slice の第一案ではない。
5. semantic-preserving production seam 調整: `ChunkMapBuilder` enum を除去し、`append_chunk_map_entry` outer-loop seam は残す方法。test-only proof で接続できない理由は、cost が production state representation 自体にあり、harness 側だけでは state machine を消せないためである。採用。

## 採用設計

- `append_chunk_samples`: intra-chunk cursor arithmetic と missing/overflow error semantics を保持する。
- `append_chunk_map_entry`: per-chunk `(spc, sd)` と `chunk_offsets[chunk_i]` の same-index pairing を行う outer-loop seam として保持する。
- `finish_chunk_map`: exact-consumption check と `ChunkMap` 構築を保持する。
- `build_chunk_map`: `samples`/`idx` を caller frame で保持し、最初の error で short-circuit する。

この設計は pre-refactor production shape に近いが、PR #381/#382/#385 が利用する outer-loop seam を残す。したがって、C1 proof chain の production seam を失わずに proof-cost を下げることを狙う。

## Semantic preservation

`build_chunk_map` の caller から見える結果は次のとおり変わらない。

- 全 chunk が成功すれば、同じ ordered concatenation を持つ `ChunkMap` を返す。
- missing size、offset overflow、trailing unconsumed size では、同じ malformed error を返す。
- error 時の partially appended `samples` は local state であり、caller に露出しない。
- 従来の `Rejected` absorbing は最終 error を保持する内部実装であり、外部契約ではない。direct short-circuit へ置き換えても結果レベルの first-error semantics は同じである。

## Coverage artifact

元 harnessを分割しなかったため、子 harness union artifact は作成しない。coverage preservation は次の regression lane で検査する。

- `mp4-table-finite-shape`: fixed-shape target を含む 6 proof。
- `mp4-table-chunk-map`: 既存 table/chunk-map regression。
- `mp4-pcm-connection` と C1 groups: `append_chunk_map_entry` seam、caller adapter、spc=2 outer seam の regression。

canonical verdict はすべて mise runner 経由とし、direct `cargo kani` や短時間 timeout 実験は補助証拠に留める。

## 実施結果と regression seam coverage

採用設計を実装した後、fixed-shape target を含む `mp4-table-finite-shape` 6/6、既存 `mp4-table-chunk-map` 14/14、`mp4-table-time` 3/3、`mp4-pcm-connection` 4/4、C1 production seam/chunk-loop/size-exhaustion/caller-loop/caller-success/arbitrary-caller/caller-adapter/spc2-outer-seam の各 lane が Pass した。lane 別 cost は `verification.md` と `regression-summary.md` を参照する。

これらの lane は、direct mutable seam へ変更した後も次を production implementation へ接続して確認する。

- `append_chunk_map_entry` が同じ `chunk_i` の `(spc, sd)` と chunk offset を読むこと。
- `append_chunk_samples` が ordered concatenation、cursor arithmetic、missing size、overflow rejection、exact consumption を保つこと。
- `finish_chunk_map` が trailing size rejectionと empty/accepted result shapeを保つこと。
- spc=1 arbitrary prefix adapter step、representative/symbolic outer-loop index、spc=2 intra-chunk compositionが direct first-error `Result` semantics で動くこと。

この regression union は本 slice の fixed-shape obligation と既存 C1 seam obligation が後退していないことを示す。ただし、arbitrary prefix allocation との合成、whole outer-loop arbitrary composition/induction、Vec allocation/reallocation、arbitrary spc、stsc expansion、parser whole-call、C2/C5、MP4-TABLE-005 を超える Property overall を新たに Pass とみなすものではない。
