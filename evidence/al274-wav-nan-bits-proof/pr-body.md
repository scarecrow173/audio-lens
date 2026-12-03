Refs #274

## Why
WAV の同形式再 encode の lossless 契約について、signaling NaN の quiet bit が本番 decode で失われる反例を確認した。Coordinator 承認により proof closure から反例報告へ変更した。

## What changed
- Windows 本番 decode/range read/writer の固定1 sample負例、Kani scalar probe、mutation と byte-for-byte revert、再現 script を保存。
- WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 を Required/Fail として matrix/docs に同期。既存の分類・非 NaN proof の限定 Pass は維持。
- 同じ scalar assertion の Kani SUCCESSFUL は native Fail と不一致のため bit 保存の保証から除外。

## Scope
production semantics・公開契約・error message の変更なし。MP4/AVI proof、Issue close、docs index、他 repo の変更なし。

## Blast Radius
docs/evidence と matrix build/validation のみ。canonical registry は108件、local89件のまま。

## Verification
Windows 11 Pro 10.0.26300 x86_64、Rust 1.99.1。詳細・各 exit/elapsed/RSS は `evidence/al274-wav-nan-bits-proof/verification.md` と `checks.json`。
- `mise run fmt` / `check al-media` / `lint al-media` / `test al-media` / `test-formal`: 全て exit 0、Pass（各宣言領域）。
- native negative witness: `mise run test al-media --test formal_wav wav_nan_bits_negative_witness` は exit 101、Fail。`7f800001 → 7ff8000020000000 → 7fc00001`。
- Formal Verification: WSL Ubuntu、`AL_KANI_HARNESS_GROUP=wav-pcm-float-conversion` と `wav-writer-float-encode`、timeout600000ms、専用 log dir で `mise run test-formal-kani`: exit 0、4/4 scoped Pass、計24091ms、max RSS325140KiB。
- scalar diagnostic Kani: exit 0/SUCCESSFUL だが native 反例と不一致のため NaN bit 保存 proof として不採用。production mutation は exit 1/FAILED、SHA-256一致で復元。
- matrix build/validate と `mise exec -- prek run`: exit 0、Pass。
- Runtime Verification: 本番 native 経路で反例検出。独立 swarm/Comment Sicko/cross-model review は dispatch の subagent 禁止により NotRun。
- ローカル検証＝変更範囲の検証。統合検証は merge 後の対象 SHA の CI 証拠を Coordinator が確認するまで NotRun。

## 未対応の作業
実装修正・契約判断・native/Kani意味論差の原因特定は別 slice。全 NaN sign/payload は未証明、whole-call/dynamic arbitrary length の形式的保証は Deferred/NotRun。
docs index は Coordinator が統合時に整備。Issue #274 は close しない。
