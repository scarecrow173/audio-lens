# WAV f32 NaN の native/Kani 不一致

WAV-PCM-CONV-007 と WAV-ROUNDTRIP-010 の bit 保存は **Required/Fail**。
実装の再現基準は `origin/main` の `ce2ae6036c2a773048424ce1dd01d1f20afb2c2c`。
[環境記録](./environment.txt)に OS、Rust、Kani、CBMC、Ruviform の版を記す。

## 最初に異なる bit

| 入力 f32 wire bits | Windows native の widen → narrow | Kani 0.68.0 / CBMC 6.11.0 の widen → narrow |
| --- | --- | --- |
| signaling `0x7f800001` | `0x7ff8000020000000` → `0x7fc00001` | `0x7ff0000000000001` → `0x7f800001` |
| quiet `0x7fc00001` | `0x7ff8000020000000` → `0x7fc00001` | `0x7ff0000000000001` → `0x7f800001` |

native の公開経路は、Float32 mono 48 kHz の WAV 1 sample を `decode_wav` と `read_wav_range(0, 1)` で読み、`WavWriter::write_samples` で Float32 に戻す。両 reader は `decode_samples` から `decode_wav_pcm_f32_sample` を呼ぶ。writer は `WavEncoding::encode_sample` から `encode_pcm_f32` を呼ぶ。`wav.rs` に一時追加した native scalar test と Kani harness は、同じ helper に同じ little-endian bytes を渡し、出力 `u32` を入力 `u32` と比較する。native scalar test では定数と `black_box` を通した実行時入力で同じ反例を得た。[公開経路ログ](./native-public.txt)・[scalar ログ](./native-scalar.txt)・[診断コード](./diagnostic.rs.txt)

