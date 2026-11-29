# ruviform `ef848f5c` direct consumer oracle lane 実走記録（headless/evidence-only）

- 実施日: 2026-11-29
- 対象 Issue: `scarecrow173/audio-lens#127`（常設 tracker。本 slice では close しない）
- slice 種別: evidence-only。production code、test code、fixture、設定、docs、pinned baseline は変更していない
- 測定時の AL commit: `184c7bd0d5b2bb2c3398e492e18a20cd00b49ee9`（branch 作成時は `c16ff541…`、最終検証前に PR #306 取込後の `origin/main` へ fast-forward して再実走）
- branch: `chore/127-ef848f5c-headless-oracle`
- ruviform resolved SHA: `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11`
- OS: Windows（`MINGW64_NT-10.0-26300`, x86_64）
- toolchain: rustc/cargo 1.99.1、mise 2026.11.2、Node.js v26.12.1、prek 0.5.7
- 参照証跡: `evidence/al127/ef848f5c-verification.md`（PR #307 で実走済みの lane）
- oracle 契約参照: `docs/test-specs/issue-127-rf628-consumer-oracle.md`

本記録は PR #307 が未実走だった direct oracle lane と、CI に入らない frozen benchmark/performance lane を補う。PR #307 で実走済みの `fmt`、選択 check/test lane、`test al-analysis`、`test al-cli`、`test-formal`、`check-cli-headless`、UI/GPUI 系は再実走せず参照証拠とする。ローカル検証は変更範囲の検証であり、merge 後の対象 SHA に対する CI 証拠とは区別する。

## 対象 tuple と pin 実測

| 項目 | 値 |
| --- | --- |
| base `origin/main` | `184c7bd0d5b2bb2c3398e492e18a20cd00b49ee9` |
| AudioLens 測定 commit | `184c7bd0d5b2bb2c3398e492e18a20cd00b49ee9` |
| ruviform lockfile resolved SHA | `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` |
| ruviform package source 数 | 25、単一 SHA |
| OS/Arch | Windows / x86_64 |
| CPU | Intel64 Family 6 Model 158 Stepping 13, GenuineIntel、16 cores（bench harness の `measured_env`） |
| rustc | `rustc 1.99.1 (58cf8f9c3 2026-10-13)` |
| cargo | `cargo 1.99.1 (5f94df478 2026-08-27)` |
| mise | `2026.11.2 windows-x64` |

`mise run check-ruviform-lock` は exit 0 で `ef848f5c…`・25 packages を確認した。`mise run check-ruviform-rev` も exit 0 で、lockfile-primary・25 lockfile sources・単一 SHA を確認した。pin の分裂・不一致はなかった。生出力は [lane-output/check-ruviform-lock.log.txt](lane-output/check-ruviform-lock.log.txt) と [lane-output/check-ruviform-rev.log.txt](lane-output/check-ruviform-rev.log.txt) に残した。

## lane 実走一覧

canonical lane はすべて `mise run` 形で実行した。cargo を直接実行した lane はない。`test al-analysis ruviform_stamp` だけは provenance stamp の補助確認として実行した targeted lane であり、PR #307 の canonical `test al-analysis` 実施済み記録を置き換えるものではない。

| lane | exit | wall time | 実測結果 | verdict |
| --- | ---: | ---: | --- | --- |
| `mise run check-ruviform-lock` | 0 | 1s | ruviform `ef848f5c…`、25 packages、単一 SHA | Pass |
| `mise run check-ruviform-rev` | 0 | 0s | lockfile-primary、25 lockfile sources、単一 SHA | Pass |
| `mise run test al-media` | 0 | 14s | 223 passed / 0 failed / 0 ignored（lib 132、aac 6、formal_containers 7、formal_wav 7、golden 12、ingest 10、mp4 32、registry 13、ruviform_deps 4、doc-tests 0） | Pass |
| `mise run test al-locate` | 0 | 38s | 95 passed / 0 failed / 2 ignored（lib 57 pass+2 ignored、argmax 1、golden 16、locate 12、prepared 7、ruviform_deps 2） | Pass（ignored 2 件は NotRun） |
| `mise run test al-job` | 0 | 2s | 40 passed / 0 failed / 0 ignored（lib 18、hooks 4、resume 17、ruviform_deps 1） | Pass |
| `mise run test al-dataset` | 0 | 7s | 46 passed / 0 failed / 0 ignored（lib 24、export 8、integration 14） | Pass |
| `mise run bench-frozen` | 1 | 321s | kernel 4 cell pass。pipeline 3 cell は lag/stage/rep divergence 0、性能閾値内だが fingerprint pin diff 各 11 で gate fail | Fail |
| `mise exec -- prek run --all-files` | 0 | 3s | 全 hook pass。初回は evidence 内の BOM/biome 整形で exit 1 となり、hook が修正した後の第 2 回で pass | Pass |
| 補助: `mise run test al-analysis ruviform_stamp` | 0 | 16s | 2 passed / 0 failed / 94 filtered out。`ruviform_stamp_records_dependency_identity` と `with_ruviform_stamp_requires_object_params` | Pass（補助 lane） |

