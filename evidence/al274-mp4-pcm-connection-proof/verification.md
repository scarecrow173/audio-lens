# 検証結果: MP4 PCM C1/C2/C5 connection closure

基点は `bb0bf2d44d6722ba9358fc730e0aa6296886a3d5`（PR #339/#340 merge 済み `origin/main`）。検証対象はこの slice の working tree であり、commit 後の SHA は PR 本文と merge 後 CI が確認する。最終検証前に `origin/main` を再取得し、同 SHA のままだったため merge commit は不要だった。ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA に対する CI 証拠で判定する。

[境界分析](boundary-analysis.md) を実装前に確定した。対象は MP4-PCM-EXTRACT-007 C1（sample table→chunk map）、C2（chunk map→sample extraction/copy）、C5（scalar→frame alignment/interleaving）の production seam 経由 one-step/prefix-transition proof、documented induction、parser oracle regression である。任意長 table/frame 合成を machine-checked theorem にしたものではなく、MP4-PCM-EXTRACT-007 Property overall は NotRun のままである。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2、Node.js v26.12.1 で実行した。出力と exit code は `native/` に保存した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 150 件、`tests/mp4.rs` 43 件、formal WAV/container integration 14 件、registry/testkit/ruviform suite を含む対象 package |
| `mise run test-formal` | 0 | Pass。`formal_wav` 7 件、`formal_containers` 7 件 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass |
| `mise exec -- node --check evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass |
| `mise exec -- node --check evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical 104 / local 85 / legacy 19 / spike 12 / proptest 13 を生成 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=104 local=85 legacy=19 spike=12 proptest=13 deterministic=11 properties=30 |
| `mise exec -- prek run --all-files` | 0 | Pass |

初回 lint/format の失敗は formatting と integer literal type annotation の修正で解消した。最終 lane は Pass であり、検証条件の弱化や lint suppression は行っていない。 evidence 追加時の pre-commit hook は raw text capture の末尾空白/EOF と JSON formatting を正規化したが、 verdict 行と計測値は変更していない。

## Parser oracle regressions

`crates/al-media/tests/mp4.rs` に deterministic parser oracle 3 件を追加した。いずれも `mise run test al-media` で Pass した。proptest には計上しない。

- `mixed_description_multi_chunk_table_copies_only_selected_pcm_in_decode_order`: 複数 sample description、複数 chunk、先頭 skip を通じて selected PCM だけが sample table の decode order で copy されることを確認する。
- `three_channel_integer_frames_preserve_generated_order_across_chunks`: 3ch width16 integer が chunk をまたいでも frame/channel 順を保つことを確認する。
- `float32_and_float64_streams_preserve_generated_frame_order`: width32 float と width64 float が複数 frame で generated stream order を保つことを確認する。

これらは Kani fixed-shape proof の外側にある 4+ entry、multi-chunk、3ch、generated float stream、parser integration を補完する deterministic evidence である。任意長 symbolic proof ではない。

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。

### Required proof group

post-revert canonical command:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-connection AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-connection-proof/kani-post-revert mise run test-formal-kani
```

exit 0、lane verdict `pass`。各 raw log に `VERIFICATION:- SUCCESSFUL` がある。これを final canonical evidence とする。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_chunk_map_prefix_step_bounded_exact` | SUCCESSFUL | 10.867 s | 448248 KiB |
| `mp4_extract_sample_bytes_prefix_step_bounded_exact` | SUCCESSFUL | 34.634 s | 979592 KiB |
| `mp4_decode_pcm_integer_prefix_step_width16_bounded_exact` | SUCCESSFUL | 102.403 s | 3158764 KiB |
| `mp4_decode_pcm_float_prefix_step_width32_bounded_exact` | SUCCESSFUL | 109.660 s | 3053332 KiB |

selected total は 257.564 s、max observed RSS は 3158764 KiB（約 3.01 GiB）。設計予算の 1 proof 600 秒以内・peak RSS 4 GiB 未満を満たす。timeout は Pass として扱っていない。pre-mutation canonical run も `kani-canonical/` にあり、4/4 pass、247.892 s / 3152612 KiB だったが、既定どおり revert 後 lane を正本にする。

### Regression proof groups

最終 source に対して、production seam が共有する隣接 group を再実行した。raw log と verdict は `kani-regression-*/` にある。

| group | exit / verdict | proofs | total elapsed | max RSS |
| --- | --- | ---: | ---: | ---: |
| `mp4-pcm-extraction` | 0 / pass | 5/5 | 37.682 s | 442668 KiB |
| `mp4-pcm-stream-copy` | 0 / pass | 2/2 | 182.438 s | 4026392 KiB |
| `mp4-pcm-decode` | 0 / pass | 7/7 | 106.353 s | 521948 KiB |

