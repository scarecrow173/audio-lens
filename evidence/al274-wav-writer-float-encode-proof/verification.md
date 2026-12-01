# WAV writer float encode の検証記録

2026-12-01 JST。起点 `origin/main` は `a5adf7ac64bf6cf2c6722b99fb726ec1c3abac03`。
ツール版は [環境記録](environment.txt)、証明対象の Sync Commit は [台帳](ledger.json)。
ローカル検証は変更範囲のみ。統合検証は merge 後の対象 SHA の CI/Daily 証拠を
Coordinator が確認するまで NotRun とする。別 worker や pstack subagent は使っていない。

## Runtime Verification

Windows x86_64 MSVC。`test al-media` と `test-formal` は mutation の完全復元後にも実施した。
製品コードでは `write_samples → encode_sample → encode_pcm_f32 / encode_pcm_f64` と
接続し、元の式をそのまま固定長配列を返す関数へ移した。公開 API、Vec 連結、
writer layout、diagnostics、codec semantics は変更していない。

| 正規コマンド | exit | 結果 | ログ |
| --- | ---: | --- | --- |
| `mise run fmt` | 0 | Pass | [fmt](native/fmt.txt) |
| `mise run check al-media` | 0 | Pass | [check](native/check-al-media.txt) |
| `mise run lint al-media` | 0 | Pass | [lint](native/lint-al-media.txt) |
| `mise run test al-media` | 0 | Pass | [test](native/test-al-media.txt) |
| `mise run test-formal` | 0 | Pass。正規 proptest 13 件と deterministic regression 1 件 | [test-formal](native/test-formal.txt) |

## Formal Verification

Windows から WSL2 Ubuntu x86_64、Kani 0.68.0、CBMC 6.11.0 を使用した。
各 group は `AL_KANI_HARNESS_GROUP=<group> AL_KANI_TIMEOUT_MS=600000
AL_KANI_LOG_DIR=<証跡先> mise run test-formal-kani`。時間は harness の実行時間
の合計（環境検出、ミラー更新を除く）、RSS は `/usr/bin/time -v` の最大観測値。
全件 lane は NotRun（本 slice の対象外。legacy timeout を含む）。

| 選択 group | exit / lane verdict | raw 結果 | 合計 | 最大 RSS | 証跡 |
| --- | --- | --- | ---: | ---: | --- |
| `wav-writer-float-encode`（復元後） | 0 / `pass` | 2/2 `SUCCESSFUL` | 56.483 s | 317640 KiB | [canonical](kani-canonical/verdict.json) |
| `wav-writer-integer-encode` | 0 / `pass` | 3/3 `SUCCESSFUL` | 78.708 s | 633236 KiB | [近傍](kani-neighbor-wav-writer-integer-encode/verdict.json) |
| `wav-pcm-float-conversion` | 0 / `pass` | 2/2 `SUCCESSFUL` | 63.602 s | 321396 KiB | [近傍](kani-neighbor-wav-pcm-float-conversion/verdict.json) |
| `wav-pcm-layout` | 0 / `pass` | 1/1 `SUCCESSFUL` | 55.108 s | 327708 KiB | [近傍](kani-neighbor-wav-pcm-layout/verdict.json) |

canonical の Float32 は 30.067 s / 317640 KiB、
Float64 は 26.416 s / 315308 KiB。復元前の非変異 canonical は同じ 2 件が
3.955 s / 90116 KiB で完了した。これは温まったビルド成果物の影響を
含む観測であり、復元後との比を solver 性能差とはみなさない。
近傍 3 group の再実行計は 197.418 s、最大 633236 KiB。

### 登録前の solver cost

`AL_KANI_HARNESSES=wav_writer_float32_sample_exact,wav_writer_float64_sample_exact
AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=<spike-solver-cost> mise exec -- node
evidence/al274-wav-writer-float-encode-proof/run-candidate.mjs` は exit 0、
候補 2/2 の raw verdict が `VERIFICATION:- SUCCESSFUL`。
Float32 は 14.945 s / 316980 KiB（solver 5 回の合計約 0.232 s）、
Float64 は 6.165 s / 315432 KiB（solver 2 回の合計約 0.00024 s）。
全域で目標の 300 s/proof・4 GiB 未満に収まり、入力分割や solver の変更は不要だった。
候補の実行は canonical assurance 集計に含めない。

