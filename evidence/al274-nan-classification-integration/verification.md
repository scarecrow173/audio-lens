# 公開 PCM 経路の NaN 分類

対象は AudioLens の [Issue #274](https://github.com/scarecrow173/audio-lens/issues/274)。
検証対象の Sync Commit は `ea0986d21a83bf947388b967121711105dd7bf9b`。
ベースは `534ec253aad070b9eff9c4fbcb1d08b30c6339f7`。Ruviform の解決済み SHA は
`Cargo.lock` の `15a2d0ca618cfb6d5f28aea81c753982590a8a1d`。実装は検証コードと実行入口の追加で、製品の変換処理に差分はない。

## 接続と oracle

| 経路 | 入力と観測点 | 保証種別 |
| --- | --- | --- |
| WAV `decode_wav`、`read_wav_range`、`WavWriter::write_samples` | Float32 stereo 10 frame の整数ワイヤ語、内側 8 frame の range、Float64 入力の Float32 出力語、書き戻した WAV の再 decode。writer には縮小固有の非 NaN 6 語を追加 | Example Tested |
| MP4 `decode_mp4` | Float32 `fpcm` 10 chunk、各 1 stereo frame、両 endian。sample table → chunk 順の抽出 → PCM decode | Example Tested |
| AVI `decode_avi` | Float32 WAVEFORMATEX (`cbSize=0`) と 2 個の `wb` で stereo 10 frame。parser → `decode_first_avi_audio` → `decode_waveformatex` | Example Tested |
| AVI `avi_audio_float32_nan_stereo_bounded_classification` | 固定 stereo 2 frame、2 個の `wb`。先頭の左 channel に全 Float32 NaN 語、残りに −0、+1.5、−∞。符号と仮数を symbolic にし、仮数 nonzero のみを assume。正負の signaling/quiet 全 4 区分を cover。unwind 18、stub なし | Bounded Exhaustive |

固定例の NaN 入力は各符号・各 signaling/quiet に 2 語ずつ。NaN は出力の指数部 all-one と仮数部 nonzero を整数として照合する。非 NaN の ±0、最小 subnormal、最小 normal、最大有限値、代表有限値、±∞ は既知の整数語と位置ごとに照合する。WAV writer は underflow、ties-to-even、overflow を個別に照合する。WAV reader 用の入力ファイルは整数語から組み立て、writer 出力の分類は reader を通す前に検査する。

既存 WAV/MP4 scalar proof は幅ごとのワイヤ同一性または精度変換を扱い、MP4 の既存 Float32 stream proof は固定 stereo 2 frame の有限 alphabet を扱う。従来の AVI float 接続 proof は mono 1 sample、±0 と代表有限値に限る。今回の AVI proof は最初の 1 位置で全 Float32 NaN を扱う。残る位置の NaN と任意形状への形式的一般化は Required/NotRun。CBMC の固定 NaN 表現を native の bit 保存証拠に用いない。

## 公開無変換転送

現行の WAV・MP4・AVI の公開 PCM 経路は `DecodedAudio.samples: Vec<f64>` を返す。WAV writer は `&[f64]` を受け取って出力形式へ符号化する。指定した範囲を同一 PCM 形式のサンプル語として全ビット転送する公開経路は三形式とも提供していない。MP4 C2 と AVI の `wb` 連結は内部の byte copy。WAV/MP4 の Float64 scalar proof も局所のワイヤ同一性までを扱う。将来の公開無変換転送は設計と整数サンプル語 oracle による接続検証が Required/NotRun。共通基盤の設計は `ruviform#1171` で追跡する。

## Mutation と復元

| 改変 | 検出した検証 | 実行結果 |
| --- | --- | --- |
| WAV Float32 writer で NaN→0 | `wav_public` の writer 出力語 | Windows exit 101。[patch](wav-narrow-zero.patch)・[実行ログ](wav-narrow-zero.txt) |
| MP4 Float32 decode で NaN→+∞ | `mp4_public` の出力語 | Windows exit 101。[patch](mp4-widen-infinity.patch)・[実行ログ](mp4-widen-infinity.txt) |
| AVI が共有する WAVEFORMATEX Float32 decode で NaN→0 | `avi_public` の出力語と Kani の最初の左 channel の分類 | Windows exit 101、Kani exit 1、assertion failure。[patch](avi-widen-zero.patch)・[native](avi-widen-zero.txt)・[Kani verdict](kani/mutation/verdict.json) |

各 patch は個別に適用し、変更前に保持したバイト列で復元した。[SHA-256](revert.txt) の before/after は全件一致した。配布する patch は `git apply --unidiff-zero --check <patch>` で適用可能と確認した。mutant の検出は成功で、表中の exit は改変版を実行した時の失敗を示す。native の改変コマンドは `mise run test al-media --test pcm_nan_classification <filter>`。Kani の改変は `avi-pcm-nan` group を指定した。

対照として全 NaN を正の quiet NaN に統一した場合、3 件とも Pass した。符号・payload・quiet bit が変わっても分類は維持される。復元後の 3 件も exit 0。
[対照 patch](nan-representation-control.patch)・[実行ログ](nan-representation-control.txt)・[復元後](native-final-post-revert.txt)

## Runtime Verification

Windows 11 Pro x64 10.0.26300、mise 2026.11.2、rustc 1.99.1。初回 lint の `chunks_exact_to_as_chunks` 指摘を修正し、Sync Commit で全コマンドを再実行した。結果は [ログ](native.txt) と [exit code](native-exits.txt) に記録した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass |
| `mise run test-formal` | 0 | Pass、`formal_wav` 11 件、`formal_containers` 8 件、`pcm_nan_classification` 3 件 |

## Formal Verification

Windows から Ubuntu WSL2 x86_64 の Kani 0.68.0、CBMC 6.11.0 を使った。
`AL_KANI_TIMEOUT_MS=600000`、`AL_KANI_HARNESS_GROUP=<group>`、
`AL_KANI_LOG_DIR=<evidence path>` を指定して `mise run test-formal-kani` を実行する。
既存 group の再実行は `3c76f79ffdba73df88487b05150970517c460bd4` で開始した。Sync Commit との差分は native テストの固定配列の読み方だけで、proof・runner・製品コードのバイト列は同一。初回の AVI 候補は cover を追加する前に実行した。表の AVI NaN proof は Sync Commit で対照 patch の復元後に再実行した。
費用は runner の per-harness elapsed の和と GNU time の最大 RSS。ファイルごとに必要なログ行を抜粋した。

| Group | 検証済み | elapsed ms | 最大 RSS KiB | 結果 |
| --- | ---: | ---: | ---: | --- |
| [avi-pcm-nan](kani/post-revert/avi-pcm-nan/verdict.json) | 1/1 | 11,786 | 382,524 | Pass |
| [wav-pcm-float-conversion](kani/post-revert/wav-pcm-float-conversion/verdict.json) | 2/2 | 16,296 | 330,596 | Pass |
| [wav-writer-float-encode](kani/post-revert/wav-writer-float-encode/verdict.json) | 2/2 | 12,132 | 326,508 | Pass |
| [mp4-pcm-float-conversion](kani/post-revert/mp4-pcm-float-conversion/verdict.json) | 2/2 | 12,608 | 330,872 | Pass |
| [mp4-pcm-decode](kani/post-revert/mp4-pcm-decode/verdict.json) | 7/7 | 118,288 | 526,520 | Pass |
| [avi-pcm-integration](kani/post-revert/avi-pcm-integration/verdict.json) | 3/3 | 95,692 | 1,057,384 | Pass |

6 group はすべて exit 0。17 proof の elapsed 合計は 266,802 ms、per-harness RSS の最大値は 1,057,384 KiB。
ホスト側の lane wall と lane process tree peak RSS は計測していない。

同期版の最初の `avi-pcm-nan` は 16,892 ms・546,264 KiB。ログを抜粋する際に最終 verdict 行を落としたため再実行し、表には分類 assertion、4 cover、最終 verdict を揃えた再実行の値を採用した。

従来の AVI 接続の実測は 3 proof で 93,631 ms・1,057,056 KiB。追加は Float32 stereo の分類 1 proof で、従来の mono 4 代表値とは入力領域が違う。計測条件が異なるため速度比は算出しない。93 member の controlled pack 全体は NotRun。

## 台帳の検証

Windows で `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs`、
`mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`、
`mise run measure-formal-cost-smoke`、変更ファイルに対する
`mise exec -- prek run --files` を実行した。
[生成](matrix-build.txt)・[照合](matrix-validate.txt)・[cost smoke](matrix-cost-smoke.txt)・[prek](prek.txt)

## 受入の残り

WAV-PCM-CONV-007、WAV-ROUNDTRIP-010、MP4-PCM-EXTRACT-007、AVI-PCM-005 の overall は Required/NotRun。公開無変換転送、MP4 C1/C2/C5 の任意長 theorem と production 対応、AVI の入力形状の一般化が残る。ローカル結果は変更範囲の検証であり、統合検証は merge 後の対象 main SHA の CI を確認する。GUI-L2 と EXT-L3 はこの変更の対象機能に該当しない。
