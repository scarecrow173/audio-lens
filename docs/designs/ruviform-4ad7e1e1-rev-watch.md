---
id: "DESIGN-C8tQ5nH2rV6bW3kF9zLe"
type: "design"
status: "approved"
title: "Ruviform 4ad7e1e1 pin の更新と復帰"
created: "2026-12-01"
updated: "2026-12-01"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  changes:
    modified:
      - type: "file"
        path: "Cargo.lock"
  implements:
    - "docs/specs/ruviform-4ad7e1e1-rev-watch.md"
  depends-on:
    - "docs/specs/ruviform-4ad7e1e1-rev-watch.md"
  related:
    - "docs/designs/ruviform-ffc2aecb-rev-watch.md"
---

# Ruviform `4ad7e1e1` pin の更新と復帰

## 依存の固定箇所

manifest には取得先だけを指定し、解決 SHA は `Cargo.lock` に保持する。
`node tools/update-ruviform-rev.mjs <40hex>` で更新し、`mise run sync-ui-deps` で
同じ SHA から gitignore 済みの UI vendor を再生成する。manifest と docs index は
変更せず、vendor はコミットしない。

## 依存木と API の境界

`ffc2aecb..4ad7e1e1` は、上流の CLAP/VST3 テスト用 cdylib に RFDP 状態復元で
パラメータを削除・再追加する fixture を追加する。fixture の discovery 期待件数と
`test-l1-real-plugin` は変わるが、本番 adapter、wire、共有メモリに変更はない。

AL は media/audio 入力 API と deterministic PCM fixture を直接利用する。
`ruviform-plugin-core`、`ruviform-plugin-host`、`ruviform-audio-plugin-bridge` は
`al-analysis` の dev-dependency である `ruviform-audio-test` の推移依存である。
差分対象の CLAP/VST3 テスト crate は `Cargo.lock` に含まれない。
そのため AL の呼び出しや oracle は変更せず、既存の依存解決・コンパイル・動作を検証する。
fixture の動的再列挙を AL の機能として採用する変更ではない。

## 採否と復帰

pin 不一致や必須 oracle の異常があれば採用を保留し、環境・base・候補差分を切り分ける。
候補起因の回帰が確定した場合は、同じ updater に変更前の
`ffc2aecb03355c5eaecc90373d5441e33a27ee17` を渡す。vendor を再同期し、
lock、rev、`--require-vendor` の各 guard と失敗した lane を再確認する。
上流が責務を持つ問題を AL の恒久回避策で隠さない。
