# 検証結果: MP4 PCM first selection len3

基点は `892f0fd3bc503a370490390aebaf2e8a91912396`（PR #396 merge 済みの作業開始時 `origin/main`）。検証済み implementation/proof head は `21468108c9c10ce7893edafb6a153bad6c99785d` であり、後続 commit は missing evidence log、audit schema、参照補完だけを追加する。implementation/proof boundary は変更していない。tested source inputs の SHA-256 は [tested-source-sha256.txt](tested-source-sha256.txt)、artifact manifest は [audit-trail.json](audit-trail.json) に記録した。audit manifest は committed Git blob bytesの lowercase hex SHA-256 を使い、commit が自分自身の commit idを内容へ含められないため exact final PR head は PR 本文へ記録する。

[境界分析](boundary-analysis.md) を実装前に確定した。対象は MP4-PCM-EXTRACT-007 C6 の fixed 3-entry first PCM selection と、実 `decode_mp4` parser integration oracle である。MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2、Node.js v26.12.1 で実行した。raw log は [normal-verification.log](normal-verification.log)。matrix/cost/prek の raw log は [build-matrix.log](build-matrix.log)、[validate-matrix.log](validate-matrix.log)、[cost-smoke.log](cost-smoke.log)、[prek.log](prek.log)。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 151 件、`tests/mp4.rs` 47 件を含む対象 suite |
| `mise run test-formal` | 0 | Pass。`formal_containers` 8 件、`formal_wav` 11 件、`pcm_nan_classification` 3 件 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass。final head `f62090b01e1fb19726b7a41fcc29d11e0102a0bc` で再実行した raw log は [nodecheck-runner.log](nodecheck-runner.log) |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical 126 / local 107 / legacy 19 / spike 12 / proptest 14 を生成 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=126 local=107 legacy=19 spike_excluded=12 proptest=14 deterministic=23 properties=30 |
| `mise run measure-formal-cost-smoke` | 0 | Pass。`errors: []` |
| `mise exec -- prek run --all-files` | 0 | Pass。biome formatting後の最終 lane |

## Parser integration oracle

`crates/al-media/tests/mp4.rs` に deterministic oracle `third_pcm_description_is_selected_after_two_compressed_entries` を追加し、`mise run test al-media` で Pass した。fixture は 1 track 内の sample description を `mp4a`、`ulaw`、`sowt` とし、`stsc` は description index 3を使う。oracleは production `decode_mp4` が 3 番目の PCM description の payloadを decode orderで選び、`pcm_tracks == [0, 1]`、PCM bytes/format、先頭 track固定、secondary observationを観測する。whole parser symbolic proofではない。

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。`#[kani::unwind(6)]` は fixed 3-entry scanと fixed 4-byte fourcc 比較を覆う structural boundである。

post-revert canonical command:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-len3 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-len3/kani-post-revert mise run test-formal-kani
```

exit 0、lane verdict `pass`。raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_first_pcm_selection_len3_bounded_exact` | SUCCESSFUL | 22.815 s | 316368 KiB |

設計予算の 1 proof 600 秒以内・peak RSS 4 GiB 未満を満たす。timeout は Pass として扱っていない。初回 pre-mutation canonical laneも 38.534 s / 356632 KiBで Passしたが、canonical evidenceは byte-for-byte revert後の laneとする。

## Mutation detection と byte-for-byte revert

semantic mutation は production `first_pcm_declaration` の scanに `.take(2)` を挿入し、scanを先頭 2 entryへ制限する変更である。patch は [mutation-take2.diff](mutation-take2.diff) に記録した。diagnostic-only mutationではない。

mutation lane:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-len3 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-len3/kani-mutation-take2 mise run test-formal-kani
```

exit 1、lane verdict `fail`。`mp4_first_pcm_selection_len3_bounded_exact` は `VERIFICATION:- FAILED` で、third-entry-only 領域を失うため選択 branchの `expect` failure になった。unwinding assertion や runner errorを検出証拠には使っていない。mutation lane costは 19.701 s / 316648 KiB。

復元は `mp4.rs.before-mutation` の byte-for-byte copyで行った。`cmp` は exit 0、復元後 SHA-256 は `e65dd31fbbcd877668af876d7f2dab8d268cc3c607aeab393ddac49a92ec00d0` で一致した。記録は [revert-check.txt](revert-check.txt)。post-revert laneは上記のとおり exit 0 / verdict `pass` で、これを canonical evidenceとする。

## Production connection と保証範囲

proof harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof内へ複製して実物判定を迂回していない。独立 oracle は specification-level `expected_pcm_layout` を使い、scan order/stop ruleを四場合で照合する。production `pcm_tracks` と extraction selectionが同じ `first_pcm_declaration` を共有する構造は維持した。production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics文言は変更していない。

証明範囲は固定 3 entry declaration scanの first-match、skip-first、skip-first-two、no-match complementに限る。parser oracleは実 byte containerに対する deterministic integration evidenceであり、whole-call symbolic proofではない。

## Cost matrix

matrix build/validateは Passし、新規 harnessは現行 registryの 107 canonical local memberに含まれる。一方、PR #396 の controlled assurance-pack measurementは当時の 106 memberの実測であるため、新規 len3 harnessを controlled pack wall timeへ補間していない。generated matrixの `current_registry_extension` は len3 harnessだけを `NotRun` controlled-pack extensionとして示し、selective lane evidenceだけを参照する。validatorは旧来の静的 group一覧ではなく measurement evidenceと現行 registryの差分で unmeasured extensionを判定する。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 Property 全体: NotRun。C1/C2/C5 arbitrary-length production connection、caller-loop composition、allocation/Vec growth、len4+ scan、whole parser symbolic proofなどが残る。
- len4 以降の sample description scan、任意長 Vec、dynamic entry count、multi-chunk、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic: この sliceでは NotRun。
- f32 NaN sign/payload/quiet bit exactness: Accepted residual。NaN 分類は維持する。
- 新規 harnessを含む controlled assurance-pack cost matrix全体の再測定、runner/Daily tactical redesign: NotRun。この sliceの対象外。
- 未選択 Kani group、legacy timeout proofを含む全件 lane: NotRun。この sliceの必須検証ではない。
- 統合 CI: NotRun。merge後の main SHA に対する CI証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- Ruviform還元: NotApplicable。新規の上流契約は確定しなかった。