`bench-frozen` の wall time 321s には、bench profile コンパイル（cargo 表示で約 20s）を含む。test lane の wall time も、その worktree で必要になった compile/link 時間を含む。

## 旧 task 名と現行 canonical lane の対応

Issue #127 転記行の `mise run check-ci`、`mise run lint-ci`、`mise run test-ci` は現行 `mise.toml` に存在しない task 名である。現行の workspace 全体 lane は `check-full`、`lint-full`、`test-full` であり、`mise.toml` 上の対応は次のとおりである。

| Issue 転記の旧名 | 現行 canonical lane | 本 slice の扱い |
| --- | --- | --- |
| `mise run check-ci` | `mise run check-full` | NotRun/Deferred。必須 lane に含めず、全体検証は Daily/branch CI または後続 slice の CI 証拠接続に委譲する |
| `mise run lint-ci` | `mise run lint-full` | NotRun/Deferred。同上 |
| `mise run test-ci` | `mise run test-full` | NotRun/Deferred。同上 |
| `mise run fmt` | `mise run fmt`（現行も同名） | PR #307 が exact target に対し exit 0 を記録済み。本 slice では再実走せず参照証拠とする |
| `mise run check-cli-headless` | `mise run check-cli-headless`（現行も同名） | PR #307 が exit 0・10 headless crates に GUI framework deps なしを記録済み。本 slice では再実走せず参照証拠とする |

存在しない task を実行済みとは記録しない。`check-ci-workflow` と `check-ci-tracker-workflows` は workflow 構造検査であって、旧 `check-ci` の後継の全体 Rust check lane ではない。

## Issue 受入行ごとの分類

