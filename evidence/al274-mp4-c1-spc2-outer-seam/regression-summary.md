| group | verdict | proofs | elapsed ms | max RSS KiB | lane exit | reason |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| mp4-c1-caller-adapter | pass | 2/2 | 144343 | 5081916 | 0 | all 2 kani harness(es) verified |
| mp4-c1-arbitrary-caller | pass | 1/1 | 51695 | 4214032 | 0 | all 1 kani harness(es) verified |
| mp4-c1-caller-success | pass | 1/1 | 24816 | 2215132 | 0 | all 1 kani harness(es) verified |
| mp4-c1-caller-loop | pass | 2/2 | 23557 | 654880 | 0 | all 2 kani harness(es) verified |
| mp4-c1-size-exhaustion | pass | 1/1 | 9596 | 395740 | 0 | all 1 kani harness(es) verified |
| mp4-c1-chunk-loop | pass | 1/1 | 10983 | 398060 | 0 | all 1 kani harness(es) verified |
| mp4-c1-production-seam | pass | 1/1 | 13523 | 460364 | 0 | all 1 kani harness(es) verified |
| mp4-pcm-connection | pass | 4/4 | 216890 | 3082144 | 0 | all 4 kani harness(es) verified |
| mp4-table-chunk-map | pass | 14/14 | 186378 | 2595556 | 0 | all 14 kani harness(es) verified |
| mp4-table-finite-shape | not_run | 5/6 | 94969 | 215904 | 0 | incomplete: mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact(exit 1) |

total verified proofs: 32 of 33 required regression proofs; mp4-table-finite-shape lane is not Pass
total elapsed ms (simple sum, not a comparable cross-lane wall-time measurement): 776750
