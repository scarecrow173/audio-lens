# al274 MP4-TABLE-005 verification

## 対象

- Branch: `test/274-mp4-table-overall`
- OS: Windows 11（Kani は WSL2 Ubuntu）
- 検証の正本: mise task。cargo 直接実行は canonical evidence に使っていない。

## Runtime/native verification

| command | exit | result |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。`tests/mp4.rs` は 46/46 Pass |
| `mise run test-formal` | 0 | Pass。`formal_containers` 7/7、`formal_wav` 7/7 |

詳細 log は `local/` にある。MP4-TABLE-005 deterministic oracle は次の 4 件を含む。

- `finite_multi_run_table_drives_timing_and_pcm_order_through_parser`
- `ctts_sample_count_mismatch_is_malformed`
- `stsc_overmapped_sample_count_is_malformed`
- `stsc_undermapped_sample_count_is_malformed`

## Kani selective regression

| selection | exit | verdict | proofs | elapsed | max RSS |
| --- | ---: | --- | ---: | ---: | ---: |
| `AL_KANI_HARNESS_GROUP=mp4-table-chunk-map` | 0 | pass | 14/14 | 172.445 s | 2,597,200 KiB |
| `AL_KANI_HARNESS_GROUP=mp4-table-time` | 0 | pass | 3/3 | 40.506 s | 399,536 KiB |
| `AL_KANI_HARNESS_GROUP=mp4-table-finite-shape` | 0 | pass | 6/6 | 91.829 s | 3,613,812 KiB |
| `AL_KANI_HARNESSES=mp4_chunk_map_prefix_step_bounded_exact` | 0 | pass | 1/1 | 15.009 s | 447,420 KiB |

raw log と `verdict.json` は `kani/` にある。最大 RSS は 4 GiB 未満だが、`mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact` は 3.44 GiB 程度で設計予算に近い。この rerun は regression evidence であり、controlled assurance-pack cost baseline を置き換えない。

## Cost evidence

canonical cost evidence は `evidence/al274-cost-matrix-completion/cost-measurement.json` の controlled assurance-pack measurement。coverage matrix では `mp4_chunk_map_prefix_step_bounded_exact` を MP4-PCM-EXTRACT-007 と MP4-TABLE-005 の shared proof として扱い、MP4-TABLE-005 property view の member 数は 24、recorded attempts は 24、verdict breakdown は Pass 24、completed proof cost は 331.062 s、max observed RSS は 3,608,528 KiB。pack aggregate では shared proof を重複計上しない。

## Mutation/revert evidence

`mutation-parser-preconditions/mutation-summary.json` に記録した。

| mutation | oracle | result |
| --- | --- | --- |
| ctts count validation removal | `ctts_sample_count_mismatch_is_malformed` | exit 101 / test failure で検出 |
| `build_chunk_map` final count validation removal | `stsc_undermapped_sample_count_is_malformed` | exit 101 / test failure で検出 |

`crates/al-media/src/mp4.rs` は mutation 後に SHA-256 `c2cc0b19698e7b606fcc6500d5aa3db2eeb66a8fb1a544d15c686efe649d78e8` へ byte-for-byte revert 済み。

## Coverage matrix / hygiene validation

- `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs`: exit 0。
- `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`: exit 0。`validate-matrix: PASS canonical=104 local=85 legacy=19 spike_excluded=12 proptest=13 deterministic=15 properties=30`。
- `mise exec -- prek run --all-files`: 最終 run exit 0。matrix 再生成直後の run では biome が formatting を修正したため failed、修正済み file に対する最終 run で全 hook Pass。最終 log は `local/prek-all-files-final2.log`。
- `git diff --check`: exit 0。

## Verdict boundary

MP4-TABLE-005 の Required member set は finite-shape local proof、prefix-transition connection、parser integration oracle、mutation、controlled cost evidenceであり、本 branch で実施した selective regression は Pass。Property overall はこの bounded connection assembly に限り Pass とする。

任意長/full integer table、spc 5+、sizes len 5+、5+ samples/chunks/run entries、parser whole-call symbolic proof、PCM extraction/conversion、diagnostics、I/O、allocation、公開 API 全体 no-panic は Pass としていない。これらは Deferred/Unsupported/設計境界外として残る。
