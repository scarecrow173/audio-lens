# C1-PC-OL1 production connection verification

## 対象と境界

対象は `C1-PC-OL1a`: production `build_chunk_map` の outer-loop body seam `append_chunk_map_entry` が、already-expanded `per_chunk` 長4・`spc=1`・非零代表 index `chunk_i=2` について `(spc, sd)` と `chunk_offsets` を同じ index で pair し、`ChunkMapBuilder::append_chunk` transition を1回適用すること。`Rejected` input の absorbing no-op と terminal result shapeも確認する。

除外し Required/NotRun のまま残す項目: symbolic index quantification、arbitrary prefix と index pairing の合成、whole outer-loop arbitrary composition/induction、複数 iteration、Vec frame/allocation/reallocation、usize/u32 sentinel、spc!=1、stsc expansion、cross-language memory-model equivalence、parser whole-call、C2/C5、Property overall。

## 実施済み証拠

- boundary freeze/decomposition: `boundary-analysis.md`。
- production seam: `crates/al-media/src/mp4.rs` の `append_chunk_map_entry`。loop body抽出のみで公開API・sample順・error precedence/message・parser契約を変えない。
- OL1a terminal probe: `KANI_JOBS=1 AL_KANI_HARNESSES=mp4_c1_caller_adapter_terminal_contract_bounded_exact AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-production-connection/kani-terminal-ol1a-probe mise run test-formal-kani`、Ubuntu/WSL2、lane verdict `pass`、wall 28.851s、peak RSS 2,376,472 KiB。raw log/verdict は同 directory。
- 既存 arbitrary-prefix adapter step proof は weakening せず direct `append_chunk` proof のまま維持した。OL1a seam witness は terminal harness側へ追加した。
- native validation log: `native/validation.log` に `mise run fmt`、`check al-media`、`lint al-media`、`test al-media`、`test-formal` を順に実行した記録がある。いずれも exit 0。

## symbolic index / arbitrary-prefix synthesis の計測済み blocker

最初は symbolic `chunk_i` と arbitrary prefix を1つの step proof に合成した。dynamic backing array、conditional initialization、target-entry assume、slice range 除去を試したが、CBMC verdict へ到達せず exit 1/15 だった。代表 log: `kani-step-probe/`、`kani-step-ol1a-probe/`、`kani-step-ol1a-probe2/`。program expression は 45,561 steps の元 proof から 46,259–48,796 steps、post-process は 3.9s 級から 15s 級へ増加した。これらは Pass ではなく、indexing quantification/symex cost が blocker なので OL1a へ分解した。

## mutation / revert

mutation 対象は production seam の `chunk_offsets[chunk_i]` を `chunk_offsets[0]` へ変える index pairing 破壊。byte-for-byte revert の SHA-256 と `cmp` は `mutation-index-pairing/` にある。初回・rerun・rerun2 の mutation lane は外部 WSL instability により incomplete であり、検出証拠として使わない。WSL reset 後の retry1 (`kani-mutation-index-pairing-retry1/`) は lane verdict `fail`、terminal harnessが `VERIFICATION:- FAILED`、step harnessは Pass。wall total 263.290s、max RSS 5,079,280 KiB。これを index pairing mutation の検出証拠とする。revert後 SHA-256 は `02969be7c6d061cd91ff0a484b4c47a5d023e8b3c70703bdc8da59864dc4dd4a`、`cmp-final.exitcode=0`。

## pstack Verification 分類

- Runtime Verification: native/mise/proptest 系は `native/validation.log` の fmt/check/lint/test/test-formal exit 0。post-merge CI は統合後証拠であり、この local evidence と混同しない。
- Formal Verification: OL1a terminal probe Pass。canonical post-revert lane、mutation lane、regression lanes の verdict は対応 directory の JSON/raw logを参照。incomplete/timeout/WSL infrastructure error は Pass にしない。
- pstack subagent review/verification: ユーザー指定により NotRun。subagent/worker を使わず親 session で direct に実施した。

## 残り NotRun / residual

MP4-PCM-EXTRACT-007 overall は Property overall NotRun のまま。OL1a Passを whole-loop arbitrary-length theorem、spc!=1、stsc expansion、allocation/Vec frame、sentinel conversion、cross-language equivalence、parser whole-call、C2/C5 へ転用しない。

## 追加 validation 記録

- WSL cvc5 regression: `wsl.exe -d Ubuntu -- bash -lc 'cd /mnt/g/orca/workspaces/audio-lens/al274-mp4-c1-connection && sh evidence/al274-mp4-c1-caller-loop-induction/check-c1-caller-loop-induction.sh'`、exit 0、`C1 caller-loop induction model: Pass`。raw: `regressions/c1-caller-loop-induction/output.txt`。
- `mise run measure-formal-cost-smoke`: exit 0、`errors: []`。raw: `native/measure-formal-cost-smoke.log`。
- mutation raw logでは `assertion failed: matches!(sticky, Err(MediaError::Malformed { ref reason }) if reason == "chunk offset overflows")` が Failed Checks に出ており、runner error/compile error/timeout/unwinding assertionではない assertion failure による検出である。

## regression / matrix 最終結果

- post-revert canonical lane: Pass、2/2、344.925s、max RSS 5,081,624KiB。
- regression lanes: `regression-summary.md` のとおり、mp4-c1-arbitrary-caller 1/1、mp4-c1-caller-success 1/1、mp4-c1-caller-loop 2/2、mp4-c1-size-exhaustion 1/1、mp4-c1-chunk-loop 1/1、mp4-c1-production-seam 1/1、mp4-pcm-connection 4/4、mp4-table-chunk-map 14/14 がすべて Pass。mp4-pcm-connection は 759.207s / 3,112,168KiB、mp4-table-chunk-map は 230.576s / 2,594,828KiB。costを成功根拠へ読み替えない。
- matrix: `node evidence/al274-kani-coverage-matrix/build-matrix.mjs` は harnesses=121/local=102/legacy=19/spike=12/proptest=14、`validate-matrix.mjs` は PASS。
- `mise exec -- prek run --all-files`: 初回/2回目は biome が `build-matrix.mjs` を整形したため exit 1、最終再実行は exit 0 / all hooks Passed。raw: `native/prek-final3.log`。
- byte hash: before `02969be7c6d061cd91ff0a484b4c47a5d023e8b3c70703bdc8da59864dc4dd4a`、mutated `a74cfa0bb7a8d9747f5f2e5165bc47027a7db90b27feeec5e4e777cd809050be`、reverted `02969be7c6d061cd91ff0a484b4c47a5d023e8b3c70703bdc8da59864dc4dd4a`、`cmp-final.exitcode=0`。
