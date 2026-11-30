# WAV writer integer encode の検証

Issue #274 の WAV-PCM-CONV-007 writer integer scalar subboundary は
Required / Bounded Exhaustive / Pass（3/3）。Property 全体は NotRun。
dispatch 起点は `a1caf4b0273362e3efb6e34aab3d03aa1a4dc613`。
最終検証前に `0771c8d90f1cae4223d112b5994fd744f24830dd` へ fast-forward した。
増えた upstream 差分は別 Issue の cross-consumer evidence とその文書のみ。
Sync Commit は `9ad912cc8700b8568179df16adf672f44f98b0ff`。
ローカル検証は変更範囲に限る。統合受入には merge 後の対象 SHA の CI 証拠が必要。

## Runtime Verification

すべて Windows x86_64 native。実際の `WavWriter::write_samples` から
`WavEncoding::encode_sample` が幅別固定長 helper を呼ぶ。変換式は元のまま、
S24 の `[b0, b1, b2]` は元の `b[..3]` と同じで、float 分岐・公開 API・
codec/sample format 名・診断・writer layout を変更していない。

| 正規コマンド | Exit | 結果 | 証跡 |
| --- | ---: | --- | --- |
| `mise run fmt` | 0 | Pass（初回は新規 fixture の折り返しで exit 1、整形後に再実行） | [fmt.txt](native/fmt.txt) |
| `mise run check al-media` | 0 | Pass | [check.txt](native/check.txt) |
| `mise run lint al-media` | 0 | Pass | [lint.txt](native/lint.txt) |
| `mise run test al-media` | 0 | Pass（unit 143 件と全 integration suite、wire byte 回帰を含む） | [test.txt](native/test.txt) |
| `mise run test-formal` | 0 | Pass（WAV 7/7、Containers 7/7） | [test-formal.txt](native/test-formal.txt) |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass | [exitcode](native/node-check.exitcode) |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass | [matrix-validator.txt](native/matrix-validator.txt) |
| `mise exec -- prek run --all-files` | 0 | Pass（初回は新規証跡の空白・改行・JSON 整形のみ） | [prek.txt](native/prek.txt) |

差分照合の `git diff --name-only` と matrix 再生成は補助証拠。証跡外の 7 ファイル
と指定された 2 evidence ディレクトリだけを更新し、既存 raw log・過去の verdict
は変更しない。対象 OS とツールの版は [environment.txt](environment.txt) を参照。

## Formal Verification

Windows の `mise` から Ubuntu 24.04.4 / WSL2、Kani 0.68.0 / CBMC 6.11.0
で実行。コマンドは各行の group と log dir を指定した
`AL_KANI_HARNESS_GROUP=<group> AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=<dir> mise run test-formal-kani`。
時間は runner の proof ごとの elapsed の合計（環境検出と mirror 同期を除く）、
RSS は GNU Time の harness process 群で観測した最大値。近傍三群の合計は
44.969 s、新規群を含む合計は 82.840 s。全件 lane は今回の検証対象外。

| Group | Exit | Lane・raw | 合計 | Max RSS | 証跡 |
| --- | ---: | --- | ---: | ---: | --- |
| `wav-writer-integer-encode`（mutation 前） | 0 | `pass`、3/3 `SUCCESSFUL` | 38.789 s | 632700 KiB | [verdict](kani-pre-mutation/verdict.json) |
| `wav-writer-integer-encode`（復帰後・正規） | 0 | `pass`、3/3 `SUCCESSFUL` | 37.871 s | 632612 KiB | [verdict](kani-canonical/verdict.json) |
| `wav-pcm-conversion`（近傍） | 0 | `pass`、4/4 `SUCCESSFUL` | 22.011 s | 321300 KiB | [verdict](kani-neighbor-wav-pcm-conversion/verdict.json) |
| `wav-pcm-float-conversion`（近傍） | 0 | `pass`、2/2 `SUCCESSFUL` | 10.755 s | 321272 KiB | [verdict](kani-neighbor-wav-pcm-float-conversion/verdict.json) |
| `wav-pcm-layout`（近傍） | 0 | `pass`、1/1 `SUCCESSFUL` | 12.203 s | 327928 KiB | [verdict](kani-neighbor-wav-pcm-layout/verdict.json) |

正規 proof の各 raw log は `VERIFICATION:- SUCCESSFUL`。exit 0 のみでは
Pass と判定していない。assume、stub、unwinding assertion 無効化、
`prove_safety_only` は使っていない。

