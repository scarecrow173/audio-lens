---
id: "SPEC-8ed7cd7d127revwatch01"
type: "spec"
status: "approved"
title: "Ruviform 8ed7cd7d 追従仕様"
created: "2026-12-05"
updated: "2026-12-05"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/specs/ruviform-cdabcbfd-rev-watch.md"
---

# Ruviform `8ed7cd7d` 追従仕様

## 対象

- 継続追従: [AudioLens #127](https://github.com/scarecrow173/audio-lens/issues/127)。この slice では Issue を閉じない。
- AudioLens base: `c72f9e22517b6a03750a6ddb35826451c781a0f4`。pin 更新 commit は `28f54bacff34df9bd99c399cedd7d9f367354e9f`。
- Ruviform: `cdabcbfd6316a840172f82b4421d6f1b91cea7b9` → `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677`。
- 候補は作業開始時の `git ls-remote` で再解決した upstream main と一致する。検証中に upstream main が進んだ場合でも、未検証の drift を採用候補へ昇格しない。

## 採否条件

| ID | 要求 |
| --- | --- |
| PIN | Ruviform の全 lock source と UI vendor の `REV` が候補 SHA に一致する。manifest に固定 `rev` を追加せず、無関係な lock 差分を含めない。 |
| DIFF | 上流の全コミットを分類し、本番コード・直接利用・推移依存・試験のみの差分を区別する。rf#1171 系の PCM oracle 接続、no-position input provenance 固定、rf#1186 positive xrun Unsupported 分類が additive/test-only または AudioLens 依存木外かを確認する。 |
| AL | Windows headless の整形、対象 crate の check/test、AudioLens の独立 oracle と property suite が通る。 |
| UI | TypeScript の照合・型検査・テスト、GPUI の headless parity と `al-desktop` の Native Build/Link が通る。CLI の依存木に GUI/GPU/WebView framework が入らない。 |
| OBS | AudioLens の `obs_noninterference` oracle が通る。 |
| DRIFT | 固定候補と検証中の upstream main drift を区別して記録し、drift を理由に検証済み候補を最新 main へ昇格しない。 |
| EVID | 実行結果、NotRun、原因分類と復帰手順を記録し、prek が通る。 |

すべてを満たした場合に限り、この slice の候補を採用する。採用できない場合は lock と vendor を旧 SHA `cdabcbfd6316a840172f82b4421d6f1b91cea7b9` へ戻し、PR を作成しない。Windows GUI-L2、EXT-L3、macOS/Linux、exact upstream consumer-verify、cross-consumer tuple はこの slice の判定に含めず、未実行結果を Pass にしない。最終製品受入の要求は [POLICIES.md](../../POLICIES.md) に従う。

[設計](../designs/ruviform-8ed7cd7d-rev-watch.md)・[検証仕様](../test-specs/ruviform-8ed7cd7d-rev-watch.md)・[実行記録](../../evidence/al127/8ed7cd7d-verification.md)
