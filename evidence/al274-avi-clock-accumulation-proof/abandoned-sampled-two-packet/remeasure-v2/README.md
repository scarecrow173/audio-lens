# v2 re-measurement — bitwuzla + u128 oracle + 積形閉形式

## 目的

2026-12-11 の試行でこの variant(bitwuzla 3 variant の 1 つ)は 600 秒
timeout となったが、variant 別の raw log は後続 bitwuzla run に
上書きされて失われた。証拠完全性のため、復元ソース
(`../variants/v2-bitwuzla-u128-oracle-product-closed-form.rs`)を同一条件で
再計測した。

## 条件(残存 log と同一)

- ソース: `variants/v2-*.rs` の関数本体を `crates/al-media/src/avi.rs`
  の `mod proofs` 内へ一時挿入(harness 名
  `avi_stream_clock_two_packet_sampled_exact`、証拠 commit には含めない)。
- solver: `#[kani::solver(bitwuzla)]` → cbmc `--bitwuzla`。
- budget: `AL_KANI_TIMEOUT_MS=600000`(残存 log の elapsed
  600012–600027 ms と同じ per-harness timeout)。
- 環境: Ubuntu 24.04 / WSL2、Kani 0.68.0、CBMC 6.11.0
  (`../../environment.txt` と同一)。
- runner: `AL_KANI_HARNESSES=avi_stream_clock_two_packet_sampled_exact
  AL_KANI_LOG_DIR=<この dir> node tools/run-formal-kani.mjs`。

## 結果

- `verdict.json`: `not_run`、`timedOut: true`、`elapsed_ms: 600014`、
  `started_at: 2026-12-11T10:45:10Z`(JST 19:45)– `ended_at:
  10:55:10Z`。
- `kani-avi_stream_clock_two_packet_sampled_exact.txt`: raw 出力。
  fingerprint は 6491 steps / 214 VCC / 76 remaining / Bitwuzla
  (u128 oracle + 積形閉形式 assert 1 本。VCC 数は v5 と同じ 214 だが
  oracle 幅が u128 のため step 数は v5 の 6576 と異なる)。
- 対応する goto dump: `../goto/v2_reconstructed_bitwuzla_u128_product_goto.txt`
  (同一 `.out` から採取。`al_media_14` が積形 assert)。

## 判定

600 秒 budget 超過を再確認。infeasibility の結論を支持する。
