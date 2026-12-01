# MP4 PCM float stream ordering の検証

`origin/main` `8ee585ab5895fa2118439eb31c91293935ab7bc0` から開始し、mutation 復元後の再 fetch でも同 SHA だった。実装差分は `#[cfg(kani)]` 内の proof と registry の追加、仕様・証跡のみ。production `decode_pcm_bytes`、公開 API、エラーの種別・順序・文言、既存テストには差分がない。[環境とツール版](environment.txt)・[境界、前提、残余](boundary-analysis.md)。

## Runtime Verification

Windows x86_64。実行時刻は UTC（2026-12-01、JST では 2026-12-02）。native 実走は Formal Verification と区別する。

| コマンド | 時刻 UTC | Exit | 結果 |
| --- | --- | ---: | --- |
| `mise run fmt` | 16:01:22 | 0 | Pass、[ログ](native/fmt.txt) |
| `mise run check al-media` | 16:01:24 | 0 | Pass、[ログ](native/check-al-media.txt) |
| `mise run lint al-media` | 16:01:47 | 0 | Pass、[ログ](native/lint-al-media.txt) |
| `mise run test al-media` | 16:01:55 / 復元後 16:07:03 | 0 / 0 | Pass、[初回](native/test-al-media.txt) / [復元後](native/post-revert-test-al-media.txt) |
| `mise run test-formal` | 16:02:26 / 復元後 16:07:07 | 0 / 0 | 各回 14 件 Pass（13 proptest + deterministic 1）、[初回](native/test-formal.txt) / [復元後](native/post-revert-test-formal.txt) |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 16:05:40 | 0 | Pass、[exit code](native/runner-syntax.exitcode) |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 16:09:10 | 0 | 85 canonical / 66 local、[出力](native/build-matrix.txt) |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 16:09:10 | 0 | `validate-matrix: PASS`、[出力](native/validate-matrix.txt) |
| `mise exec -- prek run --all-files`（初回） | 16:11:51 | 1 | 証跡の末尾空白・改行と JSON/JS 書式を自動修正、[ログ](native/prek-first.txt) |
| `mise exec -- prek run --all-files`（再実行） | 16:13:05 | 0 | Pass、[ログ](native/prek.txt) |

`check` と `test` で出た mbx のキャッシュ path mapping 警告は、ログに残した。lease 照合は `git diff --name-only` と staged file 一覧で行い、mise/prek の代用にはしない。

初回 hook が整形した実行ログ・verdict は整形前の bytes を `pre-hook-captures.tar.xz` に保持した。整形後のテキストは行末空白・末尾改行以外が一致し、verdict JSON は parse 後の内容が一致することを照合した。

## Formal Verification

Windows x86_64 + WSL2 Ubuntu 24.04.4 LTS、Kani 0.68.0 / CBMC 6.11.0。全行で `AL_KANI_TIMEOUT_MS=600000 AL_KANI_HARNESS_GROUP=<group> AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-float-order-proof/<lane> mise run test-formal-kani` を実行した。合計時間は harness の起動から終了までの合計で、WSL mirror 準備は含まない。peak RSS は `/usr/bin/time -v` の per-harness 測定値の最大であり、lane 全体の同時メモリ量ではない。

| Group / lane | 開始 UTC | Exit / verdict | 検証件数 | 合計 ms / peak KiB |
| --- | --- | --- | ---: | ---: |
| `mp4-pcm-decode` / [canonical](kani-canonical/verdict.json) | 16:02:28 | 0 / pass | 7/7 | 113,772 / 518,448 |
| `mp4-pcm-decode` / [mutation](kani-mutation/verdict.json) | 16:05:11 | 1 / fail（意図的） | 5/7 | 108,339 / 518,576 |
| `mp4-pcm-decode` / [post-revert](kani-post-revert/verdict.json) | 16:07:09 | 0 / pass | 7/7 | 106,755 / 517,060 |
| `mp4-pcm-float-conversion` / [scalar regression](kani-regression-float-conversion/verdict.json) | 16:08:58 | 0 / pass | 2/2 | 10,600 / 322,400 |
| `mp4-pcm-extraction` / [extraction regression](kani-regression-extraction/verdict.json) | 16:09:11 | 0 / pass | 5/5 | 34,825 / 436,884 |

