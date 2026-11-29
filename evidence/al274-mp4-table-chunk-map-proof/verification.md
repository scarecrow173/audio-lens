# 検証結果: MP4 sample table stsc/chunk-map compositional proof

基点は `0e89c27690e7ab0e046d4ba48547969eeed3c213`（作業開始時の `origin/main`）。PR #302 merge commit が ancestor であることを `git merge-base --is-ancestor` exit 0 で確認した。最終検証前に `origin/main` `9b4a3545f95ea1cef1e26132f4adb06434e8df9c` へ fast-forward した。追加 commit は al-cli/docs/evidence であり、本 slice の `al-media` / Kani runner とは重ならないが、post-revert lane は merge 後に再実行した。

[境界分析](boundary-analysis.md) を実装前に確定し、direct multi-chunk materialization の solver/memory explosion を製品反例と区別して記録したうえで、最終 compositional boundary へ改訂した。ここに記録する Kani lane はすべて local bounded proof evidence であり、integration CI evidence ではない。統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

## Runtime Verification

host は Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2。生ログは `native/` にある。`mise run test-formal` は native Rust property test lane であり、Kani lane ではない。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass（`fmt.final.txt`） |
| `mise run check al-media` | 0 | Pass（`check-final.txt`） |
| `mise run lint al-media` | 0 | Pass（`lint.final.txt`） |
| `mise run test al-media` | 0 | Pass（`test-final.txt`） |
| `cargo test --locked -p al-media` | 0 | Pass（補助記録。127 lib tests、29 MP4 integration tests、13 registry tests、4 ruviform dep tests） |
| `mise run test-formal` | 0 | Pass。`formal_containers` 7 件、`formal_wav` 7 件 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass |
| `mise exec -- prek run --all-files` | 0 | Pass |

## Formal Verification

Kani は Windows host から canonical mise task 経由で起動し、runner が Ubuntu 24.04.4 LTS / WSL2 を検出した。Kani Rust Verifier 0.68.0、CBMC 6.11.0。probe raw output は `kani-canonical-entrypoint-env.txt`。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub がない。新規 proof の unwinding assertion failure は 0 件だった。

### Required canonical local proof lane

canonical entrypoint は direct `node tools/run-formal-kani.mjs` ではなく `mise run test-formal-kani` である。実際に実行したコマンド:

```sh
AL_KANI_HARNESS_GROUP=mp4-table-chunk-map AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-chunk-map-proof/kani-canonical-entrypoint mise run test-formal-kani
```

