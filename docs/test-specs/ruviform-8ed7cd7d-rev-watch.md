---
id: "TEST-8ed7cd7d127revwatch01"
type: "test-spec"
status: "approved"
title: "Ruviform 8ed7cd7d 追従の検証仕様"
created: "2026-12-05"
updated: "2026-12-05"
owners: []
relations:
  verifies:
    - "docs/specs/ruviform-8ed7cd7d-rev-watch.md"
  implements:
    - "docs/designs/ruviform-8ed7cd7d-rev-watch.md"
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/test-specs/ruviform-cdabcbfd-rev-watch.md"
---

# Ruviform `8ed7cd7d` 追従の検証仕様

## 判定基準

| Requirement | 検証 | Pass 条件 |
| --- | --- | --- |
| PIN | `node tools/update-ruviform-rev.mjs 8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677`、`mise run sync-ui-deps`、`mise exec -- cargo fetch --locked`、`mise run check-ruviform-lock`、`mise run check-ruviform-rev`、`mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 25 個の ruviform package が単一 SHA、vendor `REV` 一致、manifest 非変更、lock に無関係な差分なし。 |
| DIFF | upstream `git log` / `git diff`、AudioLens `cargo tree` / `rg` | 全コミットが分類され、依存木内/外と direct/transitive/test-only が区別される。 |
| AL | `mise run check/test al-media`、`al-analysis`、`al-service`、`al-cli` | f64、長尺、gap/NaN/Validity、PTS、Dataset/Job/Resume/Cancel、Export を含む独立 oracle が非回帰。 |
| CLI | `mise run check-cli-headless` | CLI 依存木に禁止 GUI/GPU/WebView framework がない。 |
| UI | `mise run check/lint/test al-gui`、`check-ui`、`test-ui`、`check-ui-gpui`、`lint-ui-gpui`、`test-ui-gpui`、`build-ui-gpui` | TypeScript/GPUI headless と `al-desktop` Native Build/Link が通る。 |
| OBS | `mise run test al-cli --test obs_noninterference` | logging 設定を変えても解析値、CLI、Export の射影が変わらない。 |
| FORMAL | `mise run test-formal` | property suite が通る。Kani 証明として扱わない。 |
| HYGIENE | `mise run verify-toolchain`、`mise run fmt`、`mise exec -- prek run --all-files` | toolchain、整形、追跡ファイルの hook が通る。 |
| REAL | `mise run test-ui-gpui-real-headless` | fail-closed blocked-probe が実 Window Pass を主張しない形状を維持する。 |

## 環境

Windows 11 Pro `10.0.26300`、`x86_64-pc-windows-msvc`、mise `2026.11.2`、rustc/cargo `1.99.1`、Node `26.12.1`、npm `11.20.0`、prek `0.5.7`。検証は mise task を canonical とし、直接実行した補助コマンドは証拠で区別する。`mise run setup-ui` は npm devDependencies を復元する setup であり、検証 lane ではない。

## 実行境界

この slice は Windows headless の consumer 回帰であり、実 Window GUI-L2、実機 EXT-L3、macOS/Linux、cross-consumer tuple、merge 後 main CI の統合判定を含めない。upstream exact target の CI run がなければ NotRun/unknown と記録し、ancestor や production-equivalent な別 SHA の成功を exact Pass に昇格しない。

## NotRun / Deferred の扱い

| 対象 | この slice の状態 | 後続 |
| --- | --- | --- |
| Windows GUI-L2 interactive | Deferred / NotRun | 実 Window の入力、focus、描画、IME/DPI を interactive Windows で判定する。 |
| Windows EXT-L3 | Deferred / NotRun、未提供機能は NotApplicable | 提供する接続機能だけを OS API/実 ABI で判定する。 |
| macOS/Linux OS-L1 | Deferred / NotRun | 対象 AudioLens SHA の Native Build/Link と独立 oracle を確認する。 |
| exact upstream `consumer-verify` | 未観測なら NotRun/unknown | upstream target exact の証拠を確認する。 |
| cross-consumer tuple | Deferred / NotRun | ruviform/audio-lens/synvelis の一致 tuple を別途確認する。 |
| rf1171 oracle の AL 側消費 | NotRun | `pcm_describe_f32_bits` / `pcm_describe_f64_bits` や既存 precision oracle を製品検証へ接続する場合は `audio-lens#274` 側で別途判定する。 |

## 記録

実行コマンド、exit code、テスト数、NotRun/Unsupported、upstream drift、rollback 条件を [evidence](../../evidence/al127/8ed7cd7d-verification.md) に記録する。docs index はこの slice で更新しない。
