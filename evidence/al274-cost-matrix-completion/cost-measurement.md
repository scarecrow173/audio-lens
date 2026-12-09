# AL#274 controlled assurance-pack cost measurement

Run: `controlled-assurance-pack-2026-12-09T19-34-42-250Z`。正本は [cost-measurement.json](cost-measurement.json) と coverage matrix の `cost_matrix` である。

## Lane summary

| item | value |
| --- | --- |
| selection | `assurance-pack` |
| members | 106/106 |
| verdict breakdown | `{"Pass":106}` |
| lane wall time | 3119.432 s |
| observed attempt elapsed | 3117.062 s |
| completed proof cost | 3117.062 s |
| max observed proof RSS | 4215860 KiB |
| lane process-tree peak RSS | unmeasured |
| cache | unknown |

lane process-tree peak RSS は未計測である。proof ごとの `/usr/bin/time -v` max RSS を lane 全体の peak へ転用しない。timeout/abort が発生した場合は observed attempt cost として残し、completed proof cost に入れない。

## Property aggregate

| Property | selected members | recorded attempts | verdict breakdown | observed elapsed | max RSS | Property overall verdict |
| --- | ---: | ---: | --- | ---: | ---: | --- |
| WAV-SIG-001 | 1 | 1 | {"Pass":1} | 5.215 s | 173324 KiB | Pass |
| WAV-RIFF-002 | 1 | 1 | {"Pass":1} | 8.705 s | 326896 KiB | Pass |
| WAV-CHUNK-003 | 2 | 2 | {"Pass":2} | 16.924 s | 346052 KiB | Pass |
| WAV-SCAN-004 | 2 | 2 | {"Pass":2} | 16.924 s | 346052 KiB | Pass |
| WAV-FMT-005 | 2 | 2 | {"Pass":2} | 16.952 s | 338968 KiB | Pass |
| WAV-PCM-LAYOUT-006 | 1 | 1 | {"Pass":1} | 13.491 s | 340848 KiB | Pass |
| WAV-PCM-CONV-007 | 11 | 11 | {"Pass":11} | 121.240 s | 647248 KiB | NotRun |
| WAV-RANGE-008 | 2 | 2 | {"Pass":2} | 21.001 s | 331964 KiB | Pass |
| WAV-WRITER-009 | 2 | 2 | {"Pass":2} | 23.390 s | 461492 KiB | Pass |
| WAV-ROUNDTRIP-010 | 0 | 0 | {} | unmeasured | unmeasured KiB | NotRun |
| WAV-CORRUPT-011 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| MP4-SIG-001 | 1 | 1 | {"Pass":1} | 5.215 s | 173324 KiB | Pass |
| MP4-BOX-002 | 2 | 2 | {"Pass":2} | 20.210 s | 340072 KiB | Pass |
| MP4-SCAN-003 | 1 | 1 | {"Pass":1} | 23.452 s | 342616 KiB | Pass |
| MP4-STRUCT-004 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| MP4-TABLE-005 | 24 | 24 | {"Pass":24} | 676.870 s | 3511828 KiB | Pass |
| MP4-PCM-DECL-006 | 2 | 2 | {"Pass":2} | 19.989 s | 340512 KiB | Pass |
| MP4-PCM-EXTRACT-007 | 34 | 34 | {"Pass":34} | 1881.222 s | 4215860 KiB | local proof Pass / Property overall NotRun |
| MP4-PARTIAL-008 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| MP4-ROUNDTRIP-009 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| MP4-CORRUPT-010 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| AVI-CHUNK-001 | 2 | 2 | {"Pass":2} | 20.210 s | 340072 KiB | Pass |
| AVI-STREAM-002 | 8 | 8 | {"Pass":8} | 69.165 s | 500024 KiB | local proof Pass / Property overall NotRun |
| AVI-MOVI-003 | 4 | 4 | {"Pass":4} | 39.020 s | 500024 KiB | local proof Pass / Property overall NotRun |
| AVI-TIME-004 | 6 | 6 | {"Pass":6} | 61.003 s | 336408 KiB | local proof Pass / Property overall NotRun |
| AVI-PCM-005 | 6 | 6 | {"Pass":6} | 140.116 s | 1056936 KiB | local proof Pass / Property overall NotRun |
| AVI-VIDEO-006 | 1 | 1 | {"Pass":1} | 6.017 s | 333316 KiB | Property Tested Pass / selective formal partial |
| AVI-PARTIAL-007 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| AVI-ROUNDTRIP-008 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| AVI-CORRUPT-009 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |

Property overall verdict は coverage matrix の値を写しただけであり、controlled lane の member Pass を Property Pass へ転用していない。proptest、接続条件、Deferred、未証明領域の cost はこの Kani aggregate に含めない。

## Rerun scenario

| scenario | impacted Property | members | expected observed elapsed | max RSS | 根拠 |
| --- | --- | ---: | ---: | ---: | --- |
| `rerun-mp4-extract-sample-bytes-v1` | MP4-PCM-EXTRACT-007 | 2 | 310.748 s | 4003580 KiB | controlled lane の同 member 実測。lane wall は未実施なので null |

## Comparison classification

| comparison | classification | reason |
| --- | --- | --- |
| `controlled-pack-vs-separate-group-sums` | partial | 同じ proof populationと attempt cost を照合できるが、cache/build reuse と lane boundary が違うため lane wall time の厳密な新旧比較や速度比には使えない |
| `new-local-vs-legacy-whole-call` | not-comparable | 旧 proof の大半は完了していないため完了時間と完了時 peak RSS が存在しない。timeout/abort を完了時間に転記せず、速度比・メモリ削減率を保証同等の根拠にしない |
| `controlled-members-vs-prior-group-members` | partial | member ごとの観測値は参照できるが、cache と checkout の差を除いた厳密な性能比較ではない。差分を速度改善・悪化の証拠にしない |
