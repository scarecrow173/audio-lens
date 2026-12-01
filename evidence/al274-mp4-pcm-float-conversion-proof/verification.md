# MP4 PCM float scalar conversion 検証

`Refs #274`。対象は [境界設計](boundary-analysis.md) の 2 局所契約。実装は `40ad47d877cfb847067b7393885c790f4abdbbf0`。以下の初回実行のベースは `67b2f465f0eabb843ea59521a09ed178ca99aad2`。検証中に更新された `origin/main` の取り込み後の再実行を末尾に記録した。

## Runtime Verification

Windows x86_64。mutation 復元後の実行。バージョンは [environment.txt](environment.txt)。

| コマンド | exit | 結果・証跡 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass、[fmt](native/fmt.txt)。編集直後の[失敗](native/fmt-initial.txt)は対象ファイルのみ rustfmt で整形後に解消 |
| `mise run check al-media` | 0 | Pass、[check](native/check.txt) |
| `mise run lint al-media` | 0 | Pass、[lint](native/lint.txt) |
| `mise run test al-media` | 0 | Pass、235 件。両 endian の f32 負の最小 subnormal と f64 の下位ビットを format label と併せ production 入口で確認。[test](native/test.txt) |
| `mise run test-formal` | 0 | Pass、formal_containers 7/7、formal_wav 7/7。[test-formal](native/test-formal.txt) |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass、[exit](native/runner-syntax.exitcode) |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | 生成、[build-matrix](native/build-matrix.txt) |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass、83 canonical / 64 local / 19 legacy。[validate-matrix](native/validate-matrix.txt) |

公開 API、codec/format 名、error precedence、診断、sample loop は変更していない。validation 後の float 変換式と配列幅をそのまま private helper へ移した。正規 proptest の round-trip、partial ingest、corruption は変更せず、局所 proof とは別の回帰保証とする。

## Formal Verification

Windows ホスト → WSL2 Ubuntu 24.04、Kani 0.68.0 / CBMC 6.11.0。正規コマンドは `AL_KANI_HARNESS_GROUP=<group> AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=<証跡ディレクトリ> mise run test-formal-kani`。登録前の試行は `AL_KANI_HARNESSES=mp4_pcm_float32_sample_exact,mp4_pcm_float64_sample_exact` と `mise exec -- node evidence/al274-mp4-pcm-float-conversion-proof/run-candidate.mjs` を使用した補助証拠である。

| 検証 | exit / lane verdict | harness wall 合計 / peak RSS | 証跡 |
| --- | --- | --- | --- |
| solver-cost trial（登録前） | 0 / pass 2/2 | 17.776 s / 320,652 KiB | [verdict](spike-solver-cost/verdict.json) |
| mutation（登録前、意図的失敗） | 1 / fail 2/2 検出 | 12.320 s / 321,348 KiB | [verdict](kani-mutation-candidate/verdict.json) |
| 復元後（登録前） | 0 / pass 2/2 | 13.802 s / 321,796 KiB | [verdict](kani-post-revert-candidate/verdict.json) |
| `mp4-pcm-float-conversion` mutation（意図的失敗） | 1 / fail 2/2 検出 | 14.187 s / 321,548 KiB | [verdict](kani-mutation/verdict.json) |
| `mp4-pcm-float-conversion` 復元後 | 0 / pass 2/2 | 13.687 s / 321,780 KiB | [verdict](kani-canonical/verdict.json)、[f32](kani-canonical/kani-mp4_pcm_float32_sample_exact.txt)、[f64](kani-canonical/kani-mp4_pcm_float64_sample_exact.txt) |
| `mp4-pcm-decode` 近傍 | 0 / pass 5/5 | 231.478 s / 511,400 KiB | [verdict](kani-neighbor-mp4-pcm-decode/verdict.json) |
| `mp4-pcm-extraction` 近傍 | 0 / pass 5/5 | 55.675 s / 436,252 KiB | [verdict](kani-neighbor-mp4-pcm-extraction/verdict.json) |

正式 lane の raw log は両方 `VERIFICATION:- SUCCESSFUL`。f32 は 7.578 s / 321,780 KiB、f64 は 6.109 s / 319,596 KiB。試行の solver 時間合計は f32 約 0.126 s、f64 約 0.007 s。wall と RSS は compile/symex/solver を含む harness 起動単位で、WSL mirror 準備は wall 合計に含まない。RSS は `/usr/bin/time -v` の測定値の最大であり、solver 単体やマシン全体のピークではない。600 秒以内・4 GiB 未満、全域を絞らない 2 harness のまま採用した。全件 Kani lane は legacy timeout を含むためこの slice では NotRun。

## Mutation と復元

`mise exec -- node evidence/al274-mp4-pcm-float-conversion-proof/run-mutation.mjs --canonical` は両 production helper の `from_be_bytes(bytes)` を `from_le_bytes(bytes)` へ一時置換し、同じ正式 group を実行する。独立 oracle には変更を加えない。raw log の `VERIFICATION:- FAILED` は、f32 の出力指数による NaN 分類と非 NaN の widened bit 同一性、f64 の wire bit 同一性の assertion で確認した。[f32](kani-mutation/kani-mp4_pcm_float32_sample_exact.txt)・[f64](kani-mutation/kani-mp4_pcm_float64_sample_exact.txt)。

