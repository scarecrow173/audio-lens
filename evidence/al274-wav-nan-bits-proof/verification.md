# WAV f32 NaN bits の反例報告

2026-12-04 JST。WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 は **Required/Fail**。
本 PR は proof closure の取得ではなく、承認された反例報告である。Issue #274 は tracking のまま残す。
起点と production subject の Sync Commit は `2f7a768237ac1c0536a534c8da65ebcc132bf52e`。
反例・matrix/docs・検証証跡の Sync Commit は `9358f70cf92bd77258196bfedcf916873cdfa2fe`（後続は台帳・この参照のみ）。
production semantics・公開契約・error message は変更しない。MP4/AVI proof と docs index は変更しない。

## 観測と原因

本番 `WavWriter` で Float32 mono/48000 Hz/1 sample の header を作り、payload の 4 byte を独立した整数 wire bits で置換する。
`decode_wav` と `read_wav_range(0, 1)` を通して同じ f64 bit 列を得て、同形式の本番 writer に戻す。
期待値は入力 wire bits 自身であり、proof-only decoder/encoder/model は使わない。

| source f32 bits | decode / range f64 bits | 再 encode f32 bits | 同一性 |
| --- | --- | --- | --- |
| `7f800001` | `7ff8000020000000` | `7fc00001` | Fail |
| `7fc00001` | `7ff8000020000000` | `7fc00001` | 同一 |
| `ff800001` | `fff8000020000000` | `ffc00001` | Fail |
| `ffc00001` | `fff8000020000000` | `ffc00001` | 同一 |
| `7fbfffff` | `7fffffffe0000000` | `7fffffff` | Fail |
| `7fffffff` | `7fffffffe0000000` | `7fffffff` | 同一 |

固定の signaling/quiet pair が decode ですでに同じ表現になる。`decode_samples` が呼ぶ
`decode_wav_pcm_f32_sample` の `f64::from(f32::from_le_bytes(bytes))` が最初に識別を失う境界である。
`WavWriter::write_samples` → `WavEncoding::encode_sample` → `encode_pcm_f32` には入力の quiet bit を復元する情報が残らない。
これは観測した Windows x86_64 の反例であり、全 OS/NaN の sign/payload 写像を規定するものではない。
quiet bit の反例一つで全 NaN bit 保存契約は成立しない。Accepted residual には移さない。

## Kani との不一致

[一時 scalar harness](./kani-witness.rs.txt) は production の decode/encode helper を直接呼び、同じ `0x7f800001` の bit 同一性を要求する。
Kani 0.68.0 / CBMC 6.11.0 は [SUCCESSFUL](./kani/negative-witness/verdict.json) と返した。
native の反例と不一致なので、これは NaN bit 保存の proof として不採用とする。原因を Kani/CBMC/Rust lowering の特定箇所まで確定していない。
新規 canonical harness/group には登録せず、assurance pack と完了 proof cost にも計上しない。
初回の replay wrapper は Fail を期待したため exit 1 になった（[初回記録](./kani-first-attempt.json)）。
再実行 wrapper は raw verdict と保証適合性を分けて保存する。wrapper exit 0 は製品契約の Pass を意味しない。

## 検出能力・復元・再現

`mise exec -- node evidence/al274-wav-nan-bits-proof/replay-negative-witness.mjs native` は
[native witness](./native-witness.rs.txt) を `formal_wav.rs` に一時追加し、正規 `mise run test al-media --test formal_wav wav_nan_bits_negative_witness` を実行する。
[raw log](./native-negative-witness.txt) の exit 101 と assertion Fail が負例の検出である。
`kani` mode は上記 scalar harness と一時 registry entry を追加し、正規 `test-formal-kani` subset を実行する。
`mutation` mode は production decode の結果に `* 0.0` を一時追加し、既存 `wav_pcm_float32_sample_exact` が
[VERIFICATION:- FAILED](./kani/mutation/verdict.json) / exit 1 になることを確認する。
これは非 NaN 変換も壊す検出能力の確認であり、NaN bit 保存の負例を Kani が検出したという意味ではない。

