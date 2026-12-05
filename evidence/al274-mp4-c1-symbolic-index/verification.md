# C1-PC-OL1b symbolic index verification

## 対象と境界

対象は `C1-PC-OL1b`: production `build_chunk_map` の outer-loop body seam `append_chunk_map_entry` が、already-expanded `per_chunk` 長1..=4・全 entry `spc=1` の finite input shapeについて、symbolic `chunk_i`（`0 <= chunk_i < per_chunk.len()`）で `(spc, sd)` と `chunk_offsets` を同じ index で pair し、`ChunkMapBuilder::append_chunk` transition を1回適用すること。builder は empty initial `Building` と `Rejected` の両方を検査する。

長さ領域は symbolic length ではなく、長さ1/2/3/4の exhaustive finite case splitで覆った。各 case 内の `chunk_i` は symbolic、`sd` は full `u32` symbolic、sample size は `u8` symbolic から導いた positive scalar、entry の `sd` は distinct、offsetは distinct fixed scalar `[0, 16, 32, 48]` の prefixである。input shape をこれ以上広げず、arbitrary prefix allocation や whole-loop composition と合成しないことで CBMC costを bounded に保った。

除外し Required / NotRun のまま残す項目: arbitrary prefix allocation / adapter state frame との合成、whole outer-loop arbitrary composition / induction、複数 iteration、Vec frame / allocation / reallocation、usize/u32 sentinel conversion、`spc != 1`、stsc expansion、cross-language memory-model equivalence、parser whole-call、C2/C5、Property overall。

## 実装と boundary 適合

- boundary freeze: `boundary-analysis.md`。
- proof implementation commits: `ef186ad9`（symbolic index seam）、`83935db7`（symbolic assertion を sticky witness より前へ配置）。
- production seam `append_chunk_map_entry` の意味論、公開 API、sample 生成順、error precedence、error message、parser 契約は変更していない。`crates/al-media/src/mp4.rs` の差分は `#[cfg(kani)]` proof harness 内だけである。
- 既存 `mp4_c1_caller_adapter_step_arbitrary_prefix_exact` は変更していない。terminal harness `mp4_c1_caller_adapter_terminal_contract_bounded_exact` には、OL1a representative witnessを残したまま symbolic index cases を追加した。representative witnessを削除・弱置換していないため oracle weakening はない。
- runner registry、`tools/run-formal-kani.mjs`、`mise.toml`、timeout は変更していない。harness名と lane 登録も追加していない。

## 実行環境

`environment.txt` に記録したとおり、host は Windows x86_64 / MINGW64、Kani/CBMC/cvc5 は Ubuntu 24.04.4 LTS on WSL2 で実行した。cargo direct ではなく、canonical lane はすべて `mise run test-formal-kani` 経由である。`KANI_JOBS=1`、`AL_KANI_TIMEOUT_MS=600000` を使用した。

## Canonical proof result

### terminal-only cost probe（補助 evidence）

コマンド:

```sh
KANI_JOBS=1 AL_KANI_HARNESSES=mp4_c1_caller_adapter_terminal_contract_bounded_exact AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-symbolic-index/kani-terminal-symbolic-probe mise run test-formal-kani
```

結果: lane verdict `pass`、1/1、wall 172.336 s、max RSS 3,517,952 KiB。raw log の `VERIFICATION:- SUCCESSFUL`、Verification Time 140.059310 s。この probe は subset selection であり、最終 canonical Pass には使わない。

### pre-mutation canonical lane

コマンド:

```sh
KANI_JOBS=1 AL_KANI_HARNESS_GROUP=mp4-c1-caller-adapter AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-symbolic-index/kani-caller-adapter mise run test-formal-kani
```

結果: lane verdict `pass`、2/2、wall total 148.293 s、max RSS 5,081,408 KiB。raw log/verdict は `kani-caller-adapter/`。assertion reorder 前の初回 lane は `kani-caller-adapter-initial/` に保存し、これも 2/2 Pass だった。

### post-revert canonical lane（最終 canonical evidence）

コマンド:

