---
id: "DESIGN-P7w4JrB8sNd2UeA0kx6V"
type: "design"
status: "approved"
title: "Ruviform ffc2aecb pin の更新と復帰"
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
    - "docs/specs/ruviform-ffc2aecb-rev-watch.md"
  depends-on:
    - "docs/specs/ruviform-ffc2aecb-rev-watch.md"
  related:
    - "docs/designs/ruviform-f4d1334e-rev-watch.md"
---

# Ruviform `ffc2aecb` pin の更新と復帰

## pin の正本

Cargo manifest は取得先 URL だけを指定し、resolved SHA は `Cargo.lock` を正本とする。
`node tools/update-ruviform-rev.mjs <40hex>` で共有 Git source を更新し、
`mise run sync-ui-deps` でその SHA から UI vendor を再生成する。vendor は追跡しない。
locked fetch、単一 SHA 検査、vendor 存在必須の `REV` 照合を行う。候補と upstream main の
観測 SHA が異なる場合は候補を自動で変更しない。

## Consumer の境界

メディア ingest は Ruviform の media/audio API を直接利用し、分析テストは決定的 PCM fixture
を入力として使う。解析結果の期待値は AL の oracle が決める。候補差分はこれらの直接利用先に
実装変更を含まないため、既存の期待値や API 呼出しは変更しない。

Plugin core・host・bridge は分析テストの dev-dependency 経由で解決される。これらの
コンパイルは確認するが、AL が state capture や parameter snapshot を利用する証拠にはしない。
CLAP/VST3 adapter、plugin runner、実 Device/driver は現在の AL 依存木の検証対象に含めない。

## 採否と復帰

候補起因の再現可能なコンパイル不適合、独立 oracle の退行、または解消できない lock/vendor
不整合があれば採用を止める。基準 SHA で再現する環境要因や既存不具合は候補起因と区別する。
候補を撤回する場合は更新 helper に直前の `f4d1334ef22af7b9781b27166c763512e8b1f44c`
を渡し、vendor の再同期、単一 SHA 検査、`REV` 検査、vendor 存在必須の照合を再実行する。
復帰時は退行を検出した lane も再実行し、結果を記録する。上流の契約不良を AL の恒久的な
回避策で隠さない。
