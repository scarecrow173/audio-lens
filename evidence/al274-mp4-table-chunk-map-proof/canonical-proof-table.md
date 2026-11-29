# Canonical entrypoint proof table

Command: `AL_KANI_HARNESS_GROUP=mp4-table-chunk-map AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-chunk-map-proof/kani-canonical-entrypoint mise run test-formal-kani` (exit 0).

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
