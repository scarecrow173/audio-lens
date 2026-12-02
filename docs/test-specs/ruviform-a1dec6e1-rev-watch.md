---
id: "TSPEC-95de8a8613cf6cabb6"
type: "test-spec"
status: "approved"
title: "Ruviform a1dec6e1 追従検証仕様"
created: "2026-12-02"
updated: "2026-12-02"
owners: []
relations:
  verifies:
    - "docs/specs/ruviform-a1dec6e1-rev-watch.md"
    - "docs/designs/ruviform-a1dec6e1-rev-watch.md"
  related:
    - "docs/test-specs/ruviform-8c1db4a3-rev-watch.md"
---

# Ruviform `a1dec6e1` 追従検証仕様

[追従仕様](../specs/ruviform-a1dec6e1-rev-watch.md)の ID に対応する Windows x86_64 headless の検証を示す。記載のコマンドはリポジトリルートで実行する。

| ID | 入口 | 判定 |
| --- | --- | --- |
| PIN | `mise exec -- cargo fetch --locked`、`mise run check-ruviform-lock`、`mise run check-ruviform-rev`、`mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | exit 0。25 packages の SHA と vendor `REV` が候補と一致し、lock の変更が source fragment のみに限られる。 |
| DIFF | 固定 SHA 間の `git log` / `git diff`、GitHub compare、AudioLens の参照確認 | 10 commits、61 files。Plugin observability、GPUI real-window focus seed、Device/probe、test oracle、docs/evidence の区別と消費側境界を記録する。 |
| AL | `mise run fmt`、`mise run check <package>`、`mise run test <package>`（`al-media`、`al-analysis`、`al-service`、`al-cli`、`al-gui`）、`mise run test-formal` | exit 0。media ingest、f64・長尺・欠測・PTS、Dataset/Job と CLI の既存 oracle。formal は WAV/MP4/AVI の property test であり Kani 証明ではない。 |
| UI | `mise run check-cli-headless`、`mise run lint al-gui`、`mise run check-ui` / `test-ui`、`mise run check-ui-gpui` / `lint-ui-gpui` / `test-ui-gpui` / `build-ui-gpui` | exit 0。CLI は GUI 依存を持たず、TypeScript・GPUI parity テストが通り、`gpui` の `al-desktop` がリンクする。 |
| OBS | `mise run test al-cli --test obs_noninterference` | exit 0。logging 設定の違いで解析値および CLI / Export の射影が変わらない。 |
| DRIFT | `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` | 固定候補と upstream main を比較し、進行があれば SHA と範囲を記録する。候補を未検証の最新 main へ昇格しない。 |
| EVID | `mise exec -- prek run --all-files` | exit 0。対象 SHA・環境・結果と復帰手順を記録する。 |

補助の `gpui-real` blocked-probe は、実 Window を開かずに全 case を `NotRun` と記録することを確認する。headless での実行を実 Window Pass へ昇格しない。

観測値は[実行記録](../../evidence/al127/a1dec6e1-verification.md)を参照。実 Window、OS API/実 ABI、他 OS、cross-consumer の結果を headless 成功から推定しない。
