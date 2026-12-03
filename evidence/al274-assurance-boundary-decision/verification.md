# 検証記録

対象は Windows x64 の docs/evidence-only slice。base は `3ee3e308`。`git fetch origin main` と `git merge --ff-only origin/main` は exit 0、最新 main と一致した。

| 検証 | コマンド・方法 | exit | 結果 |
| --- | --- | ---: | --- |
| matrix 再生成 | `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。108 canonical / 89 local / 19 legacy / 12 spike / 14 proptest |
| matrix 書式 | `mise exec -- biome check --write evidence/al274-kani-coverage-matrix/coverage-matrix.json` | 0 | Pass。再生成の書式差分のみ解消し、matrix は base と差分なし |
| matrix validation | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。deterministic 18 / properties 30 を含め照合 |
| Markdown/front matter/リンク | PowerShell で必須 front matter keys、code fence の対応、6 Markdown の40ローカルリンク先の存在を検査 | 0 | Pass。[記録](./markdown-links.txt)。外部 URL は対象外 |
| 軽量衛生チェック | `mise exec -- prek run --all-files` | 0 | Pass。[記録](./prek.txt)。illegal Windows names は no files で Skipped |
| 差分検査 | `git diff --check` と generated matrix の `git diff --exit-code` | 0 | Pass。matrix 値と production/test/proof code は差分なし |

上記ログは [build-matrix.txt](./build-matrix.txt) と [validate-matrix.txt](./validate-matrix.txt) を参照する。現在の証拠の構造・整合性を検査した結果であり、過去の proof を再実行した結果ではない。

Runtime Verification: NotRun。Formal Verification: NotRun。Rust build/test: NotRun。production/test/proof code を変更していないためである。統合検証は merge 後の main SHA の必須 CI 証拠が揃うまで NotRun。

判断の自己点検では、documented induction の有限 domain と一般ステップを区別し、WAV lossless 契約に MP4 の NaN 例外を加えていないことを確認した。pstack の deslop は文書差分に自己適用した。独立 swarm/Comment Sicko/cross-model review は Dispatch の subagent 禁止に従い NotRun。独立受入の代用にはしない。

forge は `origin` CLI が利用できないため、playbook の既定である `gh` を使用する。

docs index と旧 evaluation validator は未変更。Coordinator が統合時・後続 slice で扱う。
