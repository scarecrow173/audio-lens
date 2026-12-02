# decisions — AVI-TIME-004 stream clock state composition

- production seam は `AviStreamClock`、`avi_stream_clock_initial`、`avi_stream_clock_step` とし、proof-only model を作らない。`packet_ticks` は同じ seam を呼び、scalar error を既存 `MediaError::Malformed` 文言へ 1 箇所で写像する。
- seam は allocation・I/O・Vec・診断を持たない scalar state helper に限定する。timestamp origin、error precedence、diagnostic 文言、公開 API は変えない。
- clock state commit は成功時だけ返す値渡しとする。error 時の内部 state は現行 `packet_ticks` でも外部観測できないため、observable behavior を変えない。
- proof は初期化 exact complement、sampled step exact complement、unsampled step exact complement の 3 件に限定する。複数 packet accumulation、stream separation、parser integration、公開 API 全体 no-panic へ転用しない。
- payload length は AVI chunk size 由来の `u32` 全域とし、`usize` 全域へ広げない。sampled step の `remainder < dwSampleSize` は外部入力 narrowing ではなく、初期 remainder 0 と前回成功時の剰余正規化に接続する内部 state 事前条件として扱う。
- current tick は非負 invariant へ narrow せず、`i64` 全域を使う。到達不能な負値を含む保守的な領域で証明する。
- sampled step proof は PR #333 と同じ全 bit 幅 symbolic の変数除数除算を含むため、入力領域・oracle・assume・境界を変えずに `#[kani::solver(bitwuzla)]` だけを採用した。今回の slice で default solver の再測定は行わず、B4 の原因調査済み事例を実行技術選択の根拠とした。solver は保証を変えない。
- Clippy の `enum_variant_names` に従い、scalar error variant は共通 postfix のない `StartProduct` / `ClockAdvance` / `ClockAdd` とした。`#[allow]` は使わない。
- mutation は `checked_add` を `wrapping_add` へ変える semantic mutation とした。fail 検出後、保存した pre-mutation ファイルで byte-for-byte revert し、SHA-256 一致を確認した。
- docs index (`docs/**/README.md`) は編集しない。Coordinator が統合時に整備する。