各 mode は `finally` で対象ファイルを復元し、前後 SHA-256 と byte-for-byte equality を保存する。
[native](./native-negative-witness.json)、[Kani](./kani-negative-witness.json)、[mutation](./mutation-negative-witness.json) の全対象で一致した。
最終 tree の `wav.rs` / `formal_wav.rs` / runner は Sync Commit と同一である。
再現 script は作業 tree を一時変更するため、同じ tree の検証と並列実行しない。

## ローカル検証

環境は Windows 11 Pro 10.0.26300 / x86_64-pc-windows-msvc、Rust 1.99.1、Node 26.12.1。
Ruviform resolved SHA は `15a2d0ca618cfb6d5f28aea81c753982590a8a1d`。詳細は [環境記録](./environment.txt)。
全 canonical command の OS/引数/exit/elapsed は [checks.json](./checks.json) と対応する raw log に記録する。

| 検証 | 環境 | exit | 結果 |
| --- | --- | ---: | --- |
| `mise run fmt` | Windows | 0 | Pass |
| `mise run check al-media` | Windows | 0 | Pass |
| `mise run lint al-media` | Windows | 0 | Pass |
| `mise run test al-media` | Windows | 0 | Pass |
| `mise run test-formal` | Windows | 0 | Pass。既存 generator の非 NaN 等の領域だけ |
| `AL_KANI_HARNESS_GROUP=wav-pcm-float-conversion ... mise run test-formal-kani` | WSL Ubuntu | 0 | 2/2 Pass。NaN は分類だけ |
| `AL_KANI_HARNESS_GROUP=wav-writer-float-encode ... mise run test-formal-kani` | WSL Ubuntu | 0 | 2/2 Pass。f32 NaN は分類だけ |
| matrix build / validate | Windows / mise exec node | 0 | Pass。108 canonical / 89 local / 19 legacy |

両 Kani group は `AL_KANI_TIMEOUT_MS=600000`、`AL_KANI_LOG_DIR=evidence/al274-wav-nan-bits-proof/kani/post-revert/<group>` を指定した。
`prek` は [prek.txt](./prek.txt) と [exit code](./prek.exitcode) を参照する。
pstack Runtime Verification は native production 経路で反例検出、Formal Verification は隣接4 proof Pass・NaN bit 保存は Fail である。
独立 swarm / Comment Sicko / cross-model trail review は「自分で行う・subagents 禁止」に従い NotRun。自己 diff review で代替したとの主張はしない。
ローカル検証は変更範囲の検証であり、統合検証は merge 後の対象 main SHA の CI 証拠を Coordinator が確認するまで NotRun。

## cost と未対応

| lane | harness elapsed 合計 | max observed RSS KiB | 解釈 |
| --- | ---: | ---: | --- |
| post-revert float decode 2 proof | 12300 ms | 323832 | scoped proof Pass |
| post-revert float writer 2 proof | 11791 ms | 325140 | scoped proof Pass |
| 上記4 proof 合計 | 24091 ms | 325140 | RSS は最大値。並列 process-tree peak ではない |
| mutation 1 proof | 9681 ms | 329880 | 検出 Fail の試行 cost。完了 proof cost に含めない |

native replay の wall elapsed と未計測 RSS、Kani diagnostic の各試行 cost はそれぞれの JSON に残す。
Kani の RSS は `/usr/bin/time -v`。native parent RSS を子 process peak として使わない。
Kani compilation/cache・環境・境界の異なる旧 whole-call proof と速度比を計算しない。
現行89 member controlled pack の再測定は NotRun。本件の4 proof を pack cost に合算しない。

- NaN の全 sign/payload の保証、native と Kani の意味論差の原因特定は未完了。
- 次 slice は signaling/quiet の識別情報を保持する責務と互換性を調べ、実装修正の要否と契約判断を決める。必要な契約変更は別途承認する。
- 修正承認後に scalar と固定 prefix 接続の bit exactness、negative witness の正常化、mutation/revert を再検証する。
- whole-call/dynamic arbitrary length の形式的保証は Deferred/未証明。有限 witness を全域証明に拡張しない。
- docs index は Coordinator が統合時に整備。Issue close と他 repo の変更は行わない。

Attention: native Fail と Kani SUCCESSFUL の不一致がある。独立レビューは NotRun。