元のファイルを Buffer として復元し、バイト列一致を検査した。[SHA-256 記録](mutation-revert/kani-mutation.sha256.txt) の前後はいずれも `69bb3c1458728aa0aaea07d831acb2a9fae66b21ca54579114f192f811226889`、mutation 中は `ee99e162b9145930d3382aceaf745dcc4d2f8d977544e33484210140b38d108e`。復元後に正式 lane と native `test al-media` / `test-formal` を再実行した。

## 旧検証との限定比較

旧 `mp4_writer_output_decodes` は container writer/reader の whole-call であり、float scalar 入力全ビットの oracle ではない。旧 canonical の 1,500 s timeout は完了時間ではなく、1,265 s trial 時点の 4.5 GiB は symex 中のサンプルで peak ではない。今回の 13.687 s は float scalar 2 proof の選択再実行実測で、保証、計測区間、cache 条件が異なるため速度比・メモリ削減率は算出しない。近傍 2 lane の harness wall 合計は 287.153 s。近傍測定は既存の保証が失われていないことの証拠であり、完全 cost matrix ではない。

## 受入範囲と残作業

f64 の NaN を含む wire bit 同一性、f32 の非 NaN bit 同一性と NaN 分類のみ Pass。f32 NaN sign/payload/quiet bit は未証明。Property 全体、AVI residual、MP4 table/stts/ctts、multi-chunk、frame/interleaving、writer NaN bit 保存、WAV-WRITER-009、任意長 Vec/stream、parser integration、compressed codec、diagnostics、I/O、allocation、公開 API 全体 no-panic はこの結果に含めない。

完全 cost matrix、legacy proof retire、runner/Daily CI redesign、audio-lens#278 の文書責務分離は別作業。Ruviform への還元候補なし、Issue 未起票。docs index は Coordinator が統合時に整備する。ローカル検証は変更範囲のみ。merge 後の対象 SHA の CI/Daily 証拠による統合検証は Coordinator が別途確認する（NotRun）。

## 更新後の main での最終検証

`origin/main` が Ruviform pin を更新した `45f5c1d7451e943b64043a93522e78a64264cbdd` を取り込み、Sync Commit `17c094450fad6e4c103a6a69a8dcd800def2b449` で再実行した。`Cargo.lock` は取り込んだ main と同一。上の表のコマンドと OS は同じで、証跡は `recheck-main-45f5c1d/` に分離した。

| 検証 | exit / 結果 | 証跡 |
| --- | --- | --- |
| `mise run fmt` | 0 / Pass | [fmt](recheck-main-45f5c1d/native/fmt.txt) |
| `mise run check al-media` | 0 / Pass | [check](recheck-main-45f5c1d/native/check.txt) |
| `mise run lint al-media` | 0 / Pass | [lint](recheck-main-45f5c1d/native/lint.txt) |
| `mise run test al-media` | 0 / Pass | [test](recheck-main-45f5c1d/native/test.txt) |
| `mise run test-formal` | 0 / Pass、両 suite 7/7 | [test-formal](recheck-main-45f5c1d/native/test-formal.txt) |
| runner syntax / matrix build / validator | 0 / Pass | [syntax exit](recheck-main-45f5c1d/native/runner-syntax.exitcode)、[build](recheck-main-45f5c1d/native/build-matrix.txt)、[validate](recheck-main-45f5c1d/native/validate-matrix.txt) |
| `mise exec -- prek run --all-files` | 0 / Pass | [prek](recheck-main-45f5c1d/native/prek.txt)。新規ログはフックに従い末尾空白・改行、verdict JSON は整形のみ変更した |
| `mp4-pcm-float-conversion` mutation（意図的失敗） | 1 / fail、2/2 検出、19.833 s / 322,292 KiB | [verdict](recheck-main-45f5c1d/kani-mutation/verdict.json)、[SHA-256](recheck-main-45f5c1d/mutation-revert/kani-mutation.sha256.txt) |
| `mp4-pcm-float-conversion` 復元後 | 0 / pass 2/2、17.085 s / 322,620 KiB | [verdict](recheck-main-45f5c1d/kani-canonical/verdict.json)、[f32 raw](recheck-main-45f5c1d/kani-canonical/kani-mp4_pcm_float32_sample_exact.txt)、[f64 raw](recheck-main-45f5c1d/kani-canonical/kani-mp4_pcm_float64_sample_exact.txt) |
| `mp4-pcm-decode` 近傍 | 0 / pass 5/5、258.725 s / 511,980 KiB | [verdict](recheck-main-45f5c1d/kani-neighbor-mp4-pcm-decode/verdict.json) |
| `mp4-pcm-extraction` 近傍 | 0 / pass 5/5、96.786 s / 437,088 KiB | [verdict](recheck-main-45f5c1d/kani-neighbor-mp4-pcm-extraction/verdict.json) |

再実行の f32 は 9.803 s / 322,620 KiB、f64 は 7.282 s / 320,020 KiB。各 raw log は `VERIFICATION:- SUCCESSFUL`。mutation は `run-mutation.mjs --canonical --recheck` で実行し、変更前・変更中・復元後の SHA-256 と失敗 assertion が初回と同じであることを確認した。後続の test と正規 proof は復元後に実施した。

近傍 2 lane は計 355.511 s で、10 件すべての raw success を確認した。ベース・cache 条件の異なる初回との速度比は算出しない。
