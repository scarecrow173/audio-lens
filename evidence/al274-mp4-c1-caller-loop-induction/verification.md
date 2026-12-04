# Verification: MP4 C1 caller-loop induction

## 対象

- Issue: `scarecrow173/audio-lens#274`（この slice は `Refs #274`）
- Sync Commit: `bc64b8af18e6cabac764c760ae0595511c2e6aaf`（PR #368 merged HEAD baseline）
- artifact: `evidence/al274-mp4-c1-caller-loop-induction/c1-caller-loop-induction.smt2`
- artifact SHA-256: `3db135b389e7ee56b1e06c6e4546eab709b814dad19dd8c52950ae681ccd2af6`

## Canonical model verification

コマンド（WSL Ubuntu 24.04、cvc5 1.3.4）:

```sh
/usr/bin/time -v sh evidence/al274-mp4-c1-caller-loop-induction/check-c1-caller-loop-induction.sh
```

post-revert output: `model-canonical-post-revert/output.txt`

```text
"accept-exact-complement"
unsat
"trailing-exact-complement"
unsat
"exact-consumption-length"
unsat
"result-tuples-correspondence"
unsat
"ordered-concatenation"
unsat
"index-correspondence"
unsat
"accepted-domain-witness"
sat
"missing-size-rejection-witness"
sat
"overflow-rejection-witness"
sat
"trailing-rejection-witness"
sat
"trailing-acceptance-counterexample-injection"
unsat
"missing-size-acceptance-counterexample-injection"
unsat
"overflow-acceptance-counterexample-injection"
unsat
C1 caller-loop induction model: Pass
```

cost: elapsed 0.12 s、maximum RSS 25,856 KiB、exit 0（`/usr/bin/time -v`、post-revert）。timeout/resource limit/unknown は Pass としていない。

## Counterexample injection / revert

- concrete counterexample injection: trailing/missing/overflow input を accepted と主張する assertion はいずれも `unsat` であり、受理できないことを確認した。
- false theorem injection: `trailing-exact-complement` の accepted 条件から `(= extra 0)` を除去。
- raw solver result: `unknown`（`mutations/c1-trailing-counterexample/output.txt`）。
- detection: canonical checker は exact output `unsat` を要求し、mutant run で exit 1 として拒否した（`mutations/c1-trailing-counterexample/checker-output.txt`）。これを Pass としていない。
- pre-image SHA-256: `3db135b389e7ee56b1e06c6e4546eab709b814dad19dd8c52950ae681ccd2af6`
- mutant SHA-256: `30371af77a5fed04ac481e409345b8804bac845c82b3608592c701c1faaa3a5a`
- post-revert SHA-256: `3db135b389e7ee56b1e06c6e4546eab709b814dad19dd8c52950ae681ccd2af6`
- byte-for-byte revert: true

## Direct Kani loop-contract feasibility evidence

`kani-loop-contract-prototype/` は補助証拠（canonical = mise/rustc artifact lane ではなく探索 prototype）。最小 Vec push loop contract でさえ raw-pointer layout hack が nondeterministic argument warning を出し、35,916 program steps / 1,502 VCCs に展開された。初期 caller-loop prototype は 10.6 GiB RSS 超で停止した。これらは Pass ではなく、direct production caller-loop induction をこの slice の Required Pass にできなかった分解証拠である。

## Regression lanes

この slice は production Rust semantic を変更していない。必要 regression を canonical `mise run test-formal-kani` group として再実行し、すべて exit 0 / verdict pass だった。timeout/resource limit を Pass にしていない。

| group | exit | verdict | proofs | elapsed ms | max RSS KiB |
| --- | ---: | --- | --- | ---: | ---: |
| mp4-c1-arbitrary-caller | 0 | pass | 1/1 | 56186 | 4214832 |
| mp4-c1-caller-success | 0 | pass | 1/1 | 16974 | 427484 |
| mp4-c1-caller-loop | 0 | pass | 2/2 | 21829 | 423236 |
| mp4-c1-size-exhaustion | 0 | pass | 1/1 | 9588 | 394780 |
| mp4-c1-chunk-loop | 0 | pass | 1/1 | 11936 | 397592 |
| mp4-c1-production-seam | 0 | pass | 1/1 | 19395 | 461980 |
| mp4-pcm-connection | 0 | pass | 4/4 | 225009 | 3077528 |
| mp4-table-chunk-map | 0 | pass | 14/14 | 297456 | 2601928 |

## Validation lanes

- `mise run fmt`: exit 0
- `mise run check al-media`: exit 0
- `mise run lint al-media`: exit 0
- `mise run test al-media`: exit 0
- `mise run test-formal`: exit 0
- `mise run measure-formal-cost-smoke`: exit 0
- `node --check tools/run-formal-kani.mjs`: exit 0
- `node evidence/al274-kani-coverage-matrix/build-matrix.mjs`: exit 0、119 canonical harness / 100 local proof（この slice は SMT model のため harness count 不変）
- `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`: exit 0、`validate-matrix: PASS canonical=119 local=100`
- `mise exec -- prek run --all-files`: exit 0

## Post-merge process audit

- PR #369 本文には autopilot-full の pstack Verification 記録がなく、Completion Gate の照合はこの記録欠落を `needs-fix` と判定した。Coordinator は判定完了前に PR #369 を merge したため、この経過を手続き上の欠陥として記録する。
- merge commit `b6f11d700f2f09d233a172dcf0e63b2f4af176dd` に対する独立した read-only 事後検証では、artifact SHA-256、canonical output、counterexample injection、byte-for-byte revert、regression verdict、validation exit log が一致し、Pass 範囲の過剰主張は見つからなかった。分類は documentation-only で、substantive gap ではない。
- この commit では、prototype notes が保存していない raw log を参照しない形へ修正し、`validate-matrix.mjs` が caller-loop model の hash・result・cost・sync commit を詳細検査するように補修する。

## 境界の正直な読み方

Pass したのは spc=1 unit-chunk caller input に対する independent SMT result-induction model である。production `build_chunk_map` caller loop 全体、spc!=1、cross-language oracle equivalence、Property overall を Pass とは読み替えない。これらは Required / NotRun または Deferred のまま残る。
