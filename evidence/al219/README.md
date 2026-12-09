# evidence/al219 — Issue #219 GPUI 実 OS E2E lane 証拠

`al-gui-real-scenario`(test-only bin、`gpui-real` feature)の
lane 実行証拠。JSONL は `run` header 1 行 + case 毎 1 行の
`ScenarioReport` 射影(`targets` は session-local id のため
非出力)。

## ファイル

- `gui-real-scenario.jsonl` — `mise run test-ui-gpui-real` の
  実走出力(interactive Windows desktop session、
  `environment_kind=real-window`)。現行 9 case catalog は全件 `pass`。
- `gui-real-headless.jsonl` — `mise run
  test-ui-gpui-real-headless` の blocked-probe 出力。
  現行 9 case catalog は全件 `not_run` + `observed.environment_blocked`、
  `environment_kind=deterministic-backend`(real-window 非主張)。

## case catalog(9 件)

| scenario | case | required capability |
|---|---|---|
| al.desktop.jobs | job-select-resume | SemanticAction |
| al.source.seek | seek-commit | SemanticAction |
| al.dataset.workspace | workspace-tabs | SemanticAction |
| al.real-os.input | os-input-preflight | RealOsPointerOrKeyboard |
| al.real-os.pointer | seek-pointer-click | RealOsPointerOrKeyboard |
| al.real-os.keyboard | seek-key-end | RealOsPointerOrKeyboard |
| al.real-os.visual | capture-frame-desktop | VisualCapture |
| al.real-os.visual | capture-frame-source | VisualCapture |
| al.real-os.window | close-veto-approve | なし(実 window 観測面) |

## 実行環境(2026-12-09 再実測)

- OS: Windows(x86_64)、対話 desktop session あり
- repo SHA: `0dd5d1b4b8e480d790c099fbb7c3345c8ee93d8d`
- ruviform pin: `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d`
- lane: `mise run test-ui-gpui-real` → exit 0、現行 9 case catalog 全件 pass
  (pointer: win32-SendInput、capture: win32-printwindow
  backend、1280x800 / scale 1.0)
- headless: `mise run test-ui-gpui-real-headless` → exit 0、
  現行 9 case catalog 全件 not_run+environment_blocked

## 注意

- 本証拠は本 slice 実行環境での 1 回の実測。Issue #219 の
  受入確定(実走 Pass の十分性)は別途判断 — PR は `Refs #219`。
- headless/semantic の Pass を実機 Pass へ昇格しない
  (POLICIES §2.1)。`environment_kind` が `real-window` でない
  記録は実 OS window の証拠ではない。
