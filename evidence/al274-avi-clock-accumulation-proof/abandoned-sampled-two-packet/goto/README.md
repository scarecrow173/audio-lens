# GOTO binary pretty-print 記録

abandoned harness `avi_stream_clock_two_packet_sampled_exact` の
goto program(`goto-instrument --show-goto-functions` 出力)を保存する。
variant ごとの oracle 形状・assert 構成を第三者が検証できるようにする
ためのもので、タイムアウト計測の一次証拠は各 `kani-*.txt` /
`verdict.json` である。

## ファイルと出所

| file | variant | 出所 |
| --- | --- | --- |
| `sampled_goto_surviving_z3_variant.txt` | v5 相当(u64 oracle + 積形閉形式) | **2026-12-11 試行で生き残った GOTO binary**(WSL mirror `target/` に残存、mtime 同日 18:22 JST)を pretty-print したもの。v5 復元ソースの根拠。 |
| `v1_reconstructed_bitwuzla_u128_qdiv_goto.txt` | v1(u128 oracle + qdiv 閉形式 2 assert) | 証拠整備時に復元 v1 ソースを挿入して compile した `.out` の pretty-print。`../remeasure-v1/` の timeout 計測と同一 binary。 |
| `v2_reconstructed_bitwuzla_u128_product_goto.txt` | v2(u128 oracle + 積形閉形式 1 assert) | 同上、`../remeasure-v2/` と同一 binary。 |
| `v3_reconstructed_bitwuzla_u64_sequential_goto.txt` | v3(u64 oracle・閉形式なし逐次) | 復元 v3 ソースの compile `.out` の pretty-print。`../fingerprint-v3/` の 200 VCC/62 remaining/6223 steps と同一 program。 |

v4(cvc5)は `#[kani::solver]` 属性のみが v5 と異なり、codegen される
goto program は同一であるため個別 dump はない(v5 dump が兼ねる)。
