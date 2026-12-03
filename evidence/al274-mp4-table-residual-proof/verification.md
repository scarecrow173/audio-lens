# MP4-TABLE-005 residual closure slice verification

## 対象と判定

対象は MP4-TABLE-005 residual closure の第一 sliceである。stts/ctts/PTS time accumulation、spc 3/4、sizes len 3/4、3 stsc entry・4 chunk・5 sample の multi-chunk finite shape、parser integration oracle を追加した。local bounded proof は Pass だが、Property overall Pass ではない。任意長/full integer table、5+ entry/chunk/sample、parser whole-call symbolic proof、PCM extraction/conversion、diagnostics、I/O、allocation、公開 API 全体 no-panic は残る。

## 正規 Kani lane

環境は Windows host から canonical runner 経由の WSL2 Ubuntu、Kani 0.68.0、CBMC 6.11.0。runner は `mise run test-formal-kani` で、`AL_KANI_LOG_DIR` に raw log と `verdict.json` を保存した。いずれも `/usr/bin/time -v` の max RSS を持ち、timeout ではなく `VERIFICATION:- SUCCESSFUL` を確認した。

| group | command | verdict | cost |
| --- | --- | --- | --- |
| `mp4-table-time` | `AL_KANI_HARNESS_GROUP=mp4-table-time AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-residual-proof/kani-time mise run test-formal-kani` | pass, 3/3 | total 32.144 s, max RSS 397,952 KiB |
| `mp4-table-finite-shape` | `AL_KANI_HARNESS_GROUP=mp4-table-finite-shape AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-residual-proof/kani-finite-shape mise run test-formal-kani` | pass, 6/6 | total 67.644 s, max RSS 3,610,864 KiB |

個別では、`mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact` が 35.127 s・3,610,864 KiB で最大である。4 GiB 未満だが余裕は小さいため、入力 domain と残件を matrix に明記した。

## Cost cliff と seam 分割

- iterator pipeline 版 `pts_series` の初期 trial は Pass だったが 88.689 s・3,222,860 KiB だった。production を behavior-preserving な明示 loop に揃えた後、同 proof は canonical laneで 9.745 s・382,016 KiB になった。
- full u32 size/full u64 offset の direct multi-chunk composition trial は Pass だったが 142.354 s・8,515,780 KiB で、4 GiB 設計上限を超えた。この結果は canonical proof として採用せず、`cost-cliff-end-to-end-full-scalar/` に保存した。
- 採用した canonical end-to-end proof は size/offset を u8 bounded scalar に限定し、順序と chunk boundary composition を証明する。full-width overflow exact complement は append seam (`spc/sizes.len` 3/4 proof) が担当する。

## Mutation detection evidence

production `crates/al-media/src/mp4.rs` の mutation 前 SHA-256 は `73b97a15ef2677e63708ed635c3add729a5cdbdde938120ef74a5338ccd3fcd9`。各 mutation 後に同じ内容へ復元し、復元後 SHA-256 が同一であることを確認した。

| mutation | detecting harness | result | evidence |
| --- | --- | --- | --- |
| `stts` DTS accumulation の `checked_add` を `wrapping_add` 成功化へ変更 | `mp4_stts_dts_series_finite_shape_exact` | lane fail / harness exit 1 / 0 verified | `mutation-dts-wrapping/` |
| `append_chunk_samples` の chunk offset `checked_add` を `wrapping_add` 成功化へ変更 | `mp4_chunk_map_helper_spc4_len4_bounded_exact` | lane fail / harness exit 1 / 0 verified | `mutation-append-wrapping/` |

mutation 後の byte-for-byte revert と、復元済み最終コードに対する canonical lane Pass を分けて解釈する。mutation lane 自体は Pass evidence ではない。

## Parser integration oracle

`finite_multi_run_table_drives_timing_and_pcm_order_through_parser` は synthetic writer 経由の実 `decode_mp4` で、multi-run `stts`/`ctts`/`stsc`、4 chunk、5 sample、variable size、PCM byte ordering、DTS/PTS を観測する。`mise run test al-media` で Pass した。これは parser whole-call symbolic proof ではなく、接続 oracle である。

## Regression lane

既存 `mp4-table-chunk-map` group を `AL_KANI_HARNESS_GROUP=mp4-table-chunk-map AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-table-residual-proof/regression-mp4-table-chunk-map mise run test-formal-kani` で再実行し、14/14 Pass、total 169.156 s、max RSS 2,583,868 KiB だった。これは regression evidence であり、coverage matrix の同 group canonical cost baselineを置き換えるものではない。

## Native / coverage verification

| command | result |
| --- | --- |
| `mise run fmt` | exit 0 |
| `mise run check al-media` | exit 0 |
| `mise run lint al-media` | exit 0 |
| `mise run test al-media` | exit 0。unit 150、mp4 integration 33、formal containers 7、formal wav 7 など全件 Pass |
| `mise run test-formal` | exit 0。formal_containers 7/7、formal_wav 7/7 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | exit 0 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | exit 0。`harnesses=99, local=80, legacy=19, spike=12, proptest=13` |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | exit 0。`PASS canonical=99 local=80 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30` |
| `mise exec -- prek run --all-files` | exit 0。初回は biome が formatting を修正し、再実行で全 hook Pass |

`main` 取り込み確認では `git fetch origin main` 後の `origin/main` が `bfd8b961ca48aebc82988e7ce729f78c3eb36c4b` で、作業起点 HEAD と同一かつ ancestor だった。統合 CI は merge 後の対象 SHA に対する Coordinator 側の証拠であり、この ledger の local Pass と混同しない。
