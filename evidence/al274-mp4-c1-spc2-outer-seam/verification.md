# MP4-PCM-EXTRACT-007 C1-PC-SPC2-OL1 verification

対象 Issue は `Refs #274`。このファイルは `C1-PC-SPC2-OL1` spc=2 intra-chunk transition × finite outer-loop index seam composition の実測証跡である。Property overall、whole-loop production connection、arbitrary prefix composition の Pass を意味しない。

## 対象と境界

production `append_chunk_map_entry`、`append_chunk_samples`、`ChunkMapBuilder` を直接呼ぶ 4 proof を追加した。already-expanded `per_chunk` 長4を固定し、position 0..3 を exhaustive finite case splitで覆う。target entry は `spc=2`、decoy entry は `spc=1` の distinct `sd`/offset、`sizes` は len2 exact/full u32、target base は full u64、初期 builder は empty/Rejected である。

証明義務は same-index pairing、accepted 2 tuple の ordered concatenation/cursor arithmetic/exact consumption、first/second end overflow の accepted/rejected exact complement、`Rejected` absorbing である。`kani::assume`、fmt/alloc/IO stub、proof-only production 置換は使わない。production 実装、公開 API、sample 生成順、error precedence/message、parser 契約は変更していない。`crates/al-media/src/mp4.rs` の差分は `#[cfg(kani)]` proof harness 内だけである。

この Pass を arbitrary prefix composition、outer loop 全体、Vec frame/allocation、arbitrary spc/spc>=3、missing/trailing synthesis、stsc expansion、sentinel conversion、cross-language oracle equivalence、parser whole-call、Property overall へ転用しない。

## 実行環境

`environment.txt` に記録したとおり、host は Windows x86_64 / MINGW64、Kani/CBMC/cvc5 は Ubuntu 24.04.4 LTS on WSL2 で実行した。canonical lane はすべて `mise run test-formal-kani` 経由で、`KANI_JOBS=1`、`AL_KANI_TIMEOUT_MS=600000` を使用した。複数 Kani lane は parallel に起動していない。

## canonical target lane

```sh
KANI_JOBS=1 AL_KANI_HARNESS_GROUP=mp4-c1-spc2-outer-seam AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-spc2-outer-seam/kani-target mise run test-formal-kani
```

- exit code: 0（`kani-target-lane.exitcode`）
- verdict: pass、4/4 proof verified
- total elapsed: 52.201 s、max observed RSS: 396128 KiB
- raw proof result: 各 `kani-mp4_c1_spc2_outer_seam_pos{0,1,2,3}_bounded_exact.txt` が `VERIFICATION:- SUCCESSFUL`

## mutation verification

production mutation は `append_chunk_samples` の checked-add 後へ `offset = chunk_offset;` を挿入し、spc=2 の 2 件目 offset cursor を chunk base へ戻すものである。対象外の proof harness や runner は変更していない。diff は `mutation-cursor/mutation.diff` に保存した。

```sh
KANI_JOBS=1 AL_KANI_HARNESS_GROUP=mp4-c1-spc2-outer-seam AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-spc2-outer-seam/kani-mutation-cursor mise run test-formal-kani
```

- exit code: 1（`kani-mutation-cursor-lane.exitcode`）
- verdict: fail、0/4 proof verified
- total elapsed: 42.732 s、max observed RSS: 395328 KiB
- 各 raw log は `VERIFICATION:- FAILED`
- failed checks に `finished.is_ok() == accept` と `map.samples[1] == (midpoint, size1, sd)` を含む
- timeout、runner error、compile error、unwinding assertion failure を mutation 検出として使っていない

mutation 前後の SHA-256 は `mutation-cursor/mutation-ledger.json` に記録した。original/restored はともに `b7f6b08ef0ddd4e0ccf9ec55e659232ee49c2d25d4457c762050fa068c7020ba`、mutated は `d4b830822636b9127e15ca54a82738c2979eda162a9ccc4417e402a38d9eca15` で、`cmp` exit code は 0 である。

## post-revert canonical lane

byte-for-byte revert 後に同じ selective group を再実行した。

```sh
KANI_JOBS=1 AL_KANI_HARNESS_GROUP=mp4-c1-spc2-outer-seam AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-spc2-outer-seam/kani-target-post-revert mise run test-formal-kani
```

- exit code: 0（`kani-target-post-revert-lane.exitcode`）
- verdict: pass、4/4 proof verified
- total elapsed: 44.190 s、max observed RSS: 395676 KiB
- raw proof result: 各 `kani-mp4_c1_spc2_outer_seam_pos{0,1,2,3}_bounded_exact.txt` が `VERIFICATION:- SUCCESSFUL`
- per-proof elapsed/RSS: pos0 11.810 s / 395676 KiB、pos1 10.885 s / 395384 KiB、pos2 10.600 s / 395544 KiB、pos3 10.895 s / 395268 KiB

## native validation

- `mise run fmt`: exit 0（`native/fmt.log`）
- `mise run check al-media`: exit 0（`native/check_al-media.log`）
- `mise run lint al-media`: exit 0（`native/lint_al-media.log`）
- `mise run test al-media`: exit 0（`native/test_al-media.log`）
- `mise run test-formal`: exit 0（`native/test-formal.log`）
- `mise run measure-formal-cost-smoke`: exit 0、`errors: []`（`native/measure-formal-cost-smoke.log`）

## regression validation

WSL cvc5 regression は exit 0 で、`C1 caller-loop induction model: Pass` を確認した。raw output は `regressions/c1-caller-loop-induction/output.txt` にある。