- exit: 0（`kani-canonical-entrypoint.exit`）
- lane verdict: pass（`kani-canonical-entrypoint/verdict.json`）
- result: 14/14 harness verified
- total harness elapsed: 580.185 s
- max observed RSS: 2,596,916 KiB
- raw output: `kani-canonical-entrypoint-lane.txt`、`kani-canonical-entrypoint/kani-mp4_*.txt`

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_stsc_chunk_samples_len0_bounded_exact` | SUCCESSFUL | 17.297 s | 90420 KiB |
| `mp4_stsc_chunk_samples_len1_bounded_exact` | SUCCESSFUL | 72.985 s | 618500 KiB |
| `mp4_stsc_chunk_samples_len2_chunks0_bounded_exact` | SUCCESSFUL | 51.417 s | 856484 KiB |
| `mp4_stsc_chunk_samples_len2_chunks1_bounded_exact` | SUCCESSFUL | 82.186 s | 1411580 KiB |
| `mp4_stsc_chunk_samples_len2_chunks2_bounded_exact` | SUCCESSFUL | 57.412 s | 775080 KiB |
| `mp4_stsc_chunk_samples_len2_chunks3_bounded_exact` | SUCCESSFUL | 146.109 s | 2596916 KiB |
| `mp4_chunk_map_helper_spc1_len0_reject_bounded_exact` | SUCCESSFUL | 15.689 s | 90968 KiB |
| `mp4_chunk_map_helper_spc1_len1_bounded_exact` | SUCCESSFUL | 21.901 s | 115176 KiB |
| `mp4_chunk_map_helper_spc2_len1_reject_bounded_exact` | SUCCESSFUL | 22.056 s | 123344 KiB |
| `mp4_chunk_map_helper_spc2_len2_bounded_exact` | SUCCESSFUL | 23.626 s | 153100 KiB |
| `mp4_chunk_map_end_to_end_empty_bounded_exact` | SUCCESSFUL | 24.645 s | 99120 KiB |
| `mp4_chunk_map_end_to_end_single_sample_bounded_exact` | SUCCESSFUL | 17.035 s | 435976 KiB |
| `mp4_chunk_map_end_to_end_short_sizes_reject_bounded_exact` | SUCCESSFUL | 10.357 s | 215200 KiB |
| `mp4_chunk_map_end_to_end_overlong_sizes_reject_bounded_exact` | SUCCESSFUL | 17.470 s | 440220 KiB |

設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす。最も重い proof は `mp4_stsc_chunk_samples_len2_chunks3_bounded_exact`（146.109 s / 2,596,916 KiB）だった。

`kani-canonical/` と `kani-post-revert/` は direct runner による補助記録である。canonical acceptance evidence は上記の `mise run test-formal-kani` laneであり、direct runner 記録を canonical lane 証拠として扱わない。post-revert direct lane（14/14 pass、151.571 s、max RSS 2,596,700 KiB）は mutation 復元後の同一 tree で proof が再び通ることを確認した補助証拠である。

### Regression local proof lanes

隣接 regression lane も canonical entrypoint `mise run test-formal-kani` で実行した。これらは local neighboring proof regression であり、integration/regression CI lane ではない。

| group | exact command | exit | result | harness elapsed | max RSS | command wall |
| --- | --- | ---: | --- | ---: | ---: | ---: |
| `mp4-scan` | `AL_KANI_HARNESS_GROUP=mp4-scan AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-chunk-map-proof/kani-mp4-scan-regression-entrypoint mise run test-formal-kani` | 0 | pass / 1/1 verified | 26.178 s | 119680 KiB | 29589 ms |
| `mp4-avi-boundary` | `AL_KANI_HARNESS_GROUP=mp4-avi-boundary AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-chunk-map-proof/kani-mp4-avi-boundary-regression-entrypoint mise run test-formal-kani` | 0 | pass / 2/2 verified | 14.056 s | 91192 KiB | 17553 ms |
| `mp4-pcm-declaration` | `AL_KANI_HARNESS_GROUP=mp4-pcm-declaration AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-chunk-map-proof/kani-mp4-pcm-declaration-regression-entrypoint mise run test-formal-kani` | 0 | pass / 2/2 verified | 5.391 s | 90056 KiB | 9483 ms |

| group | harness | verdict | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| `mp4-scan` | `mp4_box_scan_progress_bounded_exact` | SUCCESSFUL | 26.178 s | 119680 KiB |
| `mp4-avi-boundary` | `mp4_box_header_step_exact` | SUCCESSFUL | 8.878 s | 90536 KiB |
| `mp4-avi-boundary` | `avi_chunk_step_exact` | SUCCESSFUL | 5.178 s | 91192 KiB |
| `mp4-pcm-declaration` | `mp4_pcm_declaration_classification_exact` | SUCCESSFUL | 2.595 s | 90056 KiB |
| `mp4-pcm-declaration` | `mp4_pcm_capability_width_exact` | SUCCESSFUL | 2.796 s | 89864 KiB |

raw output は `kani-<group>-regression-entrypoint-lane.txt`、`kani-<group>-regression-entrypoint/verdict.json`、各 `kani-*.txt`。command 一覧は `kani-regression-entrypoints.txt`。completion-gate 修正前の `kani-mp4-scan-regression/` 等は direct runner の補助記録として残す。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `append_chunk_samples` の `checked_add` overflow rejection を除去し、`wrapping_add` へ変更した。対象は chunk offset overflow semantics であり、diagnostic-only mutation ではない。

- mutation lane verdict: `fail`。
- failed harness: `mp4_chunk_map_helper_spc1_len1_bounded_exact, mp4_chunk_map_helper_spc2_len1_reject_bounded_exact, mp4_chunk_map_helper_spc2_len2_bounded_exact, mp4_chunk_map_end_to_end_single_sample_bounded_exact`。
- lane summary: 4 harness failed verification / 10 verified。
- mutation raw log: `mutation/kani/`。
- 復元前後 SHA-256: `28bd3995103ae41aed919953db6ec3ec8d2c344c5c9d4bb856755c963ba03e66`。
- `cmp` exit 0。byte-for-byte copy `mutation/mp4.rs.before-mutation` で復元した。

## Production seam と保証範囲

proof harness は production `chunk_samples`、`append_chunk_samples`、`build_chunk_map` を直接呼ぶ。`append_chunk_samples` は behavior-preserving な production refactor として `build_chunk_map` から抽出し、production path から実際に呼ばれる。proof-only implementation で本物の判定を迂回していない。

証明範囲は boundary-analysis の compositional boundary に限る。multi-chunk end-to-end materialization、spc 3/4、sizes len 3/4、3 件以上 sample、stts/ctts、parser integration、PCM extraction/conversion、diagnostics、I/O、allocation、公開 API 全体 no-panic は証明していない。

## Cost comparison

限定比較は [cost-comparison.md](cost-comparison.md) に記録した。direct multi-chunk materialization は verdict 前に memory budget を超えた一方、最終 compositional Required canonical entrypoint lane は 14/14 pass、580.185 s、最大 RSS 2,596,916 KiB だった。direct runner の補助 lane と時間が異なるのは実行条件と cache 状態が異なるためで、canonical acceptance には canonical entrypoint の値を使う。

## Branch CI

PR #304 作成後の `ba1ecbdd95878706dce6ffef7597d2db9087bf65` と、completion-gate evidence commit 後の最終 head `ffe9067ad79ceca7e58ac8897405a20c15521fd8` に対して read-only で確認した。raw output は `ci/branch-ci-check.txt`。

```text
$ gh pr checks 304
no checks reported on the 'feature/274-mp4-table-chunk-map-proof' branch
gh_pr_checks_exit=1