| Issue 受入行 / 観点 | verdict | 根拠 |
| --- | --- | --- |
| pin/lockfile の単一 resolved SHA | Pass | `check-ruviform-lock` と `check-ruviform-rev` が単一 `ef848f5c…`・25 source を exit 0 で確認 |
| Media ingest direct lane | Pass | `test al-media` 223 pass。WAV/AVI/MP4/AAC、PCM format/bit depth/scale、PTS/DTS/timebase、packet/timing provenance、corrupt/truncated/EOF、discontinuity/drop/dup、decode unavailable を含む既存 oracle が pass |
| Media ingest: silence の独立 fixture | NotRun | `test al-media` に無音入力の独立 ingest fixture はなかった。silence 系は `test al-locate` / 参照済み `test al-analysis` に存在するが、media ingest oracle へ繰り上げない |
| Media ingest: device underrun | Unsupported | 本 lane は file-based ingest であり、capture device の underrun 境界を持たない。timestamp gap/discontinuity の file-based observation とは区別する |
| DSP/解析 direct lane | Pass | `test al-locate` 95 pass。exact/gain/EQ/filter/silence/long source/drift/skip/multichannel/residual/periodic/low-coherence golden が pass。f64 normalized PCM、NCC/GCC-PHAT、Validity/consensus の evidence を含む |
| DSP/解析: cargo ignored test | NotRun | `decode::tests::pcm_view_measure_three_paths_large_fixture` と `prepared::tests::bench_prepare_many_parallel_vs_sequential` は ignored であり pass に数えない |
| DSP/解析: rf628 oracle / NaN / gap / support_count / precision stamp | Pass（参照証拠）+ Pass（補助） | PR #307 の `test al-analysis` 151 pass・rf628 oracle 7 pass を参照。加えて本 slice の補助 targeted lane `test al-analysis ruviform_stamp` が 2 pass で `precision=f64` と lockfile 由来 rev の単一経路を確認 |
| Offline/Output direct lane | Pass | `test al-dataset` 46 pass。portable deterministic export、unsafe name reject、POSIX/Windows/UNC absolute path shrink/sanitize、fail-closed sanitize、rerun failure時の last verified package 保持、DatasetReader 再読込/round-trip が pass |
| Job/Dataset direct lane | Pass | `test al-job` 40 pass。stage resume、cancel、partial artifact、manifest save/load、lock、dependency violation、artifact regeneration/lineage が pass |
| decoder/stage provenance の rev/precision stamp | Pass（実測できた範囲） | `test al-media` の ingest oracle が decoder backend/version/settings rev を `al_core::RUVIFORM_REV` に一致させた。`al_core::RUVIFORM_REV` は build script が workspace `Cargo.lock` の単一 ruviform SHA から fail-closed で導出し、本 slice の lock lane は `ef848f5c…` を確認した。precision stamp は補助 lane と PR #307 の rf628 oracle が確認 |
| 性能・OS: Windows headless frozen benchmark | Fail | `bench-frozen` は kernel 4 cell pass、pipeline の性能閾値は内側だが、pipeline 3 cell が pinned baseline fingerprint diff で gate fail。詳細は後述 |
| 性能・OS: memory/CPU 観測 | Pass（補助観測） | benchmark process を 500ms 間隔で 571 samples 観測し、最大 working set 1,175,257,088 bytes、最大 paged memory 1,297,289,216 bytes、総 CPU time 396.156s を記録。hard assert にはしない |
| macOS/Linux OS-L1、3OS integrated CI | Deferred/NotRun | 本 slice は Windows local/headless。Daily/branch CI と Coordinator の統合受入に委譲する |
| real GUI-L2、pixel/OS input、EXT-L3 | Deferred/NotRun | interactive Windows desktop、実 window/pixel/input、外部 endpoint は本 slice の範囲外。headless pass を実機 pass に繰り上げない |
| cross-consumer exact consumer-verify | Deferred/NotRun | ruviform/audio-lens/synvelis tuple、rf#219/#294 形式の正式報告は本 slice の範囲外 |

## Media ingest oracle の内訳

`mise run test al-media` は exit 0 で、対象ファイル別には `ingest.rs` 10 pass、`golden.rs` 12 pass、`mp4.rs` 32 pass、`aac.rs` 6 pass、formal suite 14 pass を含む 223 pass だった。個別の主な oracle は次のとおりである。

| 観点 | 実測した既存 test | verdict |
| --- | --- | --- |
| WAV PCM metadata、f64 artifact、decoder provenance | `ingest_wav_produces_pcm_and_metadata_artifacts` | Pass。`pcm_s16le`、48kHz、2ch、decoded_pcm byte長が sample 数×8、decoder backend/version/settings rev が `al_core::RUVIFORM_REV` と一致 |
| 再現性・入力変更・pin なし入力 | `same_input_reproduces_same_hash`、`input_changed_after_creation_fails_explicitly`、`unpinned_input_via_struct_literal_is_rejected` | Pass |
| ingest resume | `resume_reuses_completed_ingest_artifacts` | Pass |
| AVI ingest、movi order timing、video facts | `ingest_avi_produces_pcm_metadata_and_video_facts` | Pass。video/audio の stream timestamps、movi_order origin、frame luminance/diff を保持 |
| undecodable audio / compressed-only partial ingest | `avi_with_undecodable_audio_still_ingests_observations`、`case_compressed_only_mp4_ingest` | Pass。PCM 不在を integrity observation として保持し、metadata/timing/video facts を silent に欠落させない |
| malformed/corrupt input | `malformed_avi_fails_explicitly`、formal WAV/container の arbitrary/truncated input tests | Pass。panic ではなく explicit malformed/input unavailable 境界 |
| AVI/MP4 CFR/VFR/PTS/DTS/timebase | `case_cfr_timestamps_avi`、`case_cfr_timestamps_mp4`、`case_vfr_packets_avi`、`case_vfr_stts_mp4`、`case_ctts_reorder_mp4` | Pass。movi order/sample table 由来の timestamp、timebase、DTS series、ctts reorder を保持 |
| AV offset/drift/drop/dup | `case_known_av_offset_avi`、`case_known_av_offset_mp4`、`case_av_drift_avi`、`case_drop_frame_avi`、`case_dup_frame_chunk_avi` | Pass |
| MP4 PCM endianness/bit depth/scale | `case_pcm_roundtrip_mp4`、`sowt_and_twos_decode_with_correct_endianness`、`in24_and_in32_decode_big_endian_signed_pcm`、`raw_unsigned_8bit_pcm_uses_centered_integer_scale`、`lpcm_unsigned_integer_uses_centered_integer_scale` | Pass。integer PCM を centered scale で f64 へ写し、暗黙の f32 化を示す結果はなかった |
| AAC in MP4 | `aac_lc_mp4_decodes_audio_via_ruviform`、`aac_lc_mono_mp4_decodes_audio_via_ruviform`、`multi_track_mp4_selects_first_decodable_audio`、`ingest_stage_writes_decoded_pcm_for_aac_mp4` | Pass。AAC decode output、frame数、finite sample、ruviform backend attempts/native track provenance を確認 |
| EOF/truncation/mid-sample | `sample_past_eof_is_structural_failure_for_all_codecs`、`mid_sample_pcm_data_is_integrity_observation_not_failure`、`incomplete_pcm_frame_is_local_malformed_in_direct_and_registry` | Pass |

