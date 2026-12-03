# 処理境界の仕様と matrix の検証

Windows 11 Pro x64。基準は `origin/main` の `dccef383e9d2548e3953a06955ddb350ccd4421f`。

| 受入条件 | コマンド・方法 | 結果 |
| --- | --- | --- |
| 仕様と matrix の処理境界・反例の判定が一致する | `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | exit 0。JSON と Markdown を再生成した。 |
| 要求状態・verdict・既存証拠を保持する | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | exit 0。canonical 111、local 92、legacy 19、spike 12、proptest 14、deterministic 19、Property 30。旧 bit 同一性 assertion の Fail と、現行の WAV/MP4/AVI の Required/NotRun を照合した。 |
| 既存 proof・テスト・コストのデータを保持する | `mise exec -- python -` で base と生成 JSON の harness、proptest、deterministic regression、group cost、件数を比較 | exit 0。比較したデータは一致。Property の要求状態は全件同一で、overall verdict が変わったのは WAV-PCM-CONV-007 と WAV-ROUNDTRIP-010 のみ。 |
| 仕様、後続 lease、Ruviform Issue 文案への参照が解決する | `mise exec -- python -` で Markdown の fence と文末改行、仕様の YAML front matter、相対リンクと見出しを検査。本文と [判断記録](decision.md)、[起票文案](ruviform-issue-draft.md) を照合 | exit 0。仕様の front matter は base と一致。 |
| リポジトリの文書・静的検査 | `mise exec -- prek run --all-files`、`git diff --cached --check` | exit 0。全フックを実行し、該当ファイルのないチェックは Skip。 |

Runtime Verification と Formal Verification は NotRun。既存の native witness と proof の記録を参照した。公開無変換転送と精度変換の統合検証、DSP・解析・再生の非有限値処理の検証は後続 lease で行う。

ローカル結果はこの文書と matrix の変更範囲に対する検証である。統合検証は merge 後の対象 main SHA の必須 CI 証拠で判定する。
