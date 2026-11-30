---
id: "SPEC-BQ4aFyd0Pc8kV2nM6wLe"
type: "spec"
status: "approved"
title: "Ruviform ffc2aecb pin の追従評価"
created: "2026-12-01"
updated: "2026-12-01"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  changes:
    added:
      - type: "file"
        path: "docs/specs/ruviform-ffc2aecb-rev-watch.md"
      - type: "file"
        path: "docs/designs/ruviform-ffc2aecb-rev-watch.md"
      - type: "file"
        path: "docs/test-specs/ruviform-ffc2aecb-rev-watch.md"
      - type: "file"
        path: "evidence/al127/ffc2aecb-verification.md"
    modified:
      - type: "file"
        path: "Cargo.lock"
      - type: "file"
        path: "docs/evidence/ruviform-verification.md"
  related:
    - "docs/specs/ruviform-f4d1334e-rev-watch.md"
  derives-from:
    - "docs/specs/ruviform-lockfile-source-of-truth.md"
---

# Ruviform `ffc2aecb` pin の追従評価

[AL#127](https://github.com/scarecrow173/audio-lens/issues/127) の継続追従として、
Ruviform を `f4d1334ef22af7b9781b27166c763512e8b1f44c` から
`ffc2aecb03355c5eaecc90373d5441e33a27ee17` へ更新する。AudioLens の既存の
解析・CLI・GUI の振る舞いを維持し、採否を検証した組合せとともに記録する。

## 受入条件

| 要件 | 判定条件 |
| --- | --- |
| PIN | すべての Ruviform Git 依存の resolved SHA と UI vendor の `REV` が固定候補に一致する。manifest に pin を追加せず、無関係な依存を更新しない。 |
| DIFF | upstream の差分を直接利用、推移依存としてのコンパイル、非利用領域に分ける。`c3f1eee2..ffc2aecb` が文書・証拠のみかを Git object で確認する。 |
| AL | メディアの decode・PTS、f64・長尺・欠測・Validity、Dataset/Job と CLI の既存 oracle、および WAV/MP4/AVI property suite が退行しない。 |
| OBS | AL の OBS noninterference oracle を個別に実行し、candidate SHA と AL commit に結び付ける。 |
| UI | CLI に GUI/GPU/WebView 依存が混入しない。UI の型・scenario と GPUI の headless parity、`al-desktop` の Native Build/Link、および実ウィンドウの成功を主張しない blocked-probe を確認する。 |
| EVIDENCE | ローカル実測と exact upstream CI の観測有無を分け、採否・復帰条件・未検証の範囲を記録する。 |

## 対象外

Plugin/Device/State Capture/Parameter Snapshot の新規利用は行わない。Windows GUI-L2・EXT-L3、
macOS/Linux OS-L1、三リポジトリ共通 tuple と独立 consumer-verify は別の受入とする。
この更新だけでは常設 Issue の受入を完了しない。

[設計](../designs/ruviform-ffc2aecb-rev-watch.md) ·
[検証仕様](../test-specs/ruviform-ffc2aecb-rev-watch.md) ·
[実行記録](../../evidence/al127/ffc2aecb-verification.md)