### Mutation と復元

`git apply mutation-revert/byte-order.patch`（パスは本証跡ディレクトリ相対。
実行はリポジトリルート）で、両製品関数の `to_le_bytes` を
`to_be_bytes` に変えた。Float32 は非 NaN の wire equality と NaN の指数
assertion、Float64 は入力との wire equality が失敗した。対象は
`crates/al-media/src/wav.rs` のみ。`git apply -R` で逆適用し、
保存した元ファイルとの `cmp` と SHA-256 照合がともに exit 0。
正規 mutation lane は exit 1 / `fail`（意図的）、両 raw log が
`VERIFICATION:- FAILED`、55.711 s / 317132 KiB
（[verdict](kani-mutation/verdict.json)、[復元](mutation-revert/canonical-restore.txt)）。

| 状態 | SHA-256 |
| --- | --- |
| 適用前・復元後 | `6067881399e5634d16c05bbd02af32e1dbb35b43c10a732fceee8714523ccb68` |
| 適用後 | `d22badd18141a3dd6ff75af3fdfd51a622136600d46f1bff3c758302883cbe0b` |

登録前の候補 lane でも mutation は exit 1 / `fail`（意図的）、
復元後は exit 0 / `pass` 2/2。手順と出力は
[復元証跡](mutation-revert/)、[候補 mutation](kani-mutation-candidate/verdict.json)、
[候補復元後](kani-post-revert-candidate/verdict.json) に保存した。

### 旧新の違い

旧 `writer_round_trip_float32` / `float64` は NaN を除いた表現可能な値
（Float32 は `f32` の拡張）で、1 frame を writer から decoder まで通し、
metadata とサンプル値を検査する。旧 Float32 は 900 s 枠の試行で 947 s、
symex 中に 2.4 GiB を観測したが timeout。Float64 の試行完了値はなく、
旧 1500 s 枠の canonical では両方 timeout した
（[旧記録](../al274/verification.md)）。
timeout 到達時刻は証明完了時間ではなく、RSS の途中値は peak ではない。
新 proof は全 binary64 パターンを対象とするが、保証は scalar byte だけ。
旧新で対象と計測条件が異なるため、速度比・メモリ削減率は算出しない。
既存 writer round-trip proptest は接続の別保証として維持した。

## 整合性検査

Windows x86_64 で実行。matrix validator は registry 照合に加え、
今回の 2 proof について lane verdict、raw 成功と予算内の計測値を照合する。

| コマンド | exit | 結果 | 証跡 |
| --- | ---: | --- | --- |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass | [node check](native/node-check.txt) |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | 生成完了 | [build](native/build-matrix.txt) |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。81 canonical / 62 local / 19 legacy | [validator](native/validate-matrix.txt) |
| `mise exec -- prek run --all-files` | 0 | Pass。初回 exit 1 は新規ログの整形のみ、再実行で解消 | [初回](native/prek-initial.txt)・[最終](native/prek.txt) |
| `git diff --cached --name-only origin/main` と `git diff --name-only` | 0 | 補助証拠：lease 外なし | [変更パス](native/lease-diff.txt) |

コミット時の整形で新規ログの行末空白と JSON の体裁を正規化した。
raw verdict、計測値、および製品ソースの SHA-256 は変えていない。

## 残る保証

WAV-PCM-CONV-007 全体は NotRun。Float32 NaN の符号・ペイロード・quiet bit
（writer/decode）、Float64 を含む writer 全体の NaN ビット保存、
WAV-WRITER-009、frame interleaving、Vec/sample loop、reader/writer
round-trip 合成、parser integration、diagnostics、I/O、allocation、
公開 API 全体 no-panic、MP4/AVI residual、完全 cost matrix は未証明。
legacy proof retire、runner/Daily CI redesign、`audio-lens#278` の文書責務分離
も対象外。docs index は Coordinator が統合時に整備する。
Ruviform へ還元する共通実装・契約の候補はなく、Issue は起票していない。
