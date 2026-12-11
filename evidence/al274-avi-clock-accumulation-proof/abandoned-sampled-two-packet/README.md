# abandoned `avi_stream_clock_two_packet_sampled_exact` の証拠

`avi_stream_clock_two_packet_sampled_exact` は sampled 2-packet 合成 proof の
試行で、600 秒 timeout により採用を断念した abandoned harness である。
commit されたことはなく working tree にのみ存在した。本 directory はその
再構成ソース・生成果物・計測記録を保存する。

## variants/

5 つの solver×oracle 変種のソース。命名は `v<番号>-<solver>-<oracle形状>`。

| variant | solver | oracle | 閉形式照合 | ソースの出所 |
| --- | --- | --- | --- | --- |
| v1 | bitwuzla | u128（1-packet proof と同じ u128 numerator/divisor/quotient/remainder） | `total/divisor == advance1+advance2` と `total%divisor == remainder2` の 2 assert | ledger/boundary-analysis の記述から再構成。GOTO・log ともに残存しない |
| v2 | bitwuzla | u128 | `total == (advance1+advance2)*divisor + remainder2` の積形 1 assert | 同上 |
| v3 | bitwuzla | u64 等価縮約（`body_len*scale+remainder < u64::MAX` が全入力で成立するため u64 で bit 同一） | なし。2 step を逐次 replay するだけの oracle | 同上。生 log は `../kani-canary-sampled/` に残存（後述の fingerprint で同定） |
| v4 | cvc5 | u64 等価縮約 | v5 と同一の積形 assert | v5 の GOTO から `#[kani::solver]` 属性のみ差し替えた等価変種。goto binary は solver 属性に依存しないため v5 と同一プログラム |
| v5 | z3 | u64 等価縮約 | v4 と同一 | **残存 GOTO binary から復元**（下記）。`../kani-canary-sampled-z3/` の生 log と fingerprint が一致 |

v4/v5 の差は `#[kani::solver(cvc5)]` / `#[kani::solver(z3)]` 属性のみで、
codegen される goto program は同一である（solver は cbmc 起動フラグにのみ
影響し、VCC 数・symex 経路を変えない）。したがって v5 の fingerprint
（214 VCC / 76 remaining）は v4 の計測をそのまま同定する。

## goto/

`sampled_goto_surviving_z3_variant.txt` は abandoned harness の
**生き残った GOTO binary**（WSL mirror `target/` に残存していた
`al_media-…__RNvNtNtCsagM2MKksdvB_8al_media3avi6proofs41avi_stream_clock_two_packet_sampled_exact.out`、
mtime 2026-12-11 18:22 JST、z3 計測 run と同一時間帯）を
`goto-instrument --show-goto-functions` で pretty-print した全量ダンプである。
v5 復元の根拠であり、oracle 形状（u64 等価縮約 + 積形閉形式 assert）と
全 16 check（`al_media_0`〜`al_media_15`）を第三者が検証できる。

`v1_*`・`v2_*`・`v3_*` の各 dump は証拠整備時に復元ソースから再 compile
した `.out` の pretty-print で、対応する remeasure/fingerprint 計測と
同一 binary である（詳細は `goto/README.md`）。

## 計測の内訳（何が実測で何が再構成か）

- **残存生 log 3 件**（`../kani-canary-sampled*/`）: bitwuzla 200 VCC/62
  remaining/6223 steps、cvc5 214/76/6562、z3 214/76/6562。いずれも
  `timedOut: true`、約 600012–600027 ms、Ubuntu/WSL2、2026-12-11 09:00–09:32 UTC。
- **fingerprint 同定**: v5 復元ソースを一時的に `avi.rs` へ挿入して
  `cargo kani` を実行したところ 214 VCC / 76 remaining を再現し、
  z3・cvc5 の残存 log と一致した（`fingerprint-v5/`）。これにより
  残存 z3 log = v5、残存 cvc5 log = v4（goto 同一のため）と同定した。
  v3（u64 逐次・閉形式なし）は復元ソースの再 codegen + cbmc symex で
  200 VCC / 62 remaining / 6223 steps を再現し、残存 bitwuzla log と
  完全一致した（`fingerprint-v3/`）。
- **再測定 2 件**: v1・v2 は残存 log がないため、本証拠作成時に
  復元ソースを `avi.rs` へ挿入し `AL_KANI_TIMEOUT_MS=600000` で
  再計測した（`remeasure-v1/`、`remeasure-v2/`）。いずれも
  `timedOut: true` で 600 秒 budget 超過を確認した。

## v5 復元の忠実度

v5 は GOTO binary のソース行・桁情報から復元した。照合結果:

- 全 16 check の `KANI_CHECK_ID`（`al_media_0`〜`al_media_15`）と順序が一致。
- `let actual = match …` の 2 段 nested match、oracle 変数列
  （divisor/numerator1/advance1/remainder1/…/total）、積形 assert、
  `i64::MAX` bound check、末尾 `assert_eq!(actual, expected)` の構造が一致。
- 差分は (a) `assert!` の panic message 文字列の改行位置
  （`stringify!` 出力は token 列のみで決定され、本復元の token 列では
  `total == (u128::from(advance1) + u128::from(advance2)) *\nu128::from(sample_size)
  + u128::from(remainder2)` となる。元 binary は `total ==\n(…) * … +\nu128::from(remainder2)`
  であり、同一 token 列からは生成不能なため元ソースは panic message の
  明示指定または僅かに異なる式構造を持っていた可能性がある。検証条件・
  VCC には影響しない）、(b) MIR temp 番号・dead `SKIP` 命令の配置、
  (c) ソース行番号（挿入位置の違い）のみ。fingerprint の VCC 数一致が
  solver 面での等価性を裏付ける。

## 再現手順（第三者検証用）

1. `variants/v5-*.rs` の関数本体を `crates/al-media/src/avi.rs` の
   `mod proofs` 内適当な位置へ `#[kani::proof]`/`#[kani::solver(z3)]` 付きで
   挿入し、`tools/run-formal-kani.mjs` の harness registry に
   `avi_stream_clock_two_packet_sampled_exact` を一時登録する。
2. `AL_KANI_HARNESSES=avi_stream_clock_two_packet_sampled_exact
   AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=<出力先> mise run test-formal-kani`
   を Ubuntu/WSL2 で実行する。600 秒で `timedOut: true` になることを確認する。
3. solver を `bitwuzla`/`cvc5` に変えた v1–v4 も同様に実行できる。