この lane は raw PTS/DTS/timebase と decoder/backend provenance を保持し、捏造 timestamp や silent fallback を許さない既存契約を direct に再確認した。一方で、media ingest の無音独立 fixture と device underrun は上記のとおり NotRun/Unsupported であり、pass に繰り上げない。

## DSP/解析 oracle の内訳

`mise run test al-locate` は exit 0 で、`golden.rs` 16 pass、`locate.rs` 12 pass、`prepared.rs` 7 pass、library 57 pass（2 ignored）、`argmax_tie_characterization` 1 pass、ruviform deps 2 pass だった。主な golden は次のとおりである。

| 観点 | 実測した既存 test | verdict |
| --- | --- | --- |
| exact/gain/filtered insert | `case_exact_insert`、`case_gain_insert`、`case_eq_filtered_insert` | Pass。±64 sample 程度の位置 oracle と mixer gain を確認 |
| silence / insufficient energy | `case_silence_boundary`、`pinned_silence_no_false_peak` | Pass。無音で偽ピークを受理せず validity を保持 |
| periodic ambiguity / consensus | `case_periodic_source_locates_at_phase_consistent_position`、`pinned_periodic_everywhere_not_accepted_at_wrong_phase` | Pass。full_ncc/spectral_envelope/band_ncc/gcc_phat の evidence と ambiguity を区別 |
| low coherence | `pinned_low_coherence_no_inflated_lag` | Pass。弱い相関ピークを consensus で受理しない |
| long source / offset / drift / skip | `case_long_source_constant_offset`、`case_long_source_linear_drift`、`case_skip_and_resume` | Pass。continuous/drift/skip segment と rate oracle を保持 |
| multichannel/downmix/residual | `case_multichannel_downmix`、`case_bgm_masks_quiet_source`、`case_bgm_residual_search` | Pass。channel mixer、残差探索、masking 時の非受理を確認 |
| f64 normalized PCM | `a15_normalized_pcm_f64le_bytes_are_exact`、`normalized_pcm_applies_integer_scale_once`、`pcm_view_matches_oracle_across_scales_and_channels` | Pass。integer scale を二重適用せず f64le byte contract を保持 |
| NCC/GCC-PHAT/prepared evidence | golden consensus tests、`prepared_methods_keep_all_global_evidence_exactly`、`cached_band_response_is_exactly_the_existing_full_interval_filter` | Pass |

`NaN`、gap、`support_count`、feature record の `params.ruviform.precision=f64` は direct locate lane ではなく rf628 consumer oracle の領域である。PR #307 は exact target に対して `test al-analysis` 151 pass・rf628 oracle 7 pass を記録済みであり、本 slice ではその重複実走を避けた。補助 targeted lane `test al-analysis ruviform_stamp` は、`precision=f64`、rev が `al_core::RUVIFORM_REV` に一致すること、params object への stamp 挿入を 2 pass で再確認した。

