---
id: "TSPEC-X6hP3vA8mG2cY5jR7nKu"
type: "test-spec"
status: "approved"
title: "Ruviform 4ad7e1e1 pin の Consumer 回帰検証仕様"
created: "2026-12-01"
updated: "2026-12-01"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  implements:
    - "docs/specs/ruviform-4ad7e1e1-rev-watch.md"
  related:
    - "docs/test-specs/ruviform-ffc2aecb-rev-watch.md"
  derives-from:
    - "docs/specs/ruviform-4ad7e1e1-rev-watch.md"
  verifies:
    - "docs/specs/ruviform-4ad7e1e1-rev-watch.md"
    - "docs/designs/ruviform-4ad7e1e1-rev-watch.md"
---

# Ruviform `4ad7e1e1` pin の Consumer 回帰検証仕様

| 要件 | Windows headless の正規手順と判定条件 |
| --- | --- |
| PIN | updater、`mise run sync-ui-deps`、`mise exec -- cargo fetch --locked`、`mise run check-ruviform-lock`、`mise run check-ruviform-rev`、`mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` を順に実行する。置換前後の lock と manifest の差分を照合する。 |
| DIFF | read-only Git object の log/stat/name-status とファイル差分を調べ、`gh pr view`、`Cargo.lock`、AL source 検索、locked Cargo tree と照合する。 |
| AL | `mise run verify-toolchain` と `mise run fmt` の後、`al-media`、`al-analysis`、`al-service`、`al-cli` を各 `mise run check` / `mise run test` で検証する。解析は RF628 fixture を利用する独立 oracle と PTS の結果を残す。 |
| AL | `mise run test-formal` で AL の WAV/MP4/AVI property suite を実走する。これは [AL の現行 property 検証](../specs/formal-verification.md)であり、Kani や上流 proof ではない。 |
| OBS | `mise run test al-cli --test obs_noninterference` を個別実行する。ログ設定間で解析・CLI・Export の射影が一致するかを調べ、実行 commit、exit code、件数、wall time を記録する。 |
| UI | `check-cli-headless`、`check/lint/test al-gui`、`check-ui`、`test-ui`、`check-ui-gpui`、`lint-ui-gpui`、`test-ui-gpui`、`build-ui-gpui` を `mise run` で実行する。`ui/node_modules` がなければ先に `mise run setup-ui`。 |
| UI | `mise run test-ui-gpui-real-headless` で `blocked` と実 window を主張しない証拠を確認する。生成先の追跡済み JSONL は元バイト列へ復元し、SHA と差分なしを確認する。 |
| EVID | `mise exec -- prek run --all-files` を実行し、統合受入とは分けて結果を記録する。上流 exact `ci` / `consumer-verify` は対象 SHA で照会し、他 SHA や別名の workflow を合格証拠にしない。 |

`al-media` / `al-analysis` の lint は対応 Rust ファイルを変更した場合に必要とする。
実 GUI と Kani は本 slice で実行しない。実行結果と対象 tuple は[証拠記録](../../evidence/al127/4ad7e1e1-verification.md)に記す。