主因は **(d) CBMC の浮動小数点変換モデル**。Kani は float 間の cast を GOTO の数値 cast へ下ろす。CBMC の `float_utilst::conversion` は幅変換後に pack し、`float_utilst::pack` は NaN を正符号、指数全 1、fraction の最下位 bit だけ 1 にする。定数処理側の `ieee_float_valuet::pack` も NaN fraction を 1 にする。したがって、正の `0x7f800001` は CBMC が narrow で作る NaN と偶然一致する。quiet 側に入力を替えると bit 同一性は Fail になる。scalar で最初の差は `f64::from(f32)` の出力 bit に現れた。[Kani cast lowering](https://github.com/model-checking/kani/blob/kani-0.68.0/kani-compiler/src/codegen_cprover_gotoc/codegen/rvalue.rs)・[CBMC symbolic pack](https://github.com/diffblue/cbmc/blob/cbmc-6.11.0/src/solvers/floatbv/float_utils.cpp)・[CBMC constant pack](https://github.com/diffblue/cbmc/blob/cbmc-6.11.0/src/util/ieee_float.cpp)

- **(a) harness/assertion**。元の定数 probe が固定表現そのものを選んだため、同じ入力値に戻るだけで保存に見えた。`kani::any::<u32>()` を同一入力に限定した probe でも `cover` は SATISFIED、assertion は SUCCESSFUL。quiet 入力での identity Fail と wire 下位 bit の XOR mutation の Fail は、assertion が出力差を検出することを示す。
- **(b) native 契約**。公開経路も scalar も独立した期待値として元の wire bits を使う。両方が同じ実行時反例を返す。分類が同じまま quiet bit が変わる。
- **(c) production seam**。両経路が共有する変換 helper だけで一致の破れを再現した。ヘッダ・範囲計画・I/O は反例成立に不要。
- **(d) 到達性・unwinding**。手で設定した unwind 上限、unwinding assertion の無効化、stub は使っていない。定数 probe は `assume` なし。シンボリック診断では対象 bit にのみ絞り、round-trip と両入力の固定表現の各 `cover` が SATISFIED になった。

## 再現と復元

`mise exec -- node evidence/al274-native-kani-float-semantics/replay.mjs` をリポジトリのルートで実行する。他の同一 worktree 検証や WSL Kani mirror を使う実行とは重ねない。script は既知の公開経路 witness と [scalar probe](./diagnostic.rs.txt) を読み込み、`wav.rs`、`formal_wav.rs`、runner を一時変更する。診断は `AL_KANI_HARNESS_GROUP=wav-nan-diagnostic`、`AL_KANI_TIMEOUT_MS=600000`、`AL_KANI_LOG_DIR=evidence/al274-native-kani-float-semantics/kani/diagnostic` を指定した正規 `mise run test-formal-kani` で実行する。script は子コマンドの exit と elapsed を記録して復元する。診断成否は各 assertion と `cover` の raw verdict で確認する。[再現記録と復元 SHA-256](./replay.json)

| 診断 assertion | 判定 | elapsed ms | RSS KiB |
| --- | --- | ---: | ---: |
| [定数 signaling の往復同一性](./kani/diagnostic/kani-diag_wav_nan_constant_round_trip.txt) | SUCCESSFUL / exit 0 | 6314 | 322812 |
| [シンボリック signaling の往復同一性](./kani/diagnostic/kani-diag_wav_nan_symbolic_round_trip.txt) | SUCCESSFUL / exit 0。入力到達 | 6077 | 323372 |
| [signaling を native の f64 bits に widen](./kani/diagnostic/kani-diag_wav_nan_symbolic_widen.txt) | FAILED / exit 1 | 6506 | 322968 |
| [native の f64 bits を native の f32 bits に narrow](./kani/diagnostic/kani-diag_wav_nan_native_quiet_narrow.txt) | FAILED / exit 1 | 6947 | 322360 |
| [signaling と quiet の両方を CBMC 固定表現に変換](./kani/diagnostic/kani-diag_wav_nan_cbmc_representation.txt) | SUCCESSFUL / exit 0。両入力到達 | 6943 | 324700 |
| [quiet の往復同一性](./kani/diagnostic/kani-diag_wav_nan_quiet_identity.txt) | FAILED / exit 1 | 5570 | 322768 |
| [signaling の往復出力を XOR 1 して同一性を検査](./kani/diagnostic/kani-diag_wav_nan_mutated_round_trip.txt) | FAILED / exit 1 | 5755 | 322944 |

mutation は診断 assertion に渡る整数出力を 1 bit 反転した。native/Kani の意味論差の検出には、独立した widen/narrow assertion と quiet 入力の負例を用いた。初回試行では native scalar test の Kani 属性に `cfg(kani)` がなくコンパイルに失敗した。属性を分離して全診断を再実行し、上表には再実行を記録した。3 ファイルすべての byte-for-byte equality を復元後に確認した。診断を canonical registry や assurance pack に登録する変更はない。

## 復元後のローカル検証

| コマンド | 環境 | exit | 結果 |
| --- | --- | ---: | --- |
| `mise run fmt` | Windows | 0 | Pass |
| `mise run check al-media` | Windows | 0 | Pass |
| `mise run lint al-media` | Windows | 0 | Pass |
| `mise run test al-media` | Windows | 0 | Pass |
| `mise run test-formal` | Windows | 0 | Pass。既存の宣言領域 |
| `mise run test-formal-kani` の `wav-pcm-float-conversion` | WSL Ubuntu | 0 | 2/2 Pass。f32 の NaN は分類のみ |
| `mise run test-formal-kani` の `wav-writer-float-encode` | WSL Ubuntu | 0 | 2/2 Pass。f32 の NaN は分類のみ |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` と `validate-matrix.mjs` | Windows | 0 / 0 | Pass。canonical 108、local 89、legacy 19 |
| `mise exec -- prek run` | Windows | 0 | Pass |

[Windows 実行記録](./post-revert-native.json)・[float decode verdict](./kani/post-revert/wav-pcm-float-conversion/verdict.json)・[float writer verdict](./kani/post-revert/wav-writer-float-encode/verdict.json)。後二者は group 名、600000 ms と個別の `kani/post-revert/<group>` のログ出力先を env に指定した。

診断 lane の harness elapsed は合計 44112 ms、最大観測 RSS は 324700 KiB。復元後の decode group は 15603 ms / 329580 KiB、writer group は 16773 ms / 325100 KiB。RSS は各実行の `/usr/bin/time -v` の報告を使う。いずれも今回の単発実行で、速度差や並行実行時のプロセスツリー全体の peak を示す値ではない。native の公開経路と scalar の elapsed は 5993 ms、6284 ms。Windows 子プロセスの RSS は NotRun。89 件の controlled pack の再計測も NotRun。

## 保証境界と次の検査

この CBMC の SUCCESSFUL は native での符号・payload・quiet bit 保存の証拠から除外する。CBMC の NaN 固定出力は NaN なので、既存の f32 NaN 分類、非 NaN 精度、f64 の算術を伴わない wire bit 同一性に関する近傍 proof の宣言範囲は維持する。[Rust の NaN bit 規則](https://doc.rust-lang.org/std/primitive.f32.html#nan-bit-patterns)

後続 slice で、入力 bit を保持する責務と互換性を検討し、実装修正の要否と NaN 契約を判断する。現行経路の検査には対象 OS 上の整数 wire oracle を使い、signaling/quiet の対を読み込みと再 encode で照合する。将来の全域証明は、bit 保存を担う実装が承認された場合に、表現を保持する production seam を整数 bitvector として検査し、公開経路との接続を native oracle で確認する。float cast を残す場合は、Rust が許す複数の NaN 出力を扱えるモデルを検証する候補がある。

pstack Runtime Verification は Windows の公開・scalar 両経路で期待した反例を検出。Formal Verification は CBMC の固定表現の再現と復元後の近傍 4 proof。別 OS の native witness、独立 swarm、cross-model trail review、merge 後の対象 main SHA の統合 CI 証拠は NotRun。whole-call/dynamic arbitrary length の形式的保証は Deferred。docs index は Coordinator が統合時に整備する。
