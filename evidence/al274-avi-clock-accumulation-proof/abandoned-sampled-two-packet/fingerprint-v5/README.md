# v5 fingerprint — 残存 z3/cvc5 log の同定

## 目的

GOTO binary から復元した v5 ソース(`../variants/
v5-z3-u64-oracle-product-closed-form.rs`)が、残存生 log
`../../kani-canary-sampled-z3/`・`../../kani-canary-sampled-cvc5/`
(いずれも 214 VCC / 76 remaining / 6562 steps / timedOut)と同じ
verification 条件を再現するかを確認する。

## 方法

v5 関数本体を `crates/al-media/src/avi.rs` の `mod proofs` 内へ挿入し、
`tools/run-formal-kani.mjs` の `AVI_CLOCK_ACCUMULATION_HARNESSES` に
`avi_stream_clock_two_packet_sampled_exact` を一時登録。
`AL_KANI_HARNESSES=avi_stream_clock_two_packet_sampled_exact` で
runner を実行した(既定 timeout 480000ms — fingerprint 確認のみが目的で、
solver phase への突入を確認後に打ち切られた)。

## ファイル

- `kani-avi_stream_clock_two_packet_sampled_exact.txt`: runner が保存した
  raw 出力(stdout+stderr + 終了メタ)。2030 行目付近に
  `size of program expression: 6576 steps`、2032 行目に
  `Generated 214 VCC(s), 76 remaining after simplification`。
- `verdict.json`: `not_run` / `timedOut: true` / `elapsed_ms: 480004`。

## 判定

VCC fingerprint(214/76)が残存 z3・cvc5 log と一致。program step 数は
6576 で残存 log の 6562 より 14 多い — 復元ソースの `assert!` panic
message 文字列の token 配置差に起因する MIR 差で、VCC 数・検証条件は
同一(詳細は `../README.md`「v5 復元の忠実度」)。v4(cvc5)は v5 と
goto program が同一(solver 属性のみ差)なので、残存 cvc5 log = v4、
残存 z3 log = v5 と同定した。
