# Verification — al274 closeout evidence evaluation

本書は docs/evidence-only slice の検証記録である。proof や製品コードは変更していない。ローカル検証は変更範囲の Markdown/構成/衛生検査であり、統合受入の代替ではない。merge 後の main SHA に対する必須 CI/Daily 証拠は Coordinator が確認する統合検証である。

## 実行結果

| 項目 | コマンド / 方法 | OS/環境 | exit code | 結果 |
| --- | --- | --- | ---: | --- |
| closeout input 再生成 | `mise exec -- node evidence/al274-closeout-evaluation/build-closeout-inputs.mjs` | Windows 11 Git Bash/MSYS2, Node v26.12.1 | 0 | Pass。`coverage-closeout-inputs.json` を coverage matrix から再生成 |
| closeout script syntax | `mise exec -- node --check evidence/al274-closeout-evaluation/build-closeout-inputs.mjs`、`mise exec -- node --check evidence/al274-closeout-evaluation/validate-closeout.mjs` | Windows 11 Git Bash/MSYS2, Node v26.12.1 | 0 | Pass |
| closeout evidence validator | `mise exec -- node evidence/al274-closeout-evaluation/validate-closeout.mjs` | Windows 11 Git Bash/MSYS2, Node v26.12.1 | 0 | Pass。必須文書、ledger 整合、判定語の分離、cost 数値を確認 |
| coverage matrix validator | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | Windows 11 Git Bash/MSYS2, Node v26.12.1 | 0 | Pass。`canonical=90 local=71 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30` |
| Rust formatting drift | `mise run fmt` | Windows 11 Git Bash/MSYS2 | 0 | Pass。`cargo fmt --all -- --check`。コード変更はないが軽量確認として実行 |
| pre-commit hygiene | `mise exec -- prek run --all-files` | Windows 11 Git Bash/MSYS2 | 0 | Pass。trim trailing whitespace、fix end of files、mixed line ending、UTF-8 BOM、YAML、TOML、private key、biome、workflow checks |
| whitespace/error check | `git diff --check` | Windows 11 Git Bash/MSYS2 | 0 | Pass。whitespace error なし |
| Markdown 構成確認 | 追加した spec/design/test-spec/evidence の相互リンク、表構造、Required/Deferred/NotRun/Unsupported/Accepted residual の用語を手動確認 | Windows 11 Git Bash/MSYS2 | 0 | Pass。`validate-closeout.mjs` による機械検査と併用 |

##  validator の補足

`validate-closeout.mjs` は close 可否の正しさを証明するものではない。次の fail-closed 衛生条件を検査する。

1. spec/design/test-spec、照合表、MP4/AVI assessment、cost assessment、closeout judgment、ledger、verification が存在する。
2. `ledger.close_ready` が `false` で、blocking AC が `AC7`/`AC9`/`AC13` と一致する。
3. MP4/AVI core Property の `local proof Pass / Property overall NotRun` を評価対象に含む。
4. formal Deferred、Accepted residual、Required NotRun を混同していない。
5. cost 集計で 71 proof、30 group、1595.759 s、3526920 KiB、単一 assurance-pack 実測なしを保持する。
6. 追加計測案が proof 再実行ではなく cost evidence 補完である。

## 実行境界

- proof harness、proptest、deterministic regression、Kani/CBMC は再実行していない。
- `coverage-closeout-inputs.json` は既存 coverage matrix の派生集計であり、新しい proof verdict ではない。
- 旧 whole-call proof の timeout/RSS を再計測していない。
- controlled assurance-pack lane、Property aggregate、mutation scenario cost、merge 後 CI/Daily は未実施である。

### NotRun / NotApplicable

| 項目 | 判定 | 理由と後続 |
| --- | --- | --- |
| `mise run check al-media` / `mise run test al-media` / Kani proof / proptest | NotRun | production code と proof harness を変更していない。既存 coverage matrix の verdict を分析するだけのため |
| Feature Matrix、`*-full`、3OS 横断、長時間回帰 | NotApplicable | docs/evidence-only slice。POLICIES.md の比例原則により日常必須検証に含めない |
| controlled assurance-pack lane の新規計測 | NotRun | タスクが実測の再実行を禁止。後続 slice 案として cost matrix completion に記録 |
| legacy whole-call proof の再計測 | NotRun | 完了時間は timeout では得られず、本タスクは実測しない。厳密な定量比較が必要な場合だけ代表 3 件の instrumented measurement を提案 |
| GitHub Issue の状態変更 | NotApplicable | Issue close は行わない。close 判定材料のみ残す |
| merge 後の main SHA に対する必須 CI/Daily | NotRun | ローカルで代替できない統合検証。Coordinator が merge 後 SHA で確認する |

## 判定語の確認

- `Pass`: 実行が完了して成功した verdict。
- `NotRun`: 実行されていない verdict。Required evidence が NotRun なら close blocker。
- `Deferred`: whole-call/end-to-end symbolic proof 等を意図的に後送りする要求状態。失敗や NotRun と同義ではない。
- `Unsupported`: 対応不能または環境非対応。現行 canonical local proof には Unsupported verdict がない。
- `Accepted residual`: MP4 f32 NaN sign/payload/quiet bit のように契約上保証しない残留。close blocker ではないが台帳に残す。

## 最終検証時点の基底

- worktree HEAD: `a71ee2df1ac21ffdeafe8f0c5f2b57a3b1d127f4`
- `origin/main`: `a71ee2df1ac21ffdeafe8f0c5f2b57a3b1d127f4`
- branch: `docs/274-closeout-evaluation`

## 結果

ローカル軽量検証は Pass。Issue #274 の closeout 判定は **close 不可** であり、blocking AC は AC7、AC9、AC13 である。
