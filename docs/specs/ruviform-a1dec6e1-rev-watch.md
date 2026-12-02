---
id: "SPEC-8ebead25b4a9b4cd70"
type: "spec"
status: "approved"
title: "Ruviform a1dec6e1 追従仕様"
created: "2026-12-02"
updated: "2026-12-02"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/specs/ruviform-8c1db4a3-rev-watch.md"
---

# Ruviform `a1dec6e1` 追従仕様

## 対象

- 継続追従: [AudioLens #127](https://github.com/scarecrow173/audio-lens/issues/127)。この slice では Issue を閉じない。
- AudioLens 検証 commit: `90bd08efcf5b7bb9938370399fcca4e12b08897e`。この commit は pin 更新に最新 `origin/main` `80f96386a178b618afaed8038bc46f9608b94cc7` を取り込んだ merge commit である。
- Ruviform: `8c1db4a30af5190730aa67efac5379e19ffd167b` → `a1dec6e1bcc9a30afa3c9137d803f598b9cf41db`。
- 検証中の upstream main は `629e26a3c18491f22c73436af7cc67bf896b2c79` へ進行した。本 slice では固定候補 `a1dec6e1` を維持し、`629e26a3` への追従は後続 slice とする。

## 採否条件

| ID | 要求 |
| --- | --- |
| PIN | Ruviform の全 lock source と UI vendor の `REV` が候補 SHA に一致する。manifest に固定 `rev` を追加せず、無関係な lock 差分を含めない。 |
| DIFF | 上流の全コミットを分類し、本番コード・直接利用・推移依存・試験のみの差分を区別する。 |
| AL | Windows headless の整形、対象 crate の check/test、AudioLens の独立 oracle と property suite が通る。 |
| UI | TypeScript の照合・型検査・テスト、GPUI の headless parity と `al-desktop` の Native Build/Link が通る。 |
| OBS | AudioLens の `obs_noninterference` oracle が通る。 |
| DRIFT | 固定候補と検証中の upstream main drift を区別して記録し、drift を理由に検証済み候補を最新 main へ昇格しない。 |
| EVID | 実行結果、NotRun、原因分類と復帰手順を記録し、prek が通る。 |

すべてを満たした場合に限り、この slice の候補を採用する。採用できない場合は lock と vendor を旧 SHA に戻し、PR を作成しない。Windows GUI-L2、EXT-L3、macOS/Linux、exact upstream CI/consumer-verify、cross-consumer tuple はこの slice の判定に含めず、未実行結果を Pass にしない。最終製品受入の要求は [POLICIES.md](../../POLICIES.md) に従う。

[設計](../designs/ruviform-a1dec6e1-rev-watch.md)・[検証仕様](../test-specs/ruviform-a1dec6e1-rev-watch.md)・[実行記録](../../evidence/al127/a1dec6e1-verification.md)
