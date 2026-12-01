---
id: "TSPEC-9e72598750d4d4ac9742"
type: "test-spec"
status: "approved"
title: "Ruviform 8c1db4a3 追従検証仕様"
created: "2026-12-02"
updated: "2026-12-02"
owners: []
relations:
  verifies:
    - "docs/specs/ruviform-8c1db4a3-rev-watch.md"
    - "docs/designs/ruviform-8c1db4a3-rev-watch.md"
  related:
    - "docs/test-specs/ruviform-4ad7e1e1-rev-watch.md"
---

# Ruviform `8c1db4a3` 追従検証仕様

[追従仕様](../specs/ruviform-8c1db4a3-rev-watch.md)の ID に対応する Windows x86_64 headless の検証を示す。記載のコマンドはリポジトリルートで実行する。

| ID | 入口 | 判定 |
| --- | --- | --- |
| PIN | `mise exec -- cargo fetch --locked`、`mise run check-ruviform-lock`、`mise run check-ruviform-rev`、`mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | exit 0。25 packages の SHA と vendor `REV` が候補と一致し、lock の変更が source fragment のみに限られる。 |
| DIFF | 固定 SHA 間の `git log` / `git diff` と AudioLens の参照確認 | 8 commits、138 files。Plugin と GPUI の本番変更、Device 診断・CI、テスト・文書の区別と、消費側の境界を記録する。 |
| AL | `mise run fmt`、`mise run check <package>`、`mise run test <package>`（`al-media`、`al-analysis`、`al-service`、`al-cli`、`al-gui`）、`mise run test-formal` | exit 0。media ingest、f64・長尺・欠測・PTS、Dataset/Job と CLI の既存 oracle。formal は WAV/MP4/AVI の property test であり Kani 証明ではない。 |
| UI | `mise run check-cli-headless`、`mise run lint al-gui`、`mise run check-ui` / `test-ui`、`mise run check-ui-gpui` / `lint-ui-gpui` / `test-ui-gpui` / `build-ui-gpui` | exit 0。CLI は GUI 依存を持たず、TypeScript・GPUI parity テストが通り、`gpui` の `al-desktop` がリンクする。 |
| OBS | `mise run test al-cli --test obs_noninterference` | exit 0。logging 設定の違いで解析値および CLI / Export の射影が変わらない。 |
| EVID | `mise exec -- prek run --all-files` | exit 0。対象 SHA・環境・結果と復帰手順を記録する。 |

補助の `gpui-real` blocked-probe は、実 Window を開かずに全 case を `NotRun` と記録することを確認する。既存の追跡済み証跡を上書きしないよう、正規タスクと同じ引数で出力先のみ `target/` に変更する。

観測値は[実行記録](../../evidence/al127/8c1db4a3-verification.md)を参照。実 Window、OS API/実 ABI、他 OS、cross-consumer の結果を headless 成功から推定しない。
