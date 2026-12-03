## Why

MP4 extraction の任意長合成と WAV f32 NaN の保証境界を確定し、未証明領域を Pass にしないため。Refs #274。tracking Issue は close しない。

## What changed

- MP4 C1/C2/C5 は machine-checked arbitrary-length theorem と production 対応を Required/NotRun と判断した。
- WAV NaN sign/payload/quiet bit は Required/unproven を維持し、MP4 の Accepted residual を転用しない。
- 判断に直接関係する文書を同期し、次の proof slice と lease 候補を evidence に記録した。

## Scope

docs/evidence のみ。両 Property の overall NotRun は変わらないため generated matrix、proof verdict、Sync Commit は未変更。

## Tradeoffs

documented induction と parser oracle は有限 domain の補完証拠であり、任意 prefix の一般ステップを証明しないため overall Pass の根拠には採用しなかった。Lean は候補であり依存追加は未承認。

## Blast Radius

production/test/proof code と MP4/AVI の proof 意味論に変更なし。未対応の作業は theorem/production 対応、WAV NaN 往復と reader/writer 接続、旧 evaluation validator の扱い。docs index は Coordinator が統合時に整備。

## Verification

Windows x64、最新 origin/main `3ee3e308` を最終検証前に確認した。

- `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs`、同 `validate-matrix.mjs`: exit 0 / Pass。108 canonical、89 local、30 Property。Biome 整形後 matrix は base と差分なし。
- Markdown/front matter 必須 keys・code fences・ローカルリンク確認、`git diff --check`: exit 0 / Pass。
- `mise exec -- prek run --all-files`: exit 0 / Pass。詳細は `evidence/al274-assurance-boundary-decision/verification.md`。
- pstack Runtime Verification / Formal Verification、Rust build/test: NotRun。docs/evidence-only のため。独立 swarm/Comment Sicko/cross-model review: NotRun。Dispatch の subagent 禁止を優先。
- ローカル検証＝変更範囲の検証。統合検証は merge 後の対象 main SHA の必須 CI 証拠で確認し、それまでは NotRun。
