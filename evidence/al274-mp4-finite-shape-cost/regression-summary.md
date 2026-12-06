# regression lane summary

runner 経由の canonical regression lane を `KANI_JOBS=1`・`AL_KANI_TIMEOUT_MS=600000` で逐次実行した。timeout/inconclusive は Pass に数えない。

| group | lane exit | verdict | proofs | total elapsed ms | max RSS KiB |
| --- | ---: | --- | --- | ---: | ---: |
| `mp4-table-finite-shape` | 0 | pass | 6/6 | 247893 | 3511388 |
| `mp4-table-chunk-map` | 0 | pass | 14/14 | 480221 | 2595048 |
| `mp4-table-time` | 0 | pass | 3/3 | 34360 | 408076 |
| `mp4-pcm-connection` | 0 | pass | 4/4 | 264471 | 3081532 |
| `mp4-c1-production-seam` | 0 | pass | 1/1 | 13765 | 460060 |
| `mp4-c1-chunk-loop` | 0 | pass | 1/1 | 10582 | 398084 |
| `mp4-c1-size-exhaustion` | 0 | pass | 1/1 | 9125 | 396132 |
| `mp4-c1-caller-loop` | 0 | pass | 2/2 | 21320 | 423568 |
| `mp4-c1-caller-success` | 0 | pass | 1/1 | 14265 | 423804 |
| `mp4-c1-arbitrary-caller` | 0 | pass | 1/1 | 51158 | 4208720 |
| `mp4-c1-caller-adapter` | 0 | pass | 2/2 | 83282 | 4217712 |
| `mp4-c1-spc2-outer-seam` | 0 | pass | 4/4 | 42017 | 394084 |

注: `mp4-c1-arbitrary-caller` / `mp4-c1-caller-adapter` は 4 GiB 境界を超える高 cost regression だが、対象の finite-shape target budget とは別 lane として実測値を記録する。cost を Pass の根拠へ読み替えない。