`mp4-pcm-stream-copy` の max RSS は 4026392 KiB（約 3.84 GiB）で、4 GiB 未満だが cost cliff に近い。いずれも timeout ではなく proof 完了の Pass である。

## Mutation detection と byte-for-byte revert

semantic mutation は次の 3 件である。diagnostic-only mutation ではない。diff は `mutation-revert/*.diff` に保存した。

| mutation | production semantic change | target harness | exit / lane | raw Kani result | elapsed / max RSS |
| --- | --- | --- | --- | --- | --- |
| `c1-chunk-cursor` | 後続 sample offset を advancing cursor ではなく chunk head へ固定 | `mp4_chunk_map_prefix_step_bounded_exact` | 1 / fail | `VERIFICATION:- FAILED`、追加 sample tuple 不一致 | 11.068 s / 447192 KiB |
| `c2-invert-description-filter` | sample-description equality filter を反転 | `mp4_extract_sample_bytes_prefix_step_bounded_exact` | 1 / fail | `VERIFICATION:- FAILED`、unselected skip/selected error の双方を検出 | 17.040 s / 621356 KiB |
| `c5-shift-wire-window` | wire window を `sample_index.saturating_sub(1) * width` へ移動 | `mp4_decode_pcm_integer_prefix_step_width16_bounded_exact` | 1 / fail | `VERIFICATION:- FAILED`、frame/channel output 値不一致 | 63.369 s / 2447128 KiB |

runner stdout には raw `VERIFICATION` 行が常に含まれないため、`expected_verification_failed` は lane exit code、lane verdict fail、および各 raw Kani log の `VERIFICATION:- FAILED` から判定した。unwinding assertion や runner/compile error を mutation 検出証拠には使っていない。集計は `mutation-summary.json`、詳細 log は `kani-mutation-*/` にある。

復元は各 mutation ごとに `mp4.rs.before-mutation` からの byte-for-byte copy で行った。`cmp` exit 0、復元後 SHA-256 は `c2cc0b19698e7b606fcc6500d5aa3db2eeb66a8fb1a544d15c686efe649d78e8` で一致した。記録は `revert-check.txt`。post-revert lane は上記のとおり exit 0 / verdict `pass` で、これを canonical evidence とする。

## Production connection と保証範囲

- C1 harness は production `append_chunk_samples` を 1 chunk transition で直接呼び、既処理 2 sample prefix の保持、2 sample 追加、offset/size/sd の full scalar complement、overflow/count failure complement を検査する。
- C2 harness は production `append_mp4_sample_bytes` を直接呼ぶ。`extract_sample_bytes` はこの seam へ移譲し、sample-description filter、unselected invalid skip、selected valid copy、selected invalid first error、prefix 非破壊を検査する。
- C5 harness は production `append_decoded_pcm_sample` / `decode_pcm_sample_at` を直接呼ぶ。`decode_pcm_bytes` は `sample_index` を明示する indexed loop になり、wire window `sample_index * width`、frame/channel output index、prefix 非破壊を検査する。
- proof は table parser、chunk-map builder、sample extraction、frame decode の間を production seam 経由で接続する。proof-only 複製 model を production 判定の代わりに使っていない。
- 任意長合成は、prefix-preserving step と deterministic induction argument を boundary 文書へ記録した documented induction である。Lean/TLA+ 等の machine-checked arbitrary-length theorem ではない。
- production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更していない。

## C1–C6 assembly verdict

C1–C6 の接続 evidence は assembly 表に記録した。C1/C2/C5 は本 slice の proof+oracle、C3/C4 は既存 stream/copy/decode validation/float conversion evidence、C6 は PR #340 の first selection proof+oracle である。ただし C1/C2/C5 の任意長合成は documented induction、C3/C4/C6 も全体合成の machine-checked theorem ではない。したがって MP4-PCM-EXTRACT-007 local proof evidence は揃ったが、Property overall を Pass に flip すると保証範囲の変更解釈になる。本 slice では Required / Property overall NotRun を維持し、flip 可否は Coordinator 判断に残す。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 Property 全体: NotRun。任意長 table/frame 合成、multi-chunk symbolic composition、len3+ scan、whole parser symbolic proof、diagnostics/I/O/allocation/公開 API 全体 no-panic は未証明。
- 4+ entry、大容量、generated stream の補完: deterministic parser oracle / proptest evidence。Kani exact proofではない。
- f32 NaN sign/payload/quiet bit exactness: Accepted residual。NaN 分類は維持する。
- len3+ scan 拡張、WAV selective formal、AVI residual、cost matrix assurance-pack 実測、runner/Daily redesign: NotRun。この slice の非目標。
- 未選択 Kani group、legacy timeout proofを含む全件 lane: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge後の main SHA に対する CI証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- docs index: NotApplicable/未同期。生成物は Coordinator が統合時に整備する。
