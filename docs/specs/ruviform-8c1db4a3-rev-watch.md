---
id: "SPEC-66721351392754b0cda4"
type: "spec"
status: "approved"
title: "Ruviform 8c1db4a3 追従仕様"
created: "2026-12-02"
updated: "2026-12-02"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/specs/ruviform-4ad7e1e1-rev-watch.md"
---

# Ruviform `8c1db4a3` 追従仕様

## 対象

- 継続追従: [AudioLens #127](https://github.com/scarecrow173/audio-lens/issues/127)。この slice では Issue を閉じない。
- AudioLens base: `8028f7e45fef6dbd72fe34d3408203888439e767`。
- Ruviform: `4ad7e1e1bbadbac4c018fdd01689bf765eb5b491` → `8c1db4a30af5190730aa67efac5379e19ffd167b`。

## 採否条件

| ID | 要求 |
| --- | --- |
| PIN | Ruviform の全 lock source と UI vendor の `REV` が候補 SHA に一致する。manifest に固定 `rev` を追加せず、無関係な lock 差分を含めない。 |
| DIFF | 上流の全コミットを分類し、本番コード・直接利用・推移依存・試験のみの差分を区別する。 |
| AL | Windows headless の整形、対象 crate の check/test、AudioLens の独立 oracle と property suite が通る。 |
| UI | TypeScript の照合・型検査・テスト、GPUI の headless parity と `al-desktop` の Native Build/Link が通る。 |
| OBS | AudioLens の `obs_noninterference` oracle が通る。 |
| EVID | 実行結果、NotRun、原因分類と復帰手順を記録し、prek が通る。 |

すべてを満たした場合に限り、この slice の候補を採用する。採用できない場合は lock と vendor を旧 SHA に戻し、PR を作成しない。Windows GUI-L2、EXT-L3、macOS/Linux と exact upstream CI/consumer-verify はこの slice の判定に含めず、未実行結果を Pass にしない。最終製品受入の要求は [POLICIES.md](../../POLICIES.md) に従う。

[設計](../designs/ruviform-8c1db4a3-rev-watch.md)・[検証仕様](../test-specs/ruviform-8c1db4a3-rev-watch.md)・[実行記録](../../evidence/al127/8c1db4a3-verification.md)