Kani regression lanes は `KANI_JOBS=1` / `AL_KANI_TIMEOUT_MS=600000` で順次実行した。`mp4-c1-caller-adapter` 2/2、`mp4-c1-arbitrary-caller` 1/1、`mp4-c1-caller-success` 1/1、`mp4-c1-caller-loop` 2/2、`mp4-c1-size-exhaustion` 1/1、`mp4-c1-chunk-loop` 1/1、`mp4-c1-production-seam` 1/1、`mp4-pcm-connection` 4/4、`mp4-table-chunk-map` 14/14 は lane exit 0 / verdict Pass で、合計 27/27 proof だった。mandatory `mp4-table-finite-shape` も正規コマンドで実行したが、`mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact` が verification result に到達せず、lane verdict は Pass ではない。attempt1 は exit 15、retry attempt2/3 と single/harness rebuilt retry は exit 1 で、5/6 proofのみ verified / total verified 32/33、required lane は未解消の NotRun である。timeout verdict ではなく、WSL/infrastructure termination を疑って retry-first policy を `regressions/mp4-table-finite-shape/retry-policy.txt` に記録し、WSL orphan cleanup と Kani target cache rebuild retryも実施した。詳細は `regression-summary.md` と `regressions/<group>/` を参照する。

最終 reconciliation では、Coordinator 判断により、この finite-shape proof-cost blow-up は builder refactor に起因する main 既存の独立問題として扱う。対象 harness body は `origin/main` と本 branch で byte-identical であり、本 slice は production semantics を変更していない。historical Pass/cost は pre-refactor evidence であり current implementation の fresh verdict ではないため、current fresh verdict は NotRun のまま coverage に数えない。stored raw logs では state space が historical 127977 steps / 5535 VCC（gate summary では 127936 steps）から current 163936 steps / 6727 VCC へ増え、current run は solver/verifier の verdict に到達しなかった。finite-shape proof-cost decomposition は issue #274 の Coordinator-owned follow-up slice へ分離した。詳細は `finite-shape-reconciliation.md` を参照する。

## pstack Verification

### Runtime Verification

対象は native/mise 系の変更範囲検証で、`mise run fmt`、`mise run check al-media`、`mise run lint al-media`、`mise run test al-media`、`mise run test-formal`、`mise run measure-formal-cost-smoke` はすべて exit 0、`git diff --check` と最終 `prek run --all-files` も exit 0 だった。logs は `native/` に保存した。

### Formal Verification

対象は Kani/SMT/mutation/matrix で、canonical target lane は 4/4 Pass、mutation lane は 4/4 assertion failure による意図した検出、byte-for-byte revert 後 post-revert lane は 4/4 Pass、cvc5 regression は Pass、coverage matrix validator は PASS だった。既存 regression 9 groups は 27/27 Pass だが、mandatory `mp4-table-finite-shape` は 5/6 verified / lane NotRun で、`mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact` が verification result に到達しなかった。final reconciliation 後も current fresh verdict は NotRun のままだが、この cost blow-up は main 既存の独立問題として issue #274 の Coordinator-owned follow-up slice へ分離し、historical pre-refactor Pass/cost を current assurance へ転用しない。

### pstack subagent review/verification

NotRun。ユーザー指定により subagent/worker を使わず、親 session で direct に調査・編集・検証したため、pstack subagent review/verification は実施していない。

## coverage matrix synchronization

- `node evidence/al274-kani-coverage-matrix/build-matrix.mjs`: exit 0、`harnesses=125, local=106, legacy=19, spike=12, proptest=14`（`../al274-kani-coverage-matrix/build-matrix-run.log`）
- `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`: exit 0、`validate-matrix: PASS canonical=125 local=106 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30`（`../al274-kani-coverage-matrix/validate-matrix-run.log`）
- matrix baseline は `7ff19f2003d8bb968f2fa59d460680b02cc30cb1`。新規 group `mp4-c1-spc2-outer-seam` の verdict path は post-revert canonical lane、既存 C1/MP4 regression group の verdict path は本 slice の regression evidenceへ同期した。`mp4-table-finite-shape` は current fresh NotRun を verdict path とし、historical pre-refactor Pass/cost は `historical_evidence` として明示する。MP4-TABLE-005 overall は NotRun に戻し、timeout/inconclusive を coverage へ数えない。

## main synchronization

最終検証前に `git fetch origin --prune` を実行した。`origin/main` は `7ff19f2003d8bb968f2fa59d460680b02cc30cb1` で、作業開始時の HEAD と同じであり、merge/rebase で取り込む追加差分はなかった（`git-fetch.txt`）。

## 残り NotRun / residual

MP4-PCM-EXTRACT-007 overall は Property overall NotRun のまま。C1-PC-SPC2-OL1 Pass を arbitrary prefix allocation、whole-loop arbitrary composition / induction、複数 iteration、Vec frame / allocation / reallocation、sentinel conversion、arbitrary spc/spc>=3、missing/trailing synthesis、stsc expansion、cross-language equivalence、parser whole-call、C2/C5へ転用しない。これらは coverage matrixでも Required / NotRun のまま管理する。

## hygiene / final checks

- `git diff --check`: exit 0（`native/git-diff-check.txt`）。CRLF に関する Git warning は working copy encoding の通知であり、whitespace error ではない。
- `mise exec -- prek run --all-files`: 初回は biome が generated matrix 側の formatting を修正したため exit 1（`native/prek-initial.log`）。修正後の再実行と最終確認はともに exit 0 / all hooks Passed（`native/prek-final.log`、`native/prek-final2.log`）。
- formatting 後に `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` を再実行し、exit 0 / `validate-matrix: PASS canonical=125 local=106 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30` を確認した。