2 件の ignored test は実行されなかった。`decode::tests::pcm_view_measure_three_paths_large_fixture` は large real-size fixture を explicit 実行するための test、`prepared::tests::bench_prepare_many_parallel_vs_sequential` は benchmark 的な ignored test である。これらを pass には数えない。

## Offline/Output oracle の内訳

`mise run test al-dataset` は exit 0 で、`export.rs` 8 pass、`integration.rs` 14 pass、library 24 pass だった。

| 観点 | 実測した既存 test | verdict |
| --- | --- | --- |
| portable deterministic export | `export_package_is_portable_deterministic_and_manifested` | Pass。export manifest/golden snapshot が決定的で、display product/static report を含まない |
| unsafe export name / path traversal | `export_name_rejects_unsafe_directory_names` | Pass。`../keep` 等を拒否し sentinel を保持 |
| POSIX/Windows/UNC absolute path | `export_sanitizes_dataset_json_artifacts` | Pass。foreign convention の POSIX/Windows/UNC absolute path が file name へ shrink し、Unicode名・relative/path-likeでない文字列を壊さない |
| config 内 absolute path | `export_shrinks_absolute_paths_inside_config` | Pass。host path を export package に残さない |
| fail-closed sanitize | `export_fails_closed_when_a_text_artifact_cannot_be_sanitized` | Pass。非 JSON text 内の private path を検出し、partial staging を残さない |
| rerun failure / verified package | `export_rerun_failure_keeps_the_last_verified_package` | Pass。失敗した rerun が last verified package を破壊しない |
| independent reader / round-trip | `tensor_and_audio_round_trip_via_dataset`、`large_table_range_and_column_reads`、`run_and_resume_materializes_dataset`、`decoded_inputs_materialize_as_wav` | Pass。materialized dataset を reader 経由で再読込できる |
| manifest identity/corruption | `open_or_create_validates_identity`、`corrupt_manifest_with_completed_analysis_refuses` | Pass。corrupt manifest を silent recreate しない |

`test al-cli` の 50 pass（full_pipeline/export command を含む）は PR #307 で exact target に対し実走済みであり、本 slice では参照証拠とする。

## Job/Dataset oracle と provenance stamp

`mise run test al-job` は exit 0 で、`hooks.rs` 4 pass、`resume.rs` 17 pass、library 18 pass、ruviform deps 1 pass だった。

| 観点 | 実測した既存 test | verdict |
| --- | --- | --- |
| failed stage と partial artifact 保持 | `failed_stage_preserves_completed_artifacts_and_resume_completes`、`manifest_exists_for_failed_first_stage_and_resume_works` | Pass。completed artifact を保ち、failed/pending だけを resume する |
| resume no-op / rerun 区別 | `resume_after_full_success_is_a_noop`、`reexecution_issues_a_new_job_id_and_manifest`、`rerun_of_same_job_id_is_rejected` | Pass |
| cancel | `cancel_before_first_stage_runs_nothing`、`cancel_between_stages_leaves_pending_and_manifest_persisted` | Pass。cancel 時に stage body/pending 状態と manifest を保持 |
| lock | `concurrent_resume_of_same_job_is_rejected`、`leftover_lock_file_does_not_block_run` | Pass。held lock と stale file を区別 |
| dependency violation | `dependency_order_violation_is_rejected`、`dependency_listed_after_dependent_is_rejected`、`duplicate_stage_in_plan_is_rejected` | Pass |
| artifact integrity/regeneration | `resume_regenerates_missing_completed_artifact`、`resume_regenerates_truncated_byte_len_artifact`、`resume_regenerates_dir_artifact_with_missing_member` | Pass。存在・byte_len・directory member の partial 状態を検出して再生成 |
| manifest/lineage | `manifest_reconstructs_artifact_lineage` | Pass |

decoder provenance については、`test al-media` の WAV ingest oracle が `decoder.backend=ruviform`、`decoder.version=al_core::RUVIFORM_REV`、`decoder.settings.ruviform.rev=al_core::RUVIFORM_REV` を確認した。`al_core::RUVIFORM_REV` は `crates/al-core/build.rs` が workspace `Cargo.lock` 内の ruviform git source を単一 SHA でなければ build fail にする経路で導出する。本 slice の lock lane が単一 `ef848f5c…` を確認したため、現行 rev との照合は成立する。

