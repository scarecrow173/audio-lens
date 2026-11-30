# cost comparison: MP4 PCM decode validation/order proof

この表は同じ WSL/Kani/CBMC/runner 条件で観測した限定比較である。旧 whole-call timeout や cache 条件の異なる lane との速度比・メモリ削減率は計算しない。timeout 到達や abort を proof 完了コストにしない。

## mp4-pcm-decode group

| lane | verdict | proofs | total elapsed | max observed RSS | note |
| --- | --- | ---: | ---: | ---: | --- |
| canonical | pass | 5/5 | 84.794 s | 507316 KiB | 選択再実行は約1.5分。設計予算の 10〜20 分以内 |
| post-revert | pass | 5/5 | 89.121 s | 507660 KiB | byte-for-byte revert 後の canonical evidence |
| mutation | fail（期待どおり） | 4/5 pass、1 failed | 79.614 s | 507772 KiB | validation proofのみ `VERIFICATION:- FAILED` |

| proof | post-revert elapsed | post-revert max RSS |
| --- | ---: | ---: |
| `mp4_decode_pcm_validation_bounded_exact` | 14.090 s | 315848 KiB |
| `mp4_decode_pcm_integer_stream_order_width8_bounded_exact` | 13.682 s | 505692 KiB |
| `mp4_decode_pcm_integer_stream_order_width16_bounded_exact` | 18.165 s | 507396 KiB |
| `mp4_decode_pcm_integer_stream_order_width24_bounded_exact` | 20.573 s | 507660 KiB |
| `mp4_decode_pcm_integer_stream_order_width32_bounded_exact` | 22.611 s | 507660 KiB |

## solver cost boundary

1/2 channel・1/2 frame symbolic shape selector を持つ初期 width8 probe は 5 分時点で CBMC RSS 約 5.1 GiB に達し、4 GiB 設計予算を超えたため abort した。fixed stereo/two-frame への structural split 後は width8 の補助 probe が 12.410 s・443504 KiB、canonical width32 が 22.798 s・507316 KiBとなった。この差は同じ boundary の speedup 主張ではなく、shape composition を別 boundary へ分けた結果である。mono/3+ channel、1/3+ frame、任意長 stream は proof 済み範囲に含めない。

## neighboring regression cost

| group | verdict | total elapsed | max observed RSS |
| --- | --- | ---: | ---: |
| `mp4-pcm-extraction` | pass 5/5 | 38.005 s | 432664 KiB |
| `mp4-pcm-stream-copy` | pass 2/2 | 192.814 s | 3526952 KiB |

`mp4_extract_sample_bytes_first_error_bounded_exact` はこの環境でも 135.619 s・3526952 KiB で、既存 evidence の 3 entry/10 byte/最大 6 byte output cost cliff を再確認した。4+ entries、任意長 Vec、multi-chunk、parser integration への直接拡張は引き続き行わない。

## 旧 whole-call との非等価性

旧 whole-call proof は timeout/NotRun inventory であり、timeout 到達時間は proof 完了コストではない。この slice の local proof は validation seam と fixed small integer stream ordering の declared subboundary を所有するだけなので、旧 whole-call と等価な assurance の置換として比較しない。完全な旧新 cost matrix は後続 slice に残す。
