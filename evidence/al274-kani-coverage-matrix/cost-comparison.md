# AL#274 assurance-cost matrix

この表は観測済み proof/group の費用を記録する。[完全 cost matrix の設計](cost-matrix-design.md)は Property/assurance pack、legacy inventory、mutation、cache/lane、再実行シナリオと比較条件を定義する。Property/pack aggregate の未計測項目は null/unmeasured のまま残し、欠測を補間しない。旧 whole-call timeout は proof 完了時間に含めない。

## Group別 canonical/post-revert cost

| group | lane | verdict | proofs | total elapsed | max RSS | 再実行costの解釈 | comparability |
| --- | --- | --- | ---: | ---: | ---: | --- | --- |
| `wav-fmt` | post-revert | pass | 2/2 | 20.056 s | 334556 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-writer-structure` | post-revert | pass | 2/2 | 25.827 s | 454472 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-riff` | post-revert-canonical | pass | 1/1 | 5.867 s | 257712 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-range` | canonical-or-final | pass | 2/2 | 15.389 s | 279020 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-pcm-layout` | canonical-or-final | pass | 1/1 | 12.699 s | 259864 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-pcm-conversion` | post-revert-canonical | pass | 4/4 | 25.610 s | 320196 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-pcm-float-conversion` | canonical-or-final | pass | 2/2 | 14.427 s | 317700 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-pcm-stream-order` | post-revert | pass | 6/6 | 119.486 s | 635888 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-decode-shape-enum` | post-revert | pass | 13/13 | 438.642 s | 764776 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-decode-shape-enum-wide` | post-revert | pass | 6/6 | 738.389 s | 1474504 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-decode-shape-enum-wider` | post-revert | pass | 6/6 | 821.644 s | 1892828 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-decode-bounded-length` | post-revert | pass | 1/1 | 43.934 s | 677992 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-writer-integer-encode` | post-revert-canonical | pass | 3/3 | 37.871 s | 632612 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-writer-float-encode` | post-revert-canonical | pass | 2/2 | 56.483 s | 317640 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-writer-stream-order` | post-revert | pass | 5/5 | 292.635 s | 1942716 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-roundtrip` | post-revert | pass | 5/5 | 408.719 s | 3556668 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `wav-chunk-scan` | canonical-or-final | pass | 2/2 | 14.514 s | 300376 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-avi-boundary` | canonical-or-final | pass | 2/2 | 18.370 s | 294528 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-scan` | canonical-or-final | pass | 1/1 | 36.060 s | 243584 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-movi-tag` | canonical-or-final | pass | 1/1 | 3.869 s | 245780 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-movi-composition` | canonical-or-final | pass | 1/1 | 3.914 s | 245116 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-movi-scan` | canonical-or-final | pass | 1/1 | 9.962 s | 244632 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-stream-kind` | canonical-or-final | pass | 1/1 | 13.249 s | 500528 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-strh-declaration` | canonical-or-final | pass | 1/1 | 6.379 s | 249424 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-strf-declaration` | canonical-or-final | pass | 1/1 | 5.903 s | 250172 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-strf-audio-declaration` | canonical-or-final | pass | 1/1 | 4.265 s | 249568 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `format-signature` | canonical-or-final | pass | 1/1 | 12.792 s | 431084 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-strf-capture` | canonical-or-final | pass | 3/3 | 16.865 s | 435460 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-wb-concatenation` | canonical-or-final | pass | 1/1 | 41.666 s | 822924 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-pcm-integration` | canonical-or-final | pass | 3/3 | 93.631 s | 1057056 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-pcm-nan` | post-revert | pass | 1/1 | 11.786 s | 382524 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-strh-presence` | canonical-or-final | pass | 1/1 | 13.402 s | 401280 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-clock-start` | canonical-or-final | pass | 1/1 | 13.097 s | 255816 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-clock-advance` | canonical-or-final | pass | 2/2 | 19.375 s | 356252 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-clock-composition` | post-revert | pass | 3/3 | 47.137 s | 323176 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `avi-clock-accumulation` | post-revert | pass | 2/2 | 18.407 s | 359416 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-declaration` | post-revert | pass | 2/2 | 19.373 s | 315984 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection` | post-revert | pass | 1/1 | 9.916 s | 347564 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-len3` | post-revert | pass | 1/1 | 22.815 s | 316368 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len` | post-revert | pass | 1/1 | 183.377 s | 1259756 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len6` | post-revert | pass | 1/1 | 59.076 s | 1968808 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len8` | post-revert | pass | 1/1 | 410.693 s | 3028448 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len12` | post-revert | pass | 1/1 | 208.814 s | 2839156 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len16` | post-revert | pass | 1/1 | 246.519 s | 3944700 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len18` | post-revert | pass | 1/1 | 546.600 s | 3589452 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len19` | post-revert | pass | 1/1 | 98.838 s | 680960 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len20` | post-revert | pass | 1/1 | 57.541 s | 713884 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len21` | post-revert | pass | 1/1 | 33.882 s | 755776 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len22` | post-revert | pass | 1/1 | 30.613 s | 793472 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len23` | post-revert | pass | 1/1 | 30.360 s | 827832 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len24` | post-revert | pass | 1/1 | 28.830 s | 866460 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len25` | post-revert | pass | 1/1 | 33.440 s | 923068 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len26` | post-revert | pass | 1/1 | 40.060 s | 964252 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len27` | post-revert | pass | 1/1 | 64.215 s | 1005632 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len28` | post-revert | pass | 1/1 | 108.003 s | 1030300 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len29` | post-revert | pass | 1/1 | 154.574 s | 1088284 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len30` | post-revert | pass | 1/1 | 40.234 s | 1127868 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len31` | post-revert | pass | 1/1 | 40.037 s | 1153212 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len32` | post-revert | pass | 1/1 | 41.022 s | 1203128 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len33` | post-revert | pass | 1/1 | 44.386 s | 1260220 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len34` | post-revert | pass | 1/1 | 45.778 s | 1284800 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len35` | post-revert | pass | 1/1 | 53.644 s | 1331644 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len36` | post-revert | pass | 1/1 | 86.277 s | 1378872 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len37` | post-revert | pass | 1/1 | 59.294 s | 1428796 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len38` | post-revert | pass | 1/1 | 84.312 s | 1491132 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len39` | post-revert | pass | 1/1 | 66.853 s | 1540540 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len40` | post-revert | pass | 1/1 | 81.151 s | 1588156 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len41` | post-revert | pass | 1/1 | 79.395 s | 1621308 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len42` | post-revert | pass | 1/1 | 88.132 s | 1671064 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len43` | post-revert | pass | 1/1 | 61.233 s | 1721536 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len44` | post-revert | pass | 1/1 | 54.559 s | 1770908 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len45` | post-revert | pass | 1/1 | 55.393 s | 1837884 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len46` | post-revert | pass | 1/1 | 61.915 s | 1872320 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len47` | post-revert | pass | 1/1 | 62.380 s | 1925416 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len48` | post-revert | pass | 1/1 | 66.006 s | 1997248 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len49` | post-revert | pass | 1/1 | 60.472 s | 2035388 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len50` | post-revert | pass | 1/1 | 64.156 s | 2105660 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len51` | post-revert | pass | 1/1 | 61.709 s | 2141112 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len52` | post-revert | pass | 1/1 | 64.094 s | 2200504 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len53` | post-revert | pass | 1/1 | 63.600 s | 2270652 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len54` | post-revert | pass | 1/1 | 67.670 s | 2313408 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len55` | post-revert | pass | 1/1 | 73.245 s | 2366652 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len56` | post-revert | pass | 1/1 | 73.555 s | 2444604 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len57` | post-revert | pass | 1/1 | 71.227 s | 2487100 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len58` | post-revert | pass | 1/1 | 70.225 s | 2542140 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len59` | post-revert | pass | 1/1 | 75.369 s | 2603580 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len60` | post-revert | pass | 1/1 | 73.931 s | 2682812 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len61` | post-revert | pass | 1/1 | 75.494 s | 2742080 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len62` | post-revert | pass | 1/1 | 77.164 s | 2805312 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len63` | post-revert | pass | 1/1 | 116.469 s | 2847040 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-first-selection-bounded-len64` | post-revert | pass | 1/1 | 118.476 s | 2914364 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-track-inclusion` | post-revert | pass | 1/1 | 26.892 s | 1182224 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-connection` | canonical-or-final | pass | 4/4 | 264.471 s | 3081532 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-c1-production-seam` | canonical-or-final | pass | 1/1 | 13.765 s | 460060 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-c1-chunk-loop` | canonical-or-final | pass | 1/1 | 10.582 s | 398084 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-c1-size-exhaustion` | canonical-or-final | pass | 1/1 | 9.125 s | 396132 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-c1-caller-loop` | canonical-or-final | pass | 2/2 | 21.320 s | 423568 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-c1-caller-success` | canonical-or-final | pass | 1/1 | 14.265 s | 423804 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-c1-arbitrary-caller` | canonical-or-final | pass | 1/1 | 51.158 s | 4208720 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-c1-caller-adapter` | canonical-or-final | pass | 2/2 | 83.282 s | 4217712 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-c1-spc2-outer-seam` | canonical-or-final | pass | 4/4 | 42.017 s | 394084 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-table-chunk-map` | canonical-or-final | pass | 14/14 | 480.221 s | 2595048 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-table-time` | canonical-or-final | pass | 3/3 | 34.360 s | 408076 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-table-finite-shape` | canonical-or-final | pass | 6/6 | 247.893 s | 3511388 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-extraction` | post-revert | pass | 5/5 | 39.997 s | 429148 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-stream-copy` | post-revert | pass | 2/2 | 383.199 s | 3526920 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-decode` | post-revert | pass | 7/7 | 106.755 s | 517060 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-decode-shape-enum` | post-revert | pass | 12/12 | 358.837 s | 568404 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-decode-shape-enum-wide` | post-revert | pass | 6/6 | 605.869 s | 1609856 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-decode-error` | post-revert | pass | 6/6 | 1686.665 s | 4037336 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |
| `mp4-pcm-float-conversion` | post-revert-canonical | pass | 2/2 | 17.085 s | 322620 KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |

