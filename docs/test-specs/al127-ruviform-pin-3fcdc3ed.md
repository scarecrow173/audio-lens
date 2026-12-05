---
id: "TEST-al127-3fcdc3ed-pin01"
type: "test-spec"
status: "approved"
title: "Ruviform 3fcdc3ed pin 追従の検証仕様"
created: "2026-12-06"
updated: "2026-12-06"
owners: []
relations:
  verifies:
    - "docs/specs/al127-ruviform-pin-3fcdc3ed.md"
  implements:
    - "docs/designs/al127-ruviform-pin-3fcdc3ed.md"
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  related:
    - "docs/test-specs/ruviform-8ed7cd7d-rev-watch.md"
---

# Ruviform `3fcdc3ed` pin 追従の検証仕様

## 判定基準

| Requirement | 検証 | Pass 条件 |
| --- | --- | --- |
| PIN | `node tools/update-ruviform-rev.mjs 3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d`、`mise run sync-ui-deps`、`mise exec -- cargo fetch --locked`、`mise run check-ruviform-lock`、`mise run check-ruviform-rev`、`mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 25 個の ruviform package が単一 SHA、vendor `REV` 一致、manifest 非変更、lock に無関係な差分なし。 |
| DIFF | upstream `git log` / `git diff`、AudioLens `cargo tree` / `rg` | 全 commit が分類され、依存木内/外と direct/transitive/test-only/docs/infrastructure が区別される。 |
| PROV | `mise.toml`、`tools/`、`.github/` の read-only 調査 | virtual audio driver/harness provision 経路がないことを確認する。 |
| AL | `mise run check/test al-media`、`al-analysis`、`al-service`、`al-cli` | f64、長尺、gap/NaN/Validity、PTS、Dataset/Job/Resume/Cancel、Export を含む独立 oracle が非回帰。 |
| CLI | `mise run check-cli-headless` | CLI 依存木に禁止 GUI/GPU/WebView framework がない。 |
| UI | `mise run check/lint/test al-gui`、`check-ui`、`test-ui`、`check-ui-gpui`、`lint-ui-gpui`、`test-ui-gpui`、`build-ui-gpui` | TypeScript/GPUI headless と `al-desktop` Native Build/Link が通る。 |
| OBS | `mise run test al-cli --test obs_noninterference` | logging 設定を変えても解析値、CLI、Export の射影が変わらない。 |
| FORMAL | `mise run test-formal` | property suite が通る。Kani 証明として扱わない。 |
| HYGIENE | `mise run verify-toolchain`、`mise run fmt`、`mise exec -- prek run --all-files` | toolchain、整形、追跡ファイルの hook が通る。 |
| REAL | `mise run test-ui-gpui-real-headless` | fail-closed blocked-probe が実 Window Pass を主張しない形状を維持する。 |

## canonical lane

この slice の canonical Windows headless lane は次の 29 件である。

1. `mise run verify-toolchain`
2. `mise run sync-ui-deps`
3. `mise exec -- cargo fetch --locked`
4. `mise run check-ruviform-lock`
5. `mise run check-ruviform-rev`
6. `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor`
7. `mise run fmt`
8. `mise run check al-media`
9. `mise run test al-media`
10. `mise run check al-analysis`
11. `mise run test al-analysis`
12. `mise run check al-service`
13. `mise run test al-service`
14. `mise run check al-cli`
15. `mise run test al-cli`
16. `mise run test al-cli --test obs_noninterference`
17. `mise run check-cli-headless`
18. `mise run check al-gui`
19. `mise run lint al-gui`
20. `mise run test al-gui`
21. `mise run check-ui`
22. `mise run test-ui`
23. `mise run check-ui-gpui`
24. `mise run lint-ui-gpui`
25. `mise run test-ui-gpui`
26. `mise run build-ui-gpui`
27. `mise run test-ui-gpui-real-headless`
28. `mise run test-formal`
29. `mise exec -- prek run --all-files`

## 環境

Windows 11 Pro、`x86_64-pc-windows-msvc`、mise 管理 toolchain。検証は mise task を canonical とし、直接実行した cargo/git/node の結果は補助証拠と明記する。`mise run setup`、`mise run setup-ui` は依存復元の setup であり、検証 lane ではない。

## 実行境界

この slice は Windows headless の consumer 回帰であり、実 Window GUI-L2、実機 EXT-L3、macOS/Linux、cross-consumer tuple、merge 後 main CI の統合判定を含めない。upstream exact target の CI run がなければ NotRun/unknown と記録し、ancestor や別 SHA の成功を exact Pass に昇格しない。

Windows command-line-length 由来の `os error 206` が発生した場合は product failure と混同せず InfrastructureFailure として記録する。verification-only mirror worktree を使った場合は、mirror path、base SHA、diff 再適用方法、実行コマンド、exit code を evidence に記録し、dispatch worktree での実行と偽らない。

## NotRun / Deferred の扱い

| 対象 | この slice の状態 | 後続 |
| --- | --- | --- |
| Windows GUI-L2 interactive | Deferred / NotRun | 実 Window の入力、focus、描画、IME/DPI を interactive Windows で判定する。 |
| Windows EXT-L3 | Deferred / NotRun、未提供機能は NotApplicable | 提供する接続機能だけを OS API/実 ABI で判定する。 |
| macOS/Linux OS-L1 | Deferred / NotRun | 対象 AudioLens SHA の Native Build/Link と独立 oracle を確認する。 |
| exact upstream `ci` / `daily-ci` / `consumer-verify` | 未観測なら NotRun/unknown | upstream target exact の証拠を確認する。 |
| cross-consumer tuple | Deferred / NotRun | ruviform/audio-lens/synvelis の一致 tuple を別途確認する。 |
| rf#1171 oracle の AL 側消費移行 | NotRun | 非有限 PCM policy seam の製品検証への接続を後続 slice で判定する。 |
| rf#1191 provisioned rerun | NotApplicable / NotRun | AudioLens に provision 経路がないため、この slice では実施しない。 |

## 記録

実行コマンド、exit code、テスト数、NotRun/Unsupported、InfrastructureFailure、upstream drift、rollback 条件を [evidence](../../evidence/al127/3fcdc3ed-verification.md) に記録する。docs index はこの slice で更新しない。
