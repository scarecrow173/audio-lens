# MP4-PCM-EXTRACT-007 C1 caller-loop mutation evidence

mutation は production semantic のみを一時変更し、proof 側の検出能力を確認した。各 lane の exit は 1、runner verdict は `fail`、対象 raw Kani log は `VERIFICATION:- FAILED` だった。runner error、compile error、timeout、unwinding assertion は検出証拠に使っていない。

| mutation | 対象 proof | 検出 | 対象 proof cost | lane cost | revert |
| --- | --- | --- | ---: | ---: | --- |
| `c1-first-error-continues` | `mp4_c1_build_chunk_map_first_error_stop_bounded_exact` | lane exit 1 / runner `fail` / Kani FAILED。もう一方の proof は pass | 15034 ms / 421256 KiB | 26753 ms / 421256 KiB | cmp exit 0 / SHA-256 `12f1218a55c62fec169b39fb4ffbb9bad980c2e3ecdffe8c5a399c18ed06b536` |
| `c1-trailing-check-disabled` | `mp4_c1_build_chunk_map_trailing_overlong_bounded_exact` | lane exit 1 / runner `fail` / Kani FAILED。もう一方の proof は pass | 10903 ms / 420428 KiB | 23903 ms / 421976 KiB | cmp exit 0 / SHA-256 `12f1218a55c62fec169b39fb4ffbb9bad980c2e3ecdffe8c5a399c18ed06b536` |

`c1-first-error-continues` は caller の `append_chunk_samples(...)?` を error を捨てて続行する形へ変え、first-error proof だけが失敗した。`c1-trailing-check-disabled` は trailing exhaustion check を `idx > sizes.len()` へ変え、trailing proof だけが失敗した。この選択的失敗は、2 proof が別々の caller 制御点を検査していることを示す。

mutation/revert 時の byte-for-byte baseline SHA-256 は `12f1218a55c62fec169b39fb4ffbb9bad980c2e3ecdffe8c5a399c18ed06b536` だった。その後 `cargo fmt` により新規 proof の空白だけが正規化され、最終対象 blob SHA-256 は `1d7d5b63a04c2c4e09f881a4617f4a3683dd586215698d9a07c45f3384b7bd61` である。formatting は semantic mutation の revert を巻き戻すものではなく、最終 canonical lane は formatting 後の source で再実行する。
