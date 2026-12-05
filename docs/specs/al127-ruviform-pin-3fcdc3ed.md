---
id: "SPEC-al127-3fcdc3ed-pin01"
type: "spec"
status: "approved"
title: "Ruviform 3fcdc3ed pin 追従仕様"
created: "2026-12-06"
updated: "2026-12-06"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/specs/ruviform-8ed7cd7d-rev-watch.md"
---

# Ruviform `3fcdc3ed` pin 追従仕様

## 対象

- 継続追従: [AudioLens #127](https://github.com/scarecrow173/audio-lens/issues/127)。この slice では Issue を閉じない。
- AudioLens base: `9fcde51f98f463e61c2fc340f2ae9479aa1ce502`。
- Ruviform pin: `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677` から `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d` へ更新する。
- 候補 SHA は固定する。upstream main が進んだ場合は post-target drift として記録し、検証済み候補を未検証の最新 main へ昇格しない。
- rollback target: `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677`。

## 採否条件

| ID | 要求 |
| --- | --- |
| PIN | Ruviform の全 lock source と UI vendor の `REV` が候補 SHA に一致する。manifest に固定 `rev` を追加せず、無関係な lock 差分を含めない。 |
| DIFF | `8ed7cd7d..3fcdc3ed` の全 commit と file diff を実測し、crate source、manifest、dependency、UI vendor、docs、driver/harness、CI contract の差分を区別する。 |
| PROV | AudioLens が pinned ruviform checkout から virtual audio driver/harness を provision しないことを確認する。rf#1191 の upstream 変更を AudioLens の consumer provisioning benefit とみなさない。 |
| AL | Windows headless の整形、対象 crate の check/test、rf628 oracle を含む AudioLens の独立 oracle と property suite が通る。 |
| CLI | CLI の依存木に GUI/GPU/WebView framework が入らない。 |
| UI | TypeScript の照合・型検査・テスト、GPUI の headless parity、`al-desktop` の Native Build/Link が通る。blocked-probe は実 Window Pass を主張しない形状を維持する。 |
| OBS | AudioLens の `obs_noninterference` oracle が通る。 |
| DRIFT | 固定候補、作業開始時と終了時の upstream main、AudioLens base/HEAD、`Cargo.lock` resolved SHA を記録する。 |
| EVID | 実行結果、NotRun、InfrastructureFailure、rollback 条件と復帰手順を記録し、prek が通る。docs index は更新しない。 |

すべてを満たした場合に限り、この slice の候補を採用する。採用できない場合は lock と vendor を旧 SHA へ戻し、PR を作成しない。Windows GUI-L2、EXT-L3、macOS/Linux、exact upstream consumer-verify、cross-consumer tuple、merge 後統合 CI はこの slice の判定に含めず、未実行結果を Pass にしない。最終製品受入の要求は [POLICIES.md](../../POLICIES.md) に従う。

[設計](../designs/al127-ruviform-pin-3fcdc3ed.md)・[検証仕様](../test-specs/al127-ruviform-pin-3fcdc3ed.md)・[実行記録](../../evidence/al127/3fcdc3ed-verification.md)