採用 verdict は復元後の lane。幅 32 は 13,672 ms / 516,928 KiB、幅 64 は 11,271 ms / 517,060 KiB。両方の raw log は `VERIFICATION:- SUCCESSFUL`、タイムアウトなし、unwinding assertions を有効にしたまま 600 秒以内・4 GiB 未満だった。初回の幅 32 / 64 の symex は約 0.82 / 0.87 秒、最終 solver 呼び出しは約 0.75 / 0.12 秒で、harness 起動時間と solver 単体の時間は異なる。個別 elapsed・RSS・終了状態は各 lane の `details` と raw log を参照。

## Mutation と復元

production loop の float 分岐だけで、反復 `index` に対して後端 `data.len() - index * width` から 1 sample を渡した。[一時差分](mutation-revert/reverse-float-order.diff) の結果、幅 32 / 64 ともに `float stream sample bits` と `float stream sample NaN class` が失敗し、raw log は `VERIFICATION:- FAILED` を返した。従来の 5 件は Pass。Kani の compile error や unwind 不足による失敗ではない。

一時変更前に保存したファイルを `cp` で戻し、`cmp` は exit 0。前後の SHA-256 は `26b482b8b3976e72df690f8fe7fe87d7c602aba0c4f4e5f60fba307bfe5496b8` で一致した。[照合記録](mutation-revert/sha256.txt)。復元後に `test al-media`、`test-formal`、`mp4-pcm-decode` が再 Pass。

## コストの限定比較と残余

新しい 2 件の post-revert 所要時間の合計は 24.943 秒。旧 [validation/integer 5 件](../al274-mp4-pcm-decode-proof/kani-post-revert/verdict.json) は 89.121 秒 / 507,660 KiB、既存 [float scalar 2 件](../al274-mp4-pcm-float-conversion-proof/recheck-main-45f5c1d/kani-canonical/verdict.json) は 17.085 秒 / 322,620 KiB。今回は同じ `mp4-pcm-decode` group で 7 件を再実行できるが、選択内容・キャッシュ条件が異なるため速度比を算出しない。旧 [MP4 whole-call](../al274/verification.md) は 1,500 秒 cap で未完了であり、対象範囲と RSS 観測方法が異なる。timeout は証明完了コストではない。Property/pack 完全 cost matrix と全件 Kani lane は NotRun。

保証は 2 channel × 2 frame、両 endian、有限 alphabet の全組合せでの Float32 / Float64 C4/C5 のみ。NaN のビット同一性や NaN 同士の交換を証明しない。C1/C2 の任意長 chunk-map/stream-copy、multi-chunk、mono/3+ channel、1/3+ frame、任意長 Vec/stream、parser integration/C6、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic は NotRun。AVI residual、MP4-TABLE-005 closure、WAV-FMT-005、WAV-WRITER-009、legacy proof retire、runner/Daily CI、文書責務の再構成（`audio-lens#278`）は後続。

Ruviform に還元する汎用実装は追加せず、Issue 未起票。docs index と merge 後の main 対象 SHA の CI/Daily は Coordinator が担当する。局所結果から MP4-PCM-EXTRACT-007 全体や統合検証の Pass は導かない。

PR #330 作成後、2026-12-01 16:14 UTC に `gh run list --branch feature/274-mp4-pcm-float-order-proof` と `gh pr view 330 --json headRefOid,statusCheckRollup` を read-only で確認した。検証対象コミット `d34cc8ce9962db6eb6be24f62ffb118dab09bed8` に branch run / PR check はなかった。`ci.yml` は手動 dispatch、`daily-ci.yml` は schedule または手動 dispatch が入口で、push / pull request の trigger はない。手動 dispatch は行わず branch CI は NotRun。
