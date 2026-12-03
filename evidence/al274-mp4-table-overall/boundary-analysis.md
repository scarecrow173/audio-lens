# al274 MP4-TABLE-005 Property overall boundary analysis

## 目的

MP4-TABLE-005「MP4 sample table が sample timing・size・chunk mapping を一貫して表す」について、PR #339 後に残った `local proof Pass / Property overall NotRun` の Required gap を限定し、この slice で閉じられる接続だけを実測 evidence に基づいて接続する。

## 現行 main で確認した残 gap

- stts/ctts/PTS の finite-shape proof はあるが、parser が count 一致を保証する接続のうち ctts 側は deterministic oracle として明示されていなかった。
- stsc/stsz/stco の finite-shape proof はあるが、stsc が stsz より多く/少なく写像する場合の parser 拒否は deterministic oracle として明示されていなかった。
- `mp4_chunk_map_prefix_step_bounded_exact` は prefix 保持の 1 transition を証明していたが、MP4-PCM-EXTRACT-007 のみの member として集計され、MP4-TABLE-005 の required member set から見えなかった。
- 任意長/full integer table、parser whole-call symbolic proof、diagnostics、I/O、allocation、公開 API 全体 no-panic は依然として未証明である。

## この slice で採用した境界

Required member set は次の 5 種類に限定する。

1. `mp4-table-chunk-map` 14 proof: stsc/stsz/stco helper と bounded end-to-end shape。
2. `mp4-table-time` 3 proof: stts/ctts/PTS finite representative。
3. `mp4-table-finite-shape` 6 proof: spc 3/4・len3 multi-chunk fixed shape。
4. `mp4_chunk_map_prefix_step_bounded_exact`: chunk map append の prefix 保持 1 transition。任意長 theorem ではなく documented induction の machine-checked transition としてだけ使う。
5. parser integration deterministic oracle: valid multi-run table の timing/PCM ordering と、ctts/stsc count mismatch の malformed 拒否。

任意長合成は「finite transition + documented induction」の接続であり、machine-checked arbitrary-length theorem とはしない。whole-call symbolic proof も Deferred のまま残す。

## 追加した oracle

- `ctts_sample_count_mismatch_is_malformed`
- `stsc_overmapped_sample_count_is_malformed`
- `stsc_undermapped_sample_count_is_malformed`

既存の `finite_multi_run_table_drives_timing_and_pcm_order_through_parser` を MP4-TABLE-005 の deterministic regression として matrix に登録し直した。

## mutation evidence

`mutation-parser-preconditions/mutation-summary.json` に記録した。

- ctts count validation を除去する production mutation: ctts mismatch oracle が失敗し検出。
- `build_chunk_map` 最終 count validation を除去する production mutation: stsc undermapping oracle が失敗し検出。
- 両 mutation 後に `crates/al-media/src/mp4.rs` は SHA-256 一致で byte-for-byte revert 済み。

## verdict 判断

上記 Required member set の Kani proof、parser oracle、mutation、controlled cost measurement が揃ったため、MP4-TABLE-005 の Property overall は `Pass` とする。ただしこれは bounded model + deterministic parser oracle + documented induction の Pass であり、任意長/full integer table、whole-call symbolic proof、diagnostics/I/O/allocation、公開 API 全体 no-panic を主張しない。