## MP4 table finite-shape historical/current separation

`mp4-table-finite-shape` の current fresh verdict は proof-cost decomposition 後に 6/6 Pass で、`mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact` は canonical group 内で 160.363 s / 3511388 KiB、standalone target measurement で 47.657 s / 3514068 KiB だった。state space は standalone measurement で 128707 steps / 5989 VCC / 858 remaining VCC である。historical pre-refactor evidence は同 harness 35.127 s / 3610864 KiB、group 67.644 s / 3610864 KiB の Pass だが、current implementation の fresh verdict ではない。pre-change current implementation は 163936 steps / 6727 VCC / 1428 remaining VCC へ増えて verdict 未到達だった。timeout/inconclusive solver record は coverage に数えない。

## 実装済み proof familyの要点

| family | canonical/post-revert cost | cost判断 |
| --- | --- | --- |
| WAV PCM integer conversion | pre-mutation 31.093 s / 320680 KiB、post-revert 25.610 s / 320196 KiB | width別 4 proof の選択再実行は約26秒級。cache条件差を速度比へ使わない |
| WAV PCM float conversion | spike f32 0.456 s solver / 6.92 s wall / 320296 KiB、f64 0.158 s solver / 8.93 s wall / 313784 KiB。canonical final 14.427 s / 317700 KiB | fixed symbolic byte storage の全 bit patternでも solver cost は小さく、5分/4GiB予算内。f32 NaN は payload/sign exactness を主張しない分類証明 |
| WAV writer integer encode | 上表の post-revert 3 proof。単独 solver spike と decode 3 group の近傍再実行コストは [slice verification](../al274-wav-writer-integer-encode-proof/verification.md) | 全 f64 bit pattern の scalar encode と wire byte exactness を照合。legacy S16/S24/S32 writer whole-call は表現可能値での round-trip を対象とし、600 s trial は 631–632 s で timeout（symex 中の RSS 2.1–2.2 GiB、peak ではない）。保証も計測条件も違い、速度比は算出しない |
| WAV writer float encode | 上表の post-revert 2 proof。spike と近傍再実行コストは [slice verification](../al274-wav-writer-float-encode-proof/verification.md) | 全 f64 bit pattern の scalar encode を照合。legacy Float32 whole-call round-trip trial は 947 s で timeout（symex 中の 2.4 GiB は peak ではない）、Float64 trial の完了値はない。保証と計測条件が異なるため速度比は算出しない |
| MP4 PCM declaration/capability | initial 21.483 s / 336772 KiB、post-revert 19.373 s / 315984 KiB | cache条件差は保証差ではない。選択再実行は約20秒級 |
| MP4 table chunk-map | proof-cost decomposition後 regression 480.221 s / 2595048 KiB。過去の post-rebase selective regression は 812.389 s / 2583104 KiB、adapter前 canonical entrypoint は 580.185 s / 2596916 KiB、post-revert direct runner は 151.571 s / 2596700 KiB | compositional familyはpassするが、len2/chunks3 proofが高cost。entrypoint/direct/selective laneとcache条件を同一視しない。direct dynamic trialのabort値は完了costにしない |
| MP4 PCM scalar extraction/integer conversion | initial 179.887 s / 429548 KiB、post-revert 39.997 s / 429148 KiB | cacheが温まったpost-revertは約40秒。両条件を混ぜた速度比は計算しない |
| MP4 PCM stream-copy | canonical 254.409 s / 3525628 KiB、post-revert 383.199 s / 3526920 KiB | first-error proofがcost cliff。3 entry/10 byte/最大6 byte outputでも max RSS 3526920 KiB(約3.53 GB、約3.36 GiB)に達した |
| MP4 PCM decode validation/ordering | canonical 84.794 s / 507316 KiB、post-revert 89.121 s / 507660 KiB | symbolic shape selector を固定 stereo/two-frame へ structural split したことで production decode stream proof が予算内に入った。mono/他 frame 数・任意長は未証明 |
| MP4 PCM connection prefix-transition | 上表の mp4-pcm-connection 4 proof（proof-cost decomposition後 regression 264.471 s / 3081532 KiB、過去の post-rebase selective regression 542.728 s / 3080248 KiB） | C1/C2/C5 の 1 step proof を production seam で実施。任意長は独立モデルの帰納義務と parser oracle に分け、表の完了時間を任意長 proof の cost に転用しない |
| MP4 C1 caller adapter | proof-cost decomposition後 regression 83.282 s / 4217712 KiB | step proof が任意 prefix/full scalarのため max RSS 4217712 KiB（約4.02 GiB）と高cost。terminal proofとの分割で branch explosion を抑えたが、outer loop 任意長 proof のcostではない。現行 regression lane の実測であり、OL1b時点の post-revert canonical lane や mutation lane とは cache/入力条件が異なるため速度比を保証根拠にしない |
| MP4 C1 spc=2 outer seam | proof-cost decomposition後 regression 42.017 s / 394084 KiB | len4 fixed・position case split・empty initial stateへの structural split で 4 proof を実用予算内に収めた。arbitrary prefix/whole-loop composition のcostではなく、他 lenや spc>=3 へ転用しない |
| AVI PCM integration | 上表の avi-pcm-integration 3 proof | 先行 wb 連結は byte copy まで。新 proof は mono 1 sample と固定異常入力を実 decoder まで通す。旧 whole-call は timeout で計測条件も異なる。[検証証跡](../al274-avi-pcm-conversion-proof/verification.md) |
| AVI Float32 NaN stereo 接続 | 上表の avi-pcm-nan 1 proof | mono の有限 float proof に対し、先頭 channel の全 Float32 NaN 語を stereo 2 frame の実 WAVEFORMATEX decoder へ接続する。異なる入力領域の追加費用として記録する。[検証証跡](../al274-nan-classification-integration/verification.md) |