stage feature record 側の precision stamp については、補助 targeted lane が `precision=f64` と rev stamp の単一経路を 2 pass で確認した。gap/NaN/support_count を含む end-to-end の rf628 oracle は PR #307 の 151 pass 記録を参照する。既存 direct job lane だけでは artifact JSON の literal `ef848f5c…` を印字照合しないため、その部分を新規 test を追加して埋めてはいない。

## frozen benchmark / performance 実測

`mise run bench-frozen` は exit 1、wall time 321s だった。これは manual/opt-in lane であり、CI bench lane は存在しない。実行は `--test` smoke ではなく既定の `run` mode・reps=7 である。JSONL 生出力は [lane-output/bench-frozen.stdout.log.txt](lane-output/bench-frozen.stdout.log.txt)、抽出 summary は [lane-output/bench-frozen-summary.json](lane-output/bench-frozen-summary.json) に残した。

### gate 結果

| cell | verdict | errors | 主な数値 |
| --- | --- | ---: | --- |
| `kernel/full_ncc` | pass | 0 | ratio 69.046x（min 32.186）、production median 23.957ms |
| `kernel/band_ncc` | pass | 0 | ratio 11.952x（min 6.627）、production median 138.896ms |
| `kernel/gcc_phat` | pass | 0 | ratio 59.451x（min 23.649）、production median 27.804ms |
| `kernel/spectral_envelope` | pass | 0 | ratio 10.634x（min 6.322）、production median 155.728ms |
| `pipeline/e2e`（WAV） | fail | 11 | wall median 9.456s、norm 5.709x（max 7.93）、locate norm 3.213x（max 4.64） |
| `pipeline/avi` | fail | 11 | wall median 9.748s、norm 5.885x（max 7.96）、locate norm 3.339x（max 4.69） |
| `pipeline/mp4` | fail | 11 | wall median 14.326s、norm 8.650x（max 13.05）、locate norm 3.303x（max 5.67） |

pipeline 3 cell では、`stage_failed=0`、`lag_mismatch=0`、`fingerprint_rep_divergence=0` だった。fail の直接理由は、pinned baseline との fingerprint 差分が各 cell 11 件で、`errors>0` に計数されたことである。性能閾値（e2e norm と locate norm）は 3 cell とも pinned baseline の閾値内だった。

stage wall の median は、WAV/AVI cell では locate が約 5.3-5.5s、export が約 2.0-2.1s で支配的だった。MP4 cell では locate 5.471s、export 3.278s、ingest 1.936s、cheap_analysis 1.126s、expensive_analysis 1.128s、dataset 0.722s だった。完全な stage breakdown は summary JSON に記録した。

### CPU/memory 観測

benchmark harness の `measured_env` は CPU `Intel64 Family 6 Model 158 Stepping 13, GenuineIntel`、16 cores、Windows/x86_64、rustc 1.99.1、repo `184c7bd…`、ruviform `ef848f5c…` を記録した。

補助観測として、[watch-frozen-process.ps1](watch-frozen-process.ps1) が benchmark process `frozen_pipeline-e11f4a5bf1300dec` を 500ms 間隔で 571 samples 観測した。最大 working set は 1,175,257,088 bytes（約 1.09 GiB）、最大 paged memory は 1,297,289,216 bytes（約 1.21 GiB）、最終観測時点の総 CPU time は 396.156s だった。サンプリング観測であり hard assert にはしない。観測 JSON は [lane-output/bench-frozen-process-memory.json](lane-output/bench-frozen-process-memory.json) にある。

### pinned baseline drift と切り分け

pinned baseline `crates/al-service/benches/frozen/baseline.al257.json` の `measured_env` は、repo `7423546f…`、ruviform `e4c9f6f0715da3ac479f8c437d21a021327e51da` を持つ。現行測定は repo `184c7bd…`、ruviform `ef848f5c…` であり、少なくとも ruviform SHA と AudioLens repo SHA の両方が baseline と異なる。

