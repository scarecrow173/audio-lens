---
id: "SPEC-J2qM7eL4sN9xR5fV8kPt"
type: "spec"
status: "approved"
title: "Ruviform 4ad7e1e1 pin の追従評価"
created: "2026-12-01"
updated: "2026-12-01"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  changes:
    added:
      - type: "file"
        path: "docs/specs/ruviform-4ad7e1e1-rev-watch.md"
      - type: "file"
        path: "docs/designs/ruviform-4ad7e1e1-rev-watch.md"
      - type: "file"
        path: "docs/test-specs/ruviform-4ad7e1e1-rev-watch.md"
      - type: "file"
        path: "evidence/al127/4ad7e1e1-verification.md"
    modified:
      - type: "file"
        path: "Cargo.lock"
      - type: "file"
        path: "docs/evidence/ruviform-verification.md"
  related:
    - "docs/specs/ruviform-ffc2aecb-rev-watch.md"
  derives-from:
    - "docs/specs/ruviform-lockfile-source-of-truth.md"
---

# Ruviform `4ad7e1e1` pin の追従評価

[AL#127](https://github.com/scarecrow173/audio-lens/issues/127) の部分対応として、固定候補
`4ad7e1e1bbadbac4c018fdd01689bf765eb5b491` の Windows headless 互換性を判定する。
上流 main が進んでも候補は自動で変更しない。観測時刻と main SHA を候補 SHA と別に記録する。

| 要件 ID | 受入条件 |
| --- | --- |
| PIN | `Cargo.lock` の全 Ruviform package と UI vendor `REV` が候補に一致する。manifest を変更せず、無関係な依存を更新しない。 |
| DIFF | 変更ファイルを AL の依存木と照合し、直接利用・推移コンパイル・依存木外の範囲を分ける。RFDP fixture や Plugin/Device API の新規利用は含めない。 |
| AL | AL の独立 oracle でメディア入力、PTS、f64、長尺、gap/NaN/Validity、Job/Dataset、CLI・Export の回帰を確認する。 |
| OBS | OBS 有効化の有無による AL の解析・CLI・Export の非干渉を候補の実行 commit に結び付ける。 |
| UI | CLI の GUI 非依存性、headless UI/GPUI、`al-desktop` の Native Build/Link、実 window 不成立時の fail-closed を確認する。 |
| EVID | 候補 tuple、実行結果、上流 exact CI の観測範囲、採否と復帰条件を記録する。 |

Windows 実 GUI、外部 API・実機、macOS/Linux OS-L1、3OS 統合 CI、Synvelis との
cross-consumer 判定は別の受入とする。AL のローカル検証や上流の fixture 単体結果で代用しない。
コマンドと判定方法は[検証仕様](../test-specs/ruviform-4ad7e1e1-rev-watch.md)を参照。