## stream-copy cost cliff

`mp4_extract_sample_bytes_first_error_bounded_exact` は post-revert で 259.420 s・3526920 KiBだった。Specで「約3.53 GiB」と呼ばれている値は、正確には 3526920 KiB、十進では約3.53 GB、二進では約3.36 GiBである。重要なのは単位の丸めではなく、3 entry・10 byte data・選択ごと最大2 byteという小さい bounded streamでも 4 GiB未満の設計天井へ比較的近いことである。

この事実から、4+ entries、任意長 Vec、multi-chunk table materialization、float conversion、frame/interleaving、parser integrationへ直接拡張しない。拡張には、memoryを支配する cross product/oracle/production loop分解の再設計が先である。

## 旧 whole-call proofとの比較不能条件

- 旧 canonical laneは 1500 秒/proofで 20/21 が timeoutした。timeout到達は proof完了コストではない。
- trial capは 600/900/1200 秒、canonical capは1500秒であり、条件が異なる。
- 旧RSSの多くは進行中サンプルで、新規local proofは `/usr/bin/time -v` のmax RSSである。
- 保証範囲も違う。旧proofはwriter/container/allocation/fmtを含むwhole-callで、新規proofは狭いlocal seamである。
- したがって速度比・メモリ削減率は計算しない。comparableなのは同一group内の選択再実行costだけである。partialなのはdetect_format small proof程度で、boundary差を考慮しても直接比較はしない。