```sh
KANI_JOBS=1 AL_KANI_HARNESS_GROUP=mp4-c1-caller-adapter AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-symbolic-index/kani-caller-adapter-post-revert mise run test-formal-kani
```

結果: lane verdict `pass`、2/2、wall total 199.528 s、max RSS 5,082,488 KiB、lane exit code 0。内訳は step proof 122.091 s / 5,082,488 KiB / Verification Time 106.696470 s / `/usr/bin/time` CPU 99%、terminal proof 77.437 s / 3,465,944 KiB / Verification Time 65.086110 s / CPU 100%。raw logは両 harnessとも `VERIFICATION:- SUCCESSFUL`。`KANI_JOBS=1` で runner 並列度は1、timeout・resource limit到達・infrastructure errorはない。verdict JSONは `kani-caller-adapter-post-revert/verdict.json`。

wall time差には compile/cache 状態と WSL 実行条件の差が含まれる。cross-condition の速度比を assurance evidence に使わない。

## mutation verification / byte-exact revert

mutation 対象は production seam の index pairing 破壊で、`append_chunk_map_entry` の `chunk_offsets[chunk_i]` を `chunk_offsets[0]` へ変更した。diff は `mutation-index-pairing/mutation.diff`。

hash と byte-exact revert:

- before SHA-256: `912023fcfbd07334f9bd766b32fc34968709539043bb00197506306575bcac0a`
- mutated SHA-256: `dba4601b6b95574a8aaad219dde8bed820cbda88120e38dbb7bb7885471f1d60`
- reverted SHA-256: `912023fcfbd07334f9bd766b32fc34968709539043bb00197506306575bcac0a`
- `cmp -s crates/al-media/src/mp4.rs evidence/al274-mp4-c1-symbolic-index/mutation-index-pairing/mp4.rs.before` exit code `0`（`mutation-index-pairing/cmp-reverted.exitcode`）

mutation lane コマンド:

```sh
KANI_JOBS=1 AL_KANI_HARNESS_GROUP=mp4-c1-caller-adapter AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-symbolic-index/kani-mutation-index-pairing mise run test-formal-kani
```

mutation lane verdictは `fail`、lane exit code 1 であり、これは期待どおりの検出である。step harness `mp4_c1_caller_adapter_step_arbitrary_prefix_exact` は direct `append_chunk` proofなので Pass、terminal harness `mp4_c1_caller_adapter_terminal_contract_bounded_exact` は exit 1 / `VERIFICATION:- FAILED` だった。timeoutではなく、`timedOut=false`、compile errorやrunner errorでもない。raw log では 4 of 710 checks failed (11 unreachable) で、失敗したのは symbolic index cases の accepted exactness assertion（`crates/al-media/src/mp4.rs` lines 2974, 2975, 2980）と、同じ production seamを使う sticky witness assertion（line 2991）である。unwinding assertion failureではない。symbolic casesでは len1は `chunk_i=0` だけなのでこの mutationと区別できず、len2/3/4の `chunk_i != 0` caseが wrong offsetを検出した。

mutation lane cost: total 686.566 s、max RSS 5,076,156 KiB。step proof 539.930 s / 5,076,156 KiB / CPU 100%、terminal proof 146.636 s / 2,560,420 KiB / CPU 101%。step proofは timeout上限600 s未満で verdictへ到達した。WSL instability retryは不要だった。mutation lane証跡は `kani-mutation-index-pairing/`、hash/cmp証跡は `mutation-index-pairing/`。

`mutation-index-pairing-pre-reorder/` と `kani-mutation-index-pairing-pre-reorder/` は assertion reorder前の予備確認であり、最終検出証拠には使わない。

## Regression / native validation

- WSL cvc5 regression: `wsl.exe -d Ubuntu -- bash -lc 'cd /mnt/g/orca/workspaces/audio-lens/al274-symbolic-index && sh evidence/al274-mp4-c1-caller-loop-induction/check-c1-caller-loop-induction.sh'`、exit 0、`C1 caller-loop induction model: Pass`。raw outputは `regressions/c1-caller-loop-induction/output.txt`。
- `mise run fmt`: exit 0（`native/fmt.log`）。
- `mise run check al-media`: exit 0（`native/check.log`）。
- `mise run lint al-media`: exit 0（`native/lint.log`）。
- `mise run test al-media`: exit 0（`native/test.log`）。
- `mise run test-formal`: exit 0（`native/test-formal.log`）。
- `mise run measure-formal-cost-smoke`: exit 0、`errors: []`（`native/measure-formal-cost-smoke.log`）。

