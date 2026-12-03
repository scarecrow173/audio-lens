# AL#274 controlled assurance-pack cost measurement

Run: `controlled-assurance-pack-2026-12-03T14-07-08-907Z`。正本は [cost-measurement.json](cost-measurement.json) と coverage matrix の `cost_matrix` である。

## Lane summary

| item | value |
| --- | --- |
| selection | `assurance-pack` |
| members | 85/85 |
| verdict breakdown | `{"Pass":85}` |
| lane wall time | 2763.734 s |
| observed attempt elapsed | 2761.267 s |
| completed proof cost | 2761.267 s |
| max observed proof RSS | 4031720 KiB |
| lane process-tree peak RSS | unmeasured |
| cache | unknown |

lane process-tree peak RSS は未計測である。proof ごとの `/usr/bin/time -v` max RSS を lane 全体の peak へ転用しない。timeout/abort が発生した場合は observed attempt cost として残し、completed proof cost に入れない。

## Property aggregate

| Property | selected members | recorded attempts | verdict breakdown | observed elapsed | max RSS | Property overall verdict |
| --- | ---: | ---: | --- | ---: | ---: | --- |
| WAV-SIG-001 | 1 | 1 | {"Pass":1} | 10.909 s | 454356 KiB | Pass |
| WAV-RIFF-002 | 1 | 1 | {"Pass":1} | 8.104 s | 320728 KiB | Pass |
| WAV-CHUNK-003 | 2 | 2 | {"Pass":2} | 14.813 s | 339100 KiB | Pass |
| WAV-SCAN-004 | 2 | 2 | {"Pass":2} | 14.813 s | 339100 KiB | Pass |
| WAV-FMT-005 | 0 | 0 | {} | unmeasured | unmeasured KiB | NotRun |
| WAV-PCM-LAYOUT-006 | 1 | 1 | {"Pass":1} | 15.343 s | 333360 KiB | Pass |
| WAV-PCM-CONV-007 | 11 | 11 | {"Pass":11} | 120.266 s | 638384 KiB | local proof Pass / Property overall NotRun |
| WAV-RANGE-008 | 2 | 2 | {"Pass":2} | 20.544 s | 324316 KiB | Pass |
| WAV-WRITER-009 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / selective formal NotRun |
| WAV-ROUNDTRIP-010 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| WAV-CORRUPT-011 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| MP4-SIG-001 | 1 | 1 | {"Pass":1} | 10.909 s | 454356 KiB | Pass |
| MP4-BOX-002 | 2 | 2 | {"Pass":2} | 17.212 s | 332648 KiB | Pass |
| MP4-SCAN-003 | 1 | 1 | {"Pass":1} | 21.788 s | 334940 KiB | Pass |
| MP4-STRUCT-004 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| MP4-TABLE-005 | 23 | 23 | {"Pass":23} | 319.031 s | 3608528 KiB | local proof Pass / Property overall NotRun |
| MP4-PCM-DECL-006 | 2 | 2 | {"Pass":2} | 12.581 s | 334108 KiB | Pass |
| MP4-PCM-EXTRACT-007 | 21 | 21 | {"Pass":21} | 1837.712 s | 4031720 KiB | local proof Pass / Property overall NotRun |
| MP4-PARTIAL-008 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| MP4-ROUNDTRIP-009 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| MP4-CORRUPT-010 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| AVI-CHUNK-001 | 2 | 2 | {"Pass":2} | 17.212 s | 332648 KiB | Pass |
| AVI-STREAM-002 | 8 | 8 | {"Pass":8} | 121.099 s | 500396 KiB | local proof Pass / Property overall NotRun |
| AVI-MOVI-003 | 4 | 4 | {"Pass":4} | 107.244 s | 500396 KiB | local proof Pass / Property overall NotRun |
| AVI-TIME-004 | 6 | 6 | {"Pass":6} | 77.583 s | 328212 KiB | local proof Pass / Property overall NotRun |
| AVI-PCM-005 | 2 | 2 | {"Pass":2} | 106.460 s | 823088 KiB | local proof Pass / Property overall NotRun |
| AVI-VIDEO-006 | 1 | 1 | {"Pass":1} | 7.319 s | 324880 KiB | Property Tested Pass / selective formal partial |
| AVI-PARTIAL-007 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| AVI-ROUNDTRIP-008 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |
| AVI-CORRUPT-009 | 0 | 0 | {} | unmeasured | unmeasured KiB | Property Tested Pass / formal Deferred |

Property overall verdict は coverage matrix の値を写しただけであり、controlled lane の member Pass を Property Pass へ転用していない。proptest、接続条件、Deferred、未証明領域の cost はこの Kani aggregate に含めない。

## Rerun scenario

| scenario | impacted Property | members | expected observed elapsed | max RSS | 根拠 |
| --- | --- | ---: | ---: | ---: | --- |
| `rerun-mp4-extract-sample-bytes-v1` | MP4-PCM-EXTRACT-007 | 2 | 791.939 s | 4031720 KiB | controlled lane の同 member 実測。lane wall は未実施なので null |

## Comparison classification

| comparison | classification | reason |
| --- | --- | --- |
| `controlled-pack-vs-separate-group-sums` | partial | 同じ proof populationと attempt cost を照合できるが、cache/build reuse と lane boundary が違うため lane wall time の厳密な新旧比較や速度比には使えない |
| `new-local-vs-legacy-whole-call` | not-comparable | 旧 proof の大半は完了していないため完了時間と完了時 peak RSS が存在しない。timeout/abort を完了時間に転記せず、速度比・メモリ削減率を保証同等の根拠にしない |
| `controlled-members-vs-prior-group-members` | partial | member ごとの観測値は参照できるが、cache と checkout の差を除いた厳密な性能比較ではない。差分を速度改善・悪化の証拠にしない |