## 次のimplementation candidate(実装しない前提の優先順位)

production `decode_pcm_bytes` の mid-sample/mid-frame validation と fixed small integer stream order/interleaving proof は PR #313 で実装済み。WAV-PCM-LAYOUT-006 scalar validation は PR #316、WAV-PCM-CONV-007 integer decode は PR #319、float decode は PR #321 で実証した。writer integer / float encode scalar は全 `f64` bit pattern を実用予算内で照合できた。次候補は MP4/AVI residual の個別 boundary analysis である。mono/他 frame 数・任意長 stream は decode validation/ordering の residual として別途評価する。

MP4 float scalar decode は既存 integer/stream-copy proof へ合成せず、独立した 2 proof で両 endian を検証した。選択再実行コストは上表、spike・mutation・近傍との限定比較は [slice verification](../al274-mp4-pcm-float-conversion-proof/verification.md) を参照する。旧 MP4 whole-call proof の timeout を完了時間として速度比に使わない。

MP4 float C4/C5 ordering は `mp4-pcm-decode` の選択再実行に 2 件を追加した。上表は post-revert の 7 件の費用であり、旧 validation/integer の 5 件や float scalar の 2 件とは保証範囲が異なる。幅別の費用と近傍 regression は [slice verification](../al274-mp4-pcm-float-order-proof/verification.md) を参照する。