Kani regression lanes は `run-regressions.sh` で `KANI_JOBS=1` / `AL_KANI_TIMEOUT_MS=600000` のまま順次実行した。最終集計は `regression-summary.md` を参照し、各 lane の raw verdict/logは `regressions/<group>/` にある。

## pstack Verification 分類

- Runtime Verification: `mise run fmt`、`check al-media`、`lint al-media`、`test al-media`、`test-formal`、`measure-formal-cost-smoke` はすべて exit 0。post-merge CI は統合後証拠であり、この local evidenceと混同しない。
- Formal Verification: post-revert canonical `mp4-c1-caller-adapter` lane Pass、mutation laneで terminal proofが assertion failureにより検出、WSL cvc5 regression Pass。timeout/infrastructure errorを Passにしていない。
- pstack subagent review/verification: ユーザー指定により NotRun。subagent/workerを使わず親sessionで directに調査・編集・検証した。

## 残り NotRun / residual

MP4-PCM-EXTRACT-007 overall は Property overall NotRun のまま。OL1b Passを arbitrary prefix allocation、whole-loop arbitrary composition / induction、Vec frame / allocation / reallocation、sentinel conversion、`spc != 1`、stsc expansion、cross-language equivalence、parser whole-call、C2/C5へ転用しない。これらは coverage matrixでも Required / NotRun のまま管理する。

## 最終 validation 記録

- 最終検証前に `git fetch origin --prune` を実行し、`origin/main` は `93b6092a3cc4e4b7d556721dbc25a75daa86cd65` のままだった。merge/rebase による追加差分はない。
- Kani regression lanes: `run-regressions.sh` が各 group に `KANI_JOBS=1 AL_KANI_HARNESS_GROUP=<group> AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-symbolic-index/regressions/<group> mise run test-formal-kani` を順次実行した。`mp4-c1-arbitrary-caller` 1/1、`mp4-c1-caller-success` 1/1、`mp4-c1-caller-loop` 2/2、`mp4-c1-size-exhaustion` 1/1、`mp4-c1-chunk-loop` 1/1、`mp4-c1-production-seam` 1/1、`mp4-pcm-connection` 4/4、`mp4-table-chunk-map` 14/14 がすべて lane exit 0 / verdict Pass。合計 25/25 proof。lane wall time の単純合計は 1,565.517 s であり、cache/compile 条件をまたぐ速度比には使わない。詳細は `regression-summary.md`。
- `mp4-pcm-connection` は 636.513 s / 3,096,528 KiB、`mp4-table-chunk-map` は 648.289 s / 2,591,544 KiB。いずれも timeout ではなく verdict へ到達した。cost を成功根拠へ読み替えない。
- coverage matrix: `node evidence/al274-kani-coverage-matrix/build-matrix.mjs` exit 0、harnesses=121/local=102/legacy=19/spike=12/proptest=14。`mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` exit 0、`validate-matrix: PASS canonical=121 local=102 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30`。raw log は `matrix/`。regression lanes の verdict pathも現行 evidence へ同期した。
- `mise run measure-formal-cost-smoke`: exit 0、`errors: []`（`native/measure-formal-cost-smoke.log`）。
- `git diff --check`: exit 0（`native/git-diff-check.txt`）。
- `mise exec -- prek run --all-files`: biome の自動整形が入った実行は exit 1 だったが（`native/prek-initial.log`、`native/prek-final.log`、`native/prek-final3.log`）、整形後は `native/prek-final2.log` と最終確認 `native/prek-final4.log` がともに exit 0 / all hooks Passed。`prek-final3` で generated matrix JSON が整形された後は、matrix validator を再実行して exit 0 / PASS を確認した。