fingerprint 正規化は JobId・時刻・record-only field・絶対パスを除くが、`params.ruviform.rev` や decoder provenance の rev 文字列を除く仕組みではない。したがって、今回の 11 件/cell の pin diff は ruviform provenance rev drift を含む既知の baseline drift と矛盾しない。実際、rep 間 divergence は 0 であり、stage failure と lag mismatch も 0 だった。

ただし、通常 run の JSONL は差分ファイル名を出力しない。`--write-baseline` による candidate 生成は本 slice の範囲外と指定されているため、11 件がすべて rev stamp 差分であり behavior diff を含まないことまでは証明していない。現時点の分類は「pinned baseline drift による gate fail。製品不具合または ruviform `ef848f5c` 起因の非退行は未確定。candidate diff/repin review が必要」である。al#274 の進行中変更に起因すると示す証拠はなく、main の既存破損や環境 flaky とも断定しない。rep 間で deterministic だったため、単純な flaky ではない。

本 slice は baseline の repin、再生成、昇格を行わなかった。fail を隠すための test 無効化、閾値緩和、`#[allow]` 追加も行わなかった。

## 失敗・skip・env missing の切り分け

| 事象 | 分類 | 切り分け |
| --- | --- | --- |
| `bench-frozen` exit 1 | Fail | pipeline fingerprint pin diff。機能実行自体は stage_failed=0、lag_mismatch=0、rep divergence=0。baseline measured_env drift と矛盾しないが、file-level attribution は未取得 |
| `prek run --all-files` 初回 exit 1 | 自分の scope 内の整形差分 | evidence 内 JSON の BOM除去と biome 整形が必要だった。hook の修正を受け入れ、第 2 回 exit 0 を確認した。スコープ外の失敗ではない |
| `test al-locate` の ignored 2 件 | NotRun | large fixture / benchmark 的 ignored test。cargo test の既定実行では走らず、pass に含めない |
| mbx の `absolute path has no stable cache mapping` warning | 環境上の非 fatal warning | ruviform git checkout path に対する cache warningであり、lane exit code には影響しなかった。警告を抑制していない |
| real GUI/pixel/OS input/IME | NotRun/Deferred | headless worker の範囲。GUI-L2 は別 gate |
| macOS/Linux OS-L1 | NotRun/Deferred | 本 slice は Windows local/headless。3OS CI 証拠は Coordinator/Daily CI |
| cross-consumer exact verify | NotRun/Deferred | exact tuple と workflow_dispatch は本 slice の非目標 |
| device underrun | Unsupported | file-based ingest lane に capture device boundary はない |
| `check-full`/`lint-full`/`test-full` | NotRun/Deferred | 本 slice の必須 lane ではない。旧 task 名との対応表のみ納品する |

## 後続 follow-up 候補

1. frozen baseline candidate を別判断で生成し、11 件/cell の file-level diff を review する。rev stamp 差分と behavior diff を分けてから、repin の要否と approval を判断する。
2. `test al-locate` の ignored 2 件について、large fixture oracle と prepare benchmark を explicit lane で扱うかを決める。既定 lane の pass に混ぜない。
3. media ingest の無音独立 fixture が必要かを Issue #127 側で判断する。必要なら test 追加は後続 slice とし、本 slice では追加していない。
4. direct lane の artifact JSON に literal resolved SHA を照合する oracle が必要かを判断する。既存 test を変更する場合も後続 slice とする。
5. `check-full`/`lint-full`/`test-full` と merge 後 main SHA の CI 証拠を接続する。macOS/Linux OS-L1 は Daily/branch CI で判定する。
6. real GUI-L2、pixel/OS input、EXT-L3、cross-consumer exact consumer-verify は、それぞれ専用 gate の slice で実施する。
7. docs index と中央 summary `docs/evidence/ruviform-verification.md` への統合は、本 slice では行わず Coordinator が整理する。

## 再現コマンド

```sh
mise run check-ruviform-lock
mise run check-ruviform-rev
mise run test al-media
mise run test al-locate
mise run test al-job
mise run test al-dataset
mise run bench-frozen
mise exec -- prek run --all-files
```

補助 lane:

```sh
mise run test al-analysis ruviform_stamp
```

`bench-frozen` は fail-closed gate なので、現行 pinned baseline のままでは exit 1 を再現する可能性が高い。性能値は機器・負荷で変わるため、比較は绝对時間ではなく harness の normalized ratio と fingerprint/gate 結果を優先する。