4+ entries や任意長 stream への直接拡張は今回実装しない。必要な接続条件を先に定義し、実行戦術は後続 slice で評価する。

<!-- al274-cost-matrix-completion:start -->
## Controlled assurance-pack comparison judgments

controlled lane `controlled-assurance-pack-2026-12-09T19-34-42-250Z` の wall time 3119.432 s、attempt elapsed sum 3117.062 s、observed max RSS 4215860 KiB。lane process-tree peak RSSは未計測。

| comparison | classification | reason |
| --- | --- | --- |
| controlled-pack-vs-separate-group-sums | partial | 同じ proof populationと attempt cost を照合できるが、cache/build reuse と lane boundary が違うため lane wall time の厳密な新旧比較や速度比には使えない |
| new-local-vs-legacy-whole-call | not-comparable | 旧 proof の大半は完了していないため完了時間と完了時 peak RSS が存在しない。timeout/abort を完了時間に転記せず、速度比・メモリ削減率を保証同等の根拠にしない |
| controlled-members-vs-prior-group-members | partial | member ごとの観測値は参照できるが、cache と checkout の差を除いた厳密な性能比較ではない。差分を速度改善・悪化の証拠にしない |

## Defined rerun scenarios

| scenario | impacted Property | members | expected measured attempt elapsed | completed proof cost | max RSS |
| --- | --- | --- | ---: | ---: | ---: |
| rerun-mp4-extract-sample-bytes-v1 | MP4-PCM-EXTRACT-007 | `mp4_extract_sample_bytes_copy_order_bounded_exact`<br>`mp4_extract_sample_bytes_first_error_bounded_exact` | 310.748 s | 310.748 s | 4003580 KiB |

<!-- al274-cost-matrix-completion:end -->
