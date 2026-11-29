# Final implementation status

このファイルは作業中 scratch ではなく、completion-gate 修正後の最終状態を記録した snapshot である。active lane、未監視プロセス、未完了の mutation/regression/PR 作業は残っていない。

## Final state

- Branch: `feature/274-mp4-table-chunk-map-proof`
- PR: <https://github.com/scarecrow173/audio-lens/pull/304>
- Issue relation: `Refs #274`。Issue #274 は residual acceptance criteria が残る broad tracker なので、この PR で auto-close しない。
- Production seam: `build_chunk_map` から `append_chunk_samples` を behavior-preserving に抽出済み。
- Kani group `mp4-table-chunk-map`: 14 proof。registry total: 56 harness。
- proof pair は `(spc, sizes.len) = (1,0), (1,1), (2,1), (2,2)`。multi-chunk end-to-end materialization、spc 3/4、sizes len 3/4、3+ samples、stts/ctts、parser integration、PCM extraction/conversion は residual NotRun。

## Canonical local proof evidence

Canonical entrypoint は direct `node tools/run-formal-kani.mjs` ではなく `mise run test-formal-kani` で実走した。

```sh
AL_KANI_HARNESS_GROUP=mp4-table-chunk-map AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-chunk-map-proof/kani-canonical-entrypoint mise run test-formal-kani
```

- exit: 0
- lane verdict: pass
- result: 14/14 harness verified
- total harness elapsed: 580.185 s
- max observed RSS: 2,596,916 KiB
- raw evidence: `kani-canonical-entrypoint-lane.txt`、`kani-canonical-entrypoint/verdict.json`、`kani-canonical-entrypoint/kani-mp4_*.txt`、`kani-canonical-entrypoint.exit`

`kani-canonical/` と `kani-post-revert/` は direct runner による補助記録である。canonical acceptance evidence としては上記 canonical entrypoint を使う。

## Regression local proof evidence

Regression lane も canonical entrypoint で採り直した。これらは local neighboring proof regression であり、integration CI ではない。

| group | command | exit | result |
| --- | --- | ---: | --- |
| `mp4-scan` | `AL_KANI_HARNESS_GROUP=mp4-scan AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-chunk-map-proof/kani-mp4-scan-regression-entrypoint mise run test-formal-kani` | 0 | pass, 1/1 |
| `mp4-avi-boundary` | `AL_KANI_HARNESS_GROUP=mp4-avi-boundary AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-chunk-map-proof/kani-mp4-avi-boundary-regression-entrypoint mise run test-formal-kani` | 0 | pass, 2/2 |
| `mp4-pcm-declaration` | `AL_KANI_HARNESS_GROUP=mp4-pcm-declaration AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-chunk-map-proof/kani-mp4-pcm-declaration-regression-entrypoint mise run test-formal-kani` | 0 | pass, 2/2 |

## Mutation / revert

- semantic mutation: production `append_chunk_samples` の `checked_add` overflow rejection を `wrapping_add` へ変更。
- mutation lane verdict: fail。4 件の materialization proof が failure を検出し、10 件は verified のまま。
- byte-for-byte revert: pre/post SHA-256 はともに `28bd3995103ae41aed919953db6ec3ec8d2c344c5c9d4bb856755c963ba03e66`、`cmp` exit 0。
- raw evidence: `mutation/`。

## Runtime / hygiene

`mise run fmt`、`mise run check al-media`、`mise run lint al-media`、`mise run test al-media`、`mise run test-formal`、`node --check tools/run-formal-kani.mjs`、`prek run --all-files` はすべて exit 0。raw log は `native/` と `runtime/`。

## Branch CI / ownership boundary

- `gh pr checks 304`: `no checks reported on the 'feature/274-mp4-table-chunk-map-proof' branch`、exit 1。
- `gh run list --repo scarecrow173/audio-lens --branch feature/274-mp4-table-chunk-map-proof --limit 10 --json ...`: `[]`、exit 0。
- `.github/workflows/ci.yml` は `workflow_dispatch` のみを trigger に持ち、PR 作成/更新や branch push では起動しない。manual dispatch は実行していないため branch CI は Pass ではなく Unsupported。
- raw output: `ci/branch-ci-check.txt`。
- docs index (`docs/**/README.md`) は Coordinator-owned の生成物なので触れていない。branch diff に docs index はない。
- PR #281 は read-only に状態確認のみ行い、編集・コメント・close・ready 化・head branch への push は行っていない。
- raw output: `ci/ownership-boundary-check.txt`。

## Remaining work

この slice 自体に残る作業はない。residual NotRun scope は broad tracker Issue #274 に残るため、PR は auto-close しない。統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。
