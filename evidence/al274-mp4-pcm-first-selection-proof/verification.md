# 検証結果: MP4 PCM first selection

基点は `78b7ced147550d2ee1e0791a966d69b81941037c`（PR #339 merge 済みの作業開始時 `origin/main`）。検証対象はこの slice の working tree であり、commit 後の SHA は PR 本文と merge 後 CI が確認する。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

[境界分析](boundary-analysis.md) を実装前に確定した。対象は MP4-PCM-EXTRACT-007 C6 の fixed 2-entry first PCM selection と、実 `decode_mp4` parser integration oracleである。MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2、Node.js v26.12.1 で実行した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 150 件、`tests/mp4.rs` 40 件を含む対象 suite |
| `mise run test-formal` | 0 | Pass。`formal_wav` 7 件、`formal_containers` 7 件 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical 100 / local 81 / legacy 19 を生成 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=100 local=81 legacy=19 spike=12 proptest=13 deterministic=8 properties=30 |
| `mise exec -- prek run --all-files` | 0 | Pass |

初回 lint は testkit writer の nested `if` に対する `clippy::collapsible_if` で失敗し、let-chain へ直して最終 lane は Pass した。prek の biome hook は生成/編集した JS/JSON の formatting を修正し、再実行で Pass した。これらは検証条件の弱化ではない。

## Parser integration oracle

`crates/al-media/tests/mp4.rs` の deterministic oracle 7 件は `mise run test al-media` で Pass した。

- `first_pcm_selection_uses_later_description_and_fixes_first_decoded_track`: 1 track 内の非 PCM description から後続 PCM description index 2 を選び、後続 valid track を secondary observation にする。
- `unsupported_first_pcm_description_is_not_replaced_inside_the_track`: unsupported width の先頭 PCM description が同 track の後続 supported descriptionへ置き換わらず、observation 後に次 trackへ進む。
- `mid_sample_failure_allows_selection_of_a_later_pcm_track`: mid-sample observation のあと後続 PCM trackを選ぶ。
- `empty_valid_pcm_stream_fixes_selection_before_later_pcm_tracks`: 有効な空 PCM streamの最初の `Ok` で選択を固定する。
- `compressed_only_sound_track_is_capability_observation_without_audio`: compressed/unsupported only は capability observationで、`audio` なしでも `decode_mp4` は失敗しない。
- `pcm_without_sample_table_is_observation_then_later_track_is_selected`: sample table を持たない PCM entryは observationで、後続 trackを選ぶ。
- `incomplete_sample_table_is_structural_error_not_track_fallback`: incomplete locating tableは structural `Malformed` で、track fallbackせず top-level errorになる。

testkit writer の `write_mp4_with_entries_and_tables` は複数 sample-description entryと `OmitAll` / `OmitSampleSizes` fixture生成にだけ使う。既存 `write_mp4` の既定出力契約は変えていない。

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。`#[kani::unwind(5)]` は fixed 2-entry scanと fixed 4-byte fourcc 比較の builtin 展開を覆う structural boundである。

### Required proof group

post-revert canonical command:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-proof/kani-post-revert mise run test-formal-kani
```

exit 0、lane verdict `pass`。raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_first_pcm_selection_len2_bounded_exact` | SUCCESSFUL | 9.916 s | 347564 KiB |

設計予算の 1 proof 600 秒以内・peak RSS 4 GiB 未満を満たす。timeout は Pass として扱っていない。

### Regression proof groups

最終 source に対して再実行した。

| group | exit / verdict | proofs | total elapsed | max RSS |
| --- | --- | ---: | ---: | ---: |
| `mp4-pcm-declaration` | 0 / pass | 2/2 | 10.998 s | 332272 KiB |
| `mp4-pcm-decode` | 0 / pass | 7/7 | 117.439 s | 522252 KiB |

raw log と verdict は `kani-regression-declaration/`、`kani-regression-decode/` にある。各 harness detail は同じ directory の `verdict.json` を正本とする。

## Mutation detection と byte-for-byte revert

semantic mutation は production `first_pcm_declaration` の scan に `.skip(1)` を挿入し、先頭 entry を常に飛ばす変更である。patch は [mutation-skip-first.diff](mutation-skip-first.diff) に記録した。diagnostic-only mutation ではない。

mutation lane:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-proof/kani-mutation mise run test-formal-kani
```

exit 1、lane verdict `fail`。`mp4_first_pcm_selection_len2_bounded_exact` は `VERIFICATION:- FAILED` で、失敗は scan contract の `assertion failed: index == 0`（および first-match unreachable に伴う `expect` failure）だった。unwinding assertion や runner error を検出証拠には使っていない。mutation lane costは 10.159 s / 312920 KiB。

復元は `mp4.rs.before-mutation` の byte-for-byte copyで行った。`cmp` は exit 0、復元後 SHA-256 は `532df2c1e6e1928c34f369bd66edb6c910fa85d17afc1700746467d220bc890b` で一致した。記録は `revert-check.txt`。post-revert laneは上記のとおり exit 0 / verdict `pass` で、これを canonical evidenceとする。

## Production connection と保証範囲

proof harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回していない。独立 oracle は既存 declaration proof の specification-level `expected_pcm_layout` を使い、capability の unsupported 判定は zero channel/sample rate gateと width matrixから独立に構成する。production `pcm_tracks` と extraction selection が同じ `first_pcm_declaration` を共有する構造は維持した。production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更していない。

証明範囲は固定 2 entry の declaration scanにおける first-match、skip-first、no-match complement、および unsupported capability non-skipに限る。parser oracleは実 byte containerに対する deterministic integration evidenceであり、whole-call symbolic proofではない。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 Property 全体: NotRun。C1/C2/C5 direct expansion、任意長 table/frame接続、len3+ scan、whole parser symbolic proofなどが残る。
- len3 以降の sample description scan、任意長 Vec、dynamic entry count、multi-chunk、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic: この sliceでは NotRun。
- f32 NaN sign/payload/quiet bit exactness: Accepted residual。NaN 分類は維持する。
- cost matrix assurance-pack 実測、runner/Daily tactical redesign: NotRun。この sliceの対象外。
- 未選択 Kani group、legacy timeout proofを含む全件 lane: NotRun。この sliceの必須検証ではない。
- 統合 CI: NotRun。merge後の main SHA に対する CI証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- docs index: NotApplicable/未同期。生成物は Coordinator が統合時に整備する。
