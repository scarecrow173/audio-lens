# cost comparison: MP4 PCM bounded stream-copy proof

本書は今回の stream-copy proof family の費用を、旧 whole-call proof と近接する local proof evidence と比較する。timeout 到達を proof 完了コストとして扱わない。

## 今回の canonical lane

| proof | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_extract_sample_bytes_copy_order_bounded_exact` | SUCCESSFUL | 73.657 s | 1270248 KiB |
| `mp4_extract_sample_bytes_first_error_bounded_exact` | SUCCESSFUL | 180.752 s | 3525628 KiB |

合計 254.409 s、最大観測 RSS 3525628 KiB。1 proof 600 s 以内・4 GiB 未満の予算を満たすが、first-error proof は RSS 予算へ比較的近い。これは入力をさらに狭める理由ではなく、任意長・4+ entries への一般化が現在の実用境界外であることを示す。

## 近接 proof との比較

- MP4 scalar extraction regression: 5 proof 合計 42.013 s、最大 RSS 431984 KiB。
- MP4 table chunk-map regression: 14 proof 合計 209.337 s、最大 RSS 2597104 KiB。
- AVI wb concatenation の先行 evidence: 約 40 s・約 823 MiB。

今回の copy-order proof は AVI wb concatenation より重いが同程度の small-model composition cost に留まる。first-error proof は overflow/past-end/valid class と sd selection の cross product、partial output、exact error text を同じ harness で扱うため更に重い。それでも timeout せず verdict を返した。

## harness construction overhead

初回実走では `array.map` が 10 回反復となり、3 entry production loop の unwind 4 と衝突した。第 2 実走では slice/string equality が `memcmp` loop となり、同じく unwinding assertion で失敗した。いずれも production counterexample ではなく、harness/oracle 実装の loop overhead である。代表 byte array の explicit construction と fixed-position byte comparison へ置き換え、入力 domain・oracle・production code は弱めずに canonical passへ到達した。raw log は `kani-initial-unwind-failure/` と `kani-memcmp-unwind-failure/` に保存する。

## 残る cost boundary

dynamic arbitrary length、4+ entries、multi-chunk materialization、float conversion、frame alignment/interleaving、parser integration をこの cost から推論しない。これらは explicit residual NotRun scopeである。