| Width | 正規 elapsed | 正規 Max RSS | Kani Verification Time |
| --- | ---: | ---: | ---: |
| [16](kani-canonical/kani-wav_writer_integer_sample_width16_exact.txt) | 11.887 s | 631808 KiB | 1.5783184 s |
| [24](kani-canonical/kani-wav_writer_integer_sample_width24_exact.txt) | 11.371 s | 631212 KiB | 1.5418117 s |
| [32](kani-canonical/kani-wav_writer_integer_sample_width32_exact.txt) | 14.613 s | 632612 KiB | 1.5604397 s |

### Able to Fail

[mutation](mutation-revert/s24-byte-window.patch) は S24 の 32-bit LE
表現から下位 3 byte ではなく上位 3 byte を取り出す。WSL2 の
`wav-writer-integer-encode` mutation lane は exit 1 / `fail`、
40.445 s / 633524 KiB。S24 の `actual == expected_sample::<24>(bits)` が
`VERIFICATION:- FAILED`、S16/S32 は `SUCCESSFUL` のまま
（[verdict](kani-mutation/verdict.json)、[S24 raw](kani-mutation/kani-wav_writer_integer_sample_width24_exact.txt)）。
Windows の `mise run test al-media` でも同変更を新規 wire byte 回帰と既存
round-trip が検出した（exit 101、[mutation log](native/test-mutation.txt)）。
これらは意図した失敗であり、最終 verdict には加えない。

変更前ファイルと復帰後のファイルの `cmp` は exit 0、SHA-256 は
ともに `2e7c1a0d3f5a0b30ca6f4c3e7ad4c61b3d0bc8325592ed7de4362b21a8d25cf8`
（[restore.txt](mutation-revert/restore.txt)）。同じファイルで native の
`test al-media` と `test-formal`、および post-revert Kani lane を再実行し Pass。

### 未登録の solver-cost trial

正規 registry へ加える前に `wav-pcm-layout` lane で既存 WSL source mirror
を更新し、同 mirror で各候補を
`timeout -k 10s 600s /usr/bin/time -v cargo kani -p al-media --tests --harness <name> -Z stubbing`
で個別に実行した（補助証拠）。試行結果は canonical assurance 集計に入れない。
試行時の Windows SHA-256 取得に使ったコマンドレットは利用できず、raw log の
試行末尾 hash 欄は空である。正規 lane の mutation/revert バイト照合は
別途 `sha256sum` と `cmp` で確認した。

| Width | Exit・raw | 起動を含む経過 | Max RSS | Kani Verification Time |
| --- | --- | ---: | ---: | ---: |
| [16](spike-solver-cost/wav_writer_integer_sample_width16_exact.txt) | 0・`SUCCESSFUL` | 10.798 s | 631652 KiB | 1.4823987 s |
| [24](spike-solver-cost/wav_writer_integer_sample_width24_exact.txt) | 0・`SUCCESSFUL` | 10.335 s | 631388 KiB | 1.4330522 s |
| [32](spike-solver-cost/wav_writer_integer_sample_width32_exact.txt) | 0・`SUCCESSFUL` | 11.152 s | 632172 KiB | 1.5968502 s |

試行後、時間目標 5 分・上限 10 分と RSS 上限 4 GiB を満たしたため、
新 group を作業ツリーで試行した。mutation 検出・完全復帰・復帰後 Pass を
確認してから canonical 採用を確定した。符号・指数の exact-cover 分割は不要だった。

### 旧検証との比較

従来の `writer_round_trip_pcm_s16/s24/s32` は表現可能な整数値から writer と
decoder の合成を検査する。過去の 600 s trial は順に 632/632/631 s で
timeout し、2.2/2.2/2.1 GiB は symex 途中の観測値で peak ではない。
1500 s の旧 canonical cap でも NotRun
（[旧記録](../al274/verification.md)）。今回の 3 proof は scalar の
全 `f64` 値に保証を広げる一方、writer/reader 合成は証明しない。
保証と計測条件が異なるため速度比やメモリ削減率は計算しない。
既存 round-trip proptest は runtime の補完として維持する。完全 cost matrix
と legacy proof retire は扱わない。

## 未証明・後続

float writer encode、float writer の NaN payload/sign、decode 側 f32 NaN
payload/sign、WAV-WRITER-009 parameter/header/backpatch/padding、
frame interleaving、Vec/sample loop、writer/reader round-trip 全体、
parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic、
MP4/AVI residual は今回の proof の範囲外。完全 cost matrix、legacy proof retire、
runner/Daily CI の tactical redesign と Issue #278 の文書責務分離は後続。
docs index は Worker が編集せず Coordinator が統合時に整備する。

Ruviform 側の既存 normalized `f32` policy と本件の native-scale `f64`
契約は異なる。共通化が必要な新規契約は確認されていないため、RF 還元候補なし。
Ruviform のコードや Issue は変更していない。