$ gh run list --repo scarecrow173/audio-lens --branch feature/274-mp4-table-chunk-map-proof --limit 10 --json databaseId,workflowName,status,conclusion,event,headSha,url --jq .
[]
gh_run_list_exit=0

# final head re-check after completion-gate evidence commit
head=ffe9067ad79ceca7e58ac8897405a20c15521fd8
$ gh pr checks 304
no checks reported on the 'feature/274-mp4-table-chunk-map-proof' branch
gh_pr_checks_exit=1

$ gh run list --repo scarecrow173/audio-lens --branch feature/274-mp4-table-chunk-map-proof --limit 10 --json databaseId,workflowName,status,conclusion,event,headSha,url --jq .
[]
gh_run_list_exit=0
```

`.github/workflows/ci.yml` は `workflow_dispatch` のみを trigger に持ち、PR 作成/更新や branch push では起動しない。manual dispatch は実行していない。したがって branch CI は Pass ではなく **Unsupported** と記録する。main 検証は Daily CI / merge 後 main SHA の CI に委譲する。

## Ownership boundary

- docs index (`docs/**/README.md`) は Coordinator-owned の生成物なので触れていない。`git diff --name-only main...HEAD | grep -E '^docs/(.*/)?README\.md$'` の出力は空だった。
- PR #281 は read-only に状態確認のみ行い、編集・コメント・close・ready 化・head branch への push は行っていない。`gh pr view 281` は open/draft、head `feature/274-wav-range-proof` `2453360917e9b4fb16a8ae8f650c4b80f78398c8` を返した。
- raw output: `ci/ownership-boundary-check.txt`。

## NotRun / Unsupported / NotApplicable

- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この slice の必須検証ではない。
- 一度 `AL_KANI_HARNESS_GROUP` 指定漏れで全件 lane を開始した操作ミスは即時停止し、対象 group の証拠に使っていない。`actions.jsonl` に記録済み。
- integration CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- branch CI: Unsupported。理由は上記の workflow_dispatch-only 構成。
- GUI/hardware/audio-device gate: NotApplicable。
- Windows `os error 206`: 発生せず。
- `/usr/bin/time -v`: WSL Ubuntu で利用可能であり、全 Kani proof で max RSS を測定した。
