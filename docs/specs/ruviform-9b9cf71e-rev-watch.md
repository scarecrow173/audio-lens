---
id: "SPEC-9b9cf71e127revwatch01"
type: "spec"
status: "approved"
title: "Ruviform 9b9cf71e 追従仕様"
created: "2026-12-05"
updated: "2026-12-05"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/specs/ruviform-b50dd296-rev-watch.md"
---

# Ruviform `9b9cf71e` 追従仕様

## 対象

- 継続追従: [AudioLens #127](https://github.com/scarecrow173/audio-lens/issues/127)。この slice では Issue を閉じない。
- AudioLens base: `5c05516488fe82b2b0d28ddf61dd615678e05ddf`。pin 更新 commit は `40fdac885587c821b01d79f8bfca9ddacda3b55d`。
- Ruviform: `b50dd296acee936bb218fd7c4a3e4c708f4da951` → `9b9cf71e6d848247399491ded86372d17445727c`。
- 候補は作業開始時の `git ls-remote` で再解決した upstream main と一致する。検証中に upstream main が進んだ場合でも、未検証の drift を採用候補へ昇格しない。

## 採否条件

| ID | 要求 |
| --- | --- |
| PIN | Ruviform の全 lock source と UI vendor の `REV` が候補 SHA に一致する。manifest に固定 `rev` を追加せず、無関係な lock 差分を含めない。 |
| DIFF | 上流の全コミットを分類し、本番コード・直接利用・推移依存・試験のみの差分を区別する。 |
| AL | Windows headless の整形、対象 crate の check/test、AudioLens の独立 oracle と property suite が通る。 |
| UI | TypeScript の照合・型検査・テスト、GPUI の headless parity と `al-desktop` の Native Build/Link が通る。CLI の依存木に GUI/GPU/WebView framework が入らない。 |
| OBS | AudioLens の `obs_noninterference` oracle が通る。 |
| DRIFT | 固定候補と検証中の upstream main drift を区別して記録し、drift を理由に検証済み候補を最新 main へ昇格しない。 |
| EVID | 実行結果、NotRun、原因分類と復帰手順を記録し、prek が通る。 |

すべてを満たした場合に限り、この slice の候補を採用する。採用できない場合は lock と vendor を旧 SHA `b50dd296acee936bb218fd7c4a3e4c708f4da951` へ戻し、PR を作成しない。Windows GUI-L2、EXT-L3、macOS/Linux、exact upstream CI/consumer-verify、cross-consumer tuple はこの slice の判定に含めず、未実行結果を Pass にしない。最終製品受入の要求は [POLICIES.md](../../POLICIES.md) に従う。

[設計](../designs/ruviform-9b9cf71e-rev-watch.md)・[検証仕様](../test-specs/ruviform-9b9cf71e-rev-watch.md)・[実行記録](../../evidence/al127/9b9cf71e-verification.md)
