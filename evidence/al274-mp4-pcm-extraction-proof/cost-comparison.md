# 限定 cost comparison: MP4 PCM scalar extraction / integer conversion

この比較は保証範囲の等価性を意味しない。旧 whole-call/container proof は writer fixture、container decode、allocation、fmt、sample table、PCM extraction を含む symbolic end-to-end proof であり、timeout で形式保証を取得できていない。今回の proof は sample byte range decision と fixed-width integer scalar conversion seam に限定した exact proofであり、dynamic Vec concatenation、複数 sample ordering/copy、float conversion、frame alignment/interleaving、parser integration、compressed codec semantics を証明しない。

## 既存 evidence からの引用

| 対象 | 既存 evidence の cost | 結果 |
| --- | --- | --- |
| `mp4_writer_output_decodes` | 1200 s cap、elapsed 1265 s、peak 4.5 GiB（symex 中 sample） | timeout |
| `mutated_mp4_never_panics` | 1200 s cap、elapsed 1266 s、peak 2.4 GiB（symex 中 sample） | timeout |
| `truncated_mp4_never_panics` | 900 s cap、elapsed 948 s、peak 2.5 GiB（symex 中 sample） | timeout |
| `mp4_box_scan_progress_bounded_exact`（MP4 scan slice evidence） | 36.060 s / 243584 KiB | Pass |
| `mp4_box_header_step_exact`（MP4/AVI boundary slice evidence） | 12.251 s / 293580 KiB | Pass |
| `mp4_pcm_declaration_classification_exact`（PCM declaration slice evidence） | 15.733 s / 336772 KiB | Pass |

旧 RSS は CBMC/Kani driver の進行中サンプル、今回は `/usr/bin/time -v` の最大 resident set sizeである。計測方法と保証範囲が違うため、速度比・メモリ削減率は計算しない。

## 今回の proof family

初回 canonical lane（`kani-canonical/verdict.json`）は clean production に対する 5/5 passである。

| harness | elapsed | max RSS | verdict |
| --- | ---: | ---: | --- |
| `mp4_sample_byte_range_exact` | 25.404 s | 314208 KiB | SUCCESSFUL |
| `mp4_pcm_integer_sample_width8_exact` | 31.172 s | 429548 KiB | SUCCESSFUL |
| `mp4_pcm_integer_sample_width16_exact` | 36.959 s | 429248 KiB | SUCCESSFUL |
| `mp4_pcm_integer_sample_width24_exact` | 41.714 s | 428720 KiB | SUCCESSFUL |
| `mp4_pcm_integer_sample_width32_exact` | 44.638 s | 428564 KiB | SUCCESSFUL |
| 合計/最大 | 179.887 s | 429548 KiB | pass |

Gate 修正で dirty mutation を復元した後に再実行した post-revert canonical lane（`kani-post-revert/verdict.json`）は次のとおりである。

| harness | elapsed | max RSS | verdict |
| --- | ---: | ---: | --- |
| `mp4_sample_byte_range_exact` | 8.140 s | 311596 KiB | SUCCESSFUL |
| `mp4_pcm_integer_sample_width8_exact` | 7.444 s | 428588 KiB | SUCCESSFUL |
| `mp4_pcm_integer_sample_width16_exact` | 7.614 s | 429060 KiB | SUCCESSFUL |
| `mp4_pcm_integer_sample_width24_exact` | 8.023 s | 428608 KiB | SUCCESSFUL |
| `mp4_pcm_integer_sample_width32_exact` | 8.776 s | 429148 KiB | SUCCESSFUL |
| 合計/最大 | 39.997 s | 429148 KiB | pass |

post-revert lane の時間が短いのは WSL mirror 内の Cargo/Kani cache が温まっているためであり、proof verdict や対象範囲の違いではない。時間には Cargo と Kani を含み、runner の env-detect と WSL mirror 準備は含まない。いずれも 1 proof 600 秒以内・ピーク RSS 4 GiB 未満の設計予算内である。

## Mutation cost

mutation lane は検出能力確認用であり、canonical evidence として使わない。unsigned centering subtraction 除去に対し、committed `kani-mutation/` では 4 件の integer conversion proofが fail、range proofは pass、lane 合計は 163.969 s、最大 RSS 429896 KiBだった。dirty worktree 整理時の supplemental rerun（`kani-mutation-rerun/`）でも同じ semantic verdict で、lane 合計 34.407 s、最大 RSS 429980 KiBだった。

## 再実行コスト

`mp4-pcm-extraction` group は 5 proof だけを選択できるため、sample byte range / integer scalar conversion 変更時の再実行は全 61 件ではなく、初回 canonical で約 3 分、cache が効いた post-revert で約 40 秒だった。MP4 table/scan/boundary/declaration を共有する変更では、本 slice と同じく対応する regression group を選択再実行する。

| regression group | proofs | total elapsed | max RSS |
| --- | ---: | ---: | ---: |
| `mp4-table-chunk-map` | 14/14 | 384.924 s | 2600988 KiB |
| `mp4-pcm-declaration` | 2/2 | 13.526 s | 322000 KiB |
| `mp4-scan` | 1/1 | 27.911 s | 323488 KiB |
| `mp4-avi-boundary` | 2/2 | 20.777 s | 321488 KiB |

これらの regression group は PR head committed evidence で既に Pass であるため、Gate 修正では再実行していない。再実行しない判断は `actions.jsonl` に記録する。完全な旧新 cost matrix は後続 sliceに残す。
