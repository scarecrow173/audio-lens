---
id: "TSPEC-L6mQ3vN9aRe2Pj0ywX7K"
type: "test-spec"
status: "approved"
title: "Ruviform ffc2aecb pin の Consumer 回帰検証仕様"
created: "2026-12-01"
updated: "2026-12-01"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  implements:
    - "docs/specs/ruviform-ffc2aecb-rev-watch.md"
  related:
    - "docs/test-specs/ruviform-f4d1334e-rev-watch.md"
  derives-from:
    - "docs/specs/ruviform-ffc2aecb-rev-watch.md"
  verifies:
    - "docs/specs/ruviform-ffc2aecb-rev-watch.md"
    - "docs/designs/ruviform-ffc2aecb-rev-watch.md"
---

# Ruviform `ffc2aecb` pin の Consumer 回帰検証仕様

## 目的

pin 更新で既存機能が退行していないかを、Windows の headless 環境で AL の公開動作と
既存 oracle から判定する。上流の自己検証で AL の期待値を置き換えない。

## 規則と例

| 対象 | 規則と観測例 |
| --- | --- |
| 依存と vendor | すべての Ruviform source が候補 SHA を指し、locked fetch が成立する。異なる `REV` や vendor 不在は vendor 必須照合の成功条件を満たさない。 |
| 精度と ingest | WAV/MP4/AVI の decode、PTS と provenance を守る。rf628 fixture に対し AL の f64、長尺、NaN/欠測、Validity の期待値を維持する。 |
| Job と CLI | Dataset/Job、resume/cancel、CLI と export の既存契約を保つ。CLI の依存木に GUI/GPU/WebView framework を含めない。 |
| OBS | ログ状態を切り替えても解析値と CLI/export の公開結果が変わらない。実行は package test と別の lane で特定する。 |
| UI と GPUI | 型・scenario・Fake/GPUI semantic parity と `al-desktop` の Native Build/Link を分けて確かめる。blocked-probe では全 case が `NotRun` / `environment_blocked` となり、環境種別を `real-window` と記録しない。 |
| 形式的検証 | AL の WAV と MP4/AVI property suites の期待値を維持する。Kani や上流の証明結果とは区別する。 |

## 証拠の適用範囲

コマンド、終了コード、件数と候補 tuple は[実行記録](../../evidence/al127/ffc2aecb-verification.md)
を参照する。headless の成功は実ウィンドウ・画素・実 OS 入力の成功ではない。また、
Windows ローカルの結果から macOS/Linux、実 Plugin/Device、Synvelis の結果は判定しない。
