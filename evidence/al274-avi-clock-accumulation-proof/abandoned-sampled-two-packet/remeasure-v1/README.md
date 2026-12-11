# v1 re-measurement — bitwuzla + u128 oracle + qdiv 閉形式

## 目的

2026-12-11 の試行でこの variant(bitwuzla 3 variant の 1 つ)は 600 秒
timeout となったが、variant 別の raw log は後続 bitwuzla run に
上書きされて失われた。証拠完全性のため、復元ソース
(`../variants/v1-bitwuzla-u128-oracle-qdiv-closed-form.rs`)を同一条件で
再計測した。

## 条件(残存 log と同一)

- ソース: `variants/v1-*.rs` の関数本体を `crates/al-media/src/avi.rs`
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

- `verdict.json`: `not_run`、`timedOut: true`、`elapsed_ms: 600015`、
  `started_at: 2026-12-11T10:34:34Z`(JST 19:34)– `ended_at:
  10:44:34Z`。
- `kani-avi_stream_clock_two_packet_sampled_exact.txt`: raw 出力。
  fingerprint は 6692 steps / 220 VCC / 82 remaining / Bitwuzla
  (u128 oracle + 2 本の qdiv 閉形式 assert が VCC を増やすため
  v3 の 200/62 より多い — variant 間で識別可能)。
- 対応する goto dump: `../goto/v1_reconstructed_bitwuzla_u128_qdiv_goto.txt`
  (同一 `.out` から採取。`al_media_13`/`al_media_15` が qdiv 閉形式
  assert)。

## 判定

600 秒 budget 超過を再確認。infeasibility の結論を支持する。
