---
id: "DESIGN-ba0b25d4699a32d5f03b"
type: "design"
status: "approved"
title: "Ruviform 8c1db4a3 追従設計"
created: "2026-12-02"
updated: "2026-12-02"
owners: []
relations:
  implements:
    - "docs/specs/ruviform-8c1db4a3-rev-watch.md"
  related:
    - "docs/designs/ruviform-4ad7e1e1-rev-watch.md"
---

# Ruviform `8c1db4a3` 追従設計

AudioLens の `Cargo.lock` を Ruviform `4ad7e1e1` から `8c1db4a3` に更新する。AudioLens の API、ViewSpec、Cargo feature、解析アルゴリズムは変えない。対象と採否条件は[仕様](../specs/ruviform-8c1db4a3-rev-watch.md)に定義する。

## 依存の境界

- **Rust と TypeScript:** 正本は `Cargo.lock` の resolved SHA。`cargo update -p ruviform-audio-analysis --precise <sha>` で共通 Git source を更新し、`mise run sync-ui-deps` で UI vendor を再生成する。vendor は追跡しない。今回、上流 `ui/` のソース差分はないが、`REV` と lock の一致は必要である。
- **GPUI:** AudioLens の `al-desktop` は `GpuiDriver` と `ViewMount` を使用する。現在の ViewSpec は `ComponentSpec::Input` を生成しないが、上流の Input 実装は既存の描画・パッチ適用・キーボード処理と同じ実装に入る。未使用の新機能と、既存機能に対する回帰リスクを分け、`gpui-test` の parity と `gpui` の Native Build/Link で確認する。実 Window 上の入力・描画は別判定とする。
- **Plugin:** `ruviform-plugin-core`、`ruviform-plugin-host`、`ruviform-audio-plugin-bridge` は `al-analysis` の dev-dependency `ruviform-audio-test` 経由で解決される。本番 Plugin Host/ABI は AudioLens の提供機能ではなく、CLAP/VST3 adapter と export は lock の外にある。分析テストでは推移依存のコンパイルと独立 PCM oracle を検証する。これは Plugin lifecycle の実行試験ではない。
- **Audio/MIDI device:** 上流の仮想 driver、WMI/WASAPI probe と MIDI 比較は AudioLens が実行する解析経路に含まれない。`ruviform-audio-test` の変更は `tests/os_endpoint.rs` であり、AudioLens が利用する PCM fixture/oracle の実装変更ではない。

[検証仕様](../test-specs/ruviform-8c1db4a3-rev-watch.md)に各境界の検証方法を、[実行記録](../../evidence/al127/8c1db4a3-verification.md)にコミット単位の分類を記す。
