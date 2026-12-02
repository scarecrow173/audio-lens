---
id: "DESIGN-829e6705fb3b23c08d"
type: "design"
status: "approved"
title: "Ruviform a1dec6e1 追従設計"
created: "2026-12-02"
updated: "2026-12-02"
owners: []
relations:
  implements:
    - "docs/specs/ruviform-a1dec6e1-rev-watch.md"
  related:
    - "docs/designs/ruviform-8c1db4a3-rev-watch.md"
---

# Ruviform `a1dec6e1` 追従設計

AudioLens の `Cargo.lock` を Ruviform `8c1db4a3` から `a1dec6e1` に更新する。AudioLens の API、ViewSpec、Cargo feature、解析アルゴリズムは変えない。対象と採否条件は[仕様](../specs/ruviform-a1dec6e1-rev-watch.md)に定義する。

## 依存の境界

- **Rust と TypeScript:** 正本は `Cargo.lock` の resolved SHA。`node tools/update-ruviform-rev.mjs <sha>` で共通 Git source を更新し、`mise run sync-ui-deps` で UI vendor を再生成する。vendor は追跡しない。上流 `ui/` のソース差分はないが、`REV` と lock の一致は必要である。
- **GPUI:** AudioLens の `al-desktop` は `ruviform-ui-gpui` を直接利用する。今回の上流差分は `real_window.rs` で、real scenario session の開始時に OS focus state を seed する修正である。headless fake / parity 経路と interactive real Window 経路は分け、前者は既存 test lane、後者は blocked-probe の fail-closed 形状と将来の GUI-L2 で扱う。
- **Plugin:** `ruviform-plugin-host` に endpoint process outcome の provenance、`ruviform-audio-plugin-bridge` に bounded report channel と overflow counter が追加された。既存の `PluginEndpoint::process` は provenance を落とした legacy result を返し、`Err(HostError)` 経路と失敗時出力 silence の意味は維持される。AudioLens はこれらの API を直接利用せず、`ruviform-audio-test` 経由の推移依存として compile 非回帰を確認する。
- **PCM oracle:** AudioLens が直接利用する `ruviform-audio-test` の面は `al-analysis/tests/rf628_oracle.rs` の deterministic PCM fixture / oracle (`PcmFixture`、`PcmScenario`、`pcm_reference_block`) に限られる。上流の plugin runtime / test oracle 変更は、この直接利用面の契約変更ではない。
- **Device / driver / probe:** `ruviform-audio-device` は AudioLens lock 外である。仮想 audio driver、WMI/WASAPI probe、os endpoint probe は AudioLens の解析経路に含まれない。upstream の `proptest` 追加は device crate の dev/test 側であり、AudioLens lock へ新規外部依存として流入しない。
- **Unsupported 定義:** positive capture overflow を正式に Unsupported として再定義する変更は文書・語彙の整理であり、AudioLens の解析 API や lock 内 runtime の direct contract を変えない。

[検証仕様](../test-specs/ruviform-a1dec6e1-rev-watch.md)に各境界の検証方法を、[実行記録](../../evidence/al127/a1dec6e1-verification.md)にコミット単位の分類と採否を記す。
