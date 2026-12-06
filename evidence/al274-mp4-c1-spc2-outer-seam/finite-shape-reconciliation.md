# finite-shape historical/current reconciliation

対象 Issue は `Refs #274`。このファイルは `mp4-table-finite-shape` の current fresh verdict と historical pre-refactor evidence を分離する最終 reconciliation である。proof、harness、runner、timeout policy は変更していない。

## 判断

Coordinator は finite-shape proof-cost blow-up を main 既存の独立問題と判断した。builder refactor は本 slice より前に入り、対象 harness body は `origin/main` と本 branch で byte-identical であり、本 slice は production semantics を変更していない。したがって、この slice の spc=2 outer-loop seam proof の完了条件と、finite-shape proof-cost decomposition を混同しない。

## current fresh verdict

- verdict path: `regressions/mp4-table-finite-shape/verdict.json`
- lane verdict: `not_run`
- selected/verified proofs: 6 selected / 5 verified
- total elapsed: 94.969 s
- max observed RSS: 215904 KiB（5 measured proofs）
- incomplete harness: `mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact`
- incomplete harness record: `ok:false`、`bad:false`、`timedOut:false`、exit status 1、verification result 未到達

timeout や incomplete solver/verifier record は coverage として数えない。current fresh verdict は NotRun のままである。

## historical pre-refactor evidence

`evidence/al274-mp4-table-residual-proof/kani-finite-shape/verdict.json` は historical Pass evidence として残すが、current implementation の fresh verdict ではない。

- end-to-end harness cost: 35.127 s / 3610864 KiB
- finite-shape group total: 67.644 s / 3610864 KiB
- 別の historical overall artifact `evidence/al274-mp4-table-overall/kani/mp4-table-finite-shape/verdict.json` も 6/6 Pass で、group total 91.829 s / max RSS 3613812 KiB、end-to-end harness 42.650 s / 3613812 KiB を記録している

これらは pre-refactor implementation の記録であり、current assurance や fresh regression closure へ転用しない。

## measured state-space growth

stored raw logs の direct comparison では、`mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact` の state space は次の通り増えた。

- historical raw logs: 127977 steps / 5535 VCC、815 VCC remaining after simplification
- current raw log: 163936 steps / 6727 VCC、1428 VCC remaining after simplification

Coordinator gate summary は historical を 127936 steps / 5535 VCC と記録した。いずれの表記でも、current は約 163936 steps / 6727 VCC へ増え、historical log には propositional reduction・CaDiCaL solving・SAT/UNSAT・check results があったのに対し、current log は conversion/build output 付近で停止し solver verdict へ到達しなかった。

## follow-up ownership

finite-shape proof-cost decomposition は issue #274 の Coordinator-owned follow-up slice へ分離する。この slice では proof-cost decomposition を実装せず、finite-shape lane も再実行しない。MP4-TABLE-005 overall は coverage matrix 上 NotRun に戻し、current fresh verdict が Pass になるまで Pass へ戻さない。

## round-3 rendering fix

gate round-3 で、coverage matrix の MP4-PCM-EXTRACT-007 C1 connection assembly が `mp4-table-finite-shape Pass` を無修飾で render し、current coverage と誤読できる表現だったため修正した。`build-matrix.mjs` の当該 evidence 文字列を `mp4-table-finite-shape（5/6 harness current Pass / end-to-end current fresh NotRun。Pass/cost は historical pre-refactor evidence only で current coverage に数えない）` へ変更し、builder と validator の両方に「current fresh verdict が pass でない group を無修飾 `<group> Pass` として render したら失敗」とする fail-closed guard を追加した。proof、harness、runner、timeout policy の変更や Kani lane の再実行はない。
