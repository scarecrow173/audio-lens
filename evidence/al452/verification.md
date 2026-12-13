# Issue #452 — timeline navigation viewport 検証証拠

実行環境: Windows (x86_64)、対話 desktop session あり。worktree は
`G:\orca\workspaces\audio-lens\al452-timeline-viewport`。
`CARGO_BUILD_JOBS=4` を指定し、正規入口は `mise run` を使った。
real lane 実行時点のローカル base は `ca3f7451b0f346a625738ddf536e20b62a05a0c3`
で、作業差分は未 commit の working tree に載せた。JSONL の `repo.sha` は
この base を示し、最終 PR head ではない。

## 受入結果

| 項目 | 結果 | 証拠 |
|---|---|---|
| Seek Commit を `al.timeline.seek` として製品状態へ適用 | Pass | real lane `al.source.seek/seek-commit` で receipt `applied`, position `15.0` |
| Begin/Preview は再投影しない | Pass | 同 case で lifecycle intents 2 件、`lifecycle_update=false` |
| Seek 後 viewport | Pass | 30 秒 source、seek 15 秒で `[10.0, 20.0]` |
| waveform/ruler/meter が同じ viewport | Pass | 3 項目とも frames `[480000, 960000]` |
| TimeAxis ticks 追従 | Pass | `ruler-ticks-inside-viewport`、11 ticks |
| waveform bins bit-exact | Pass | 1024 bins、`waveform-bins-bit-exact` |
| Spectrogram frame range | Pass | FrameGrid 換算で frames `[467, 938]`。test oracle は全 frame 走査の独立計算 |
| zoom clamp | Pass | widths `10 -> 5 -> 2.5 -> 10 -> 20 -> 30 -> 30`、末端 no-op では `reprojected=false` |
| applied receipt 時だけ projection dirty | Pass | fake/unit/real lane。rejected/no-op zoom は再投影なし |
| Fake/GPUI semantic 一致 | Pass | `gpui_seek_commit_reprojects_the_same_production_viewport_as_fake` |
| 実 OS pointer/keyboard から production viewport 更新 | Pass | pointer click は position `22.48826265335083`、End key は `30.0`、ともに receipt `applied` |
| headless を GUI pass に昇格しない | Pass | `gui-real-headless.jsonl` は 9/9 `not_run` の fail-closed probe |

## real-OS lane

- `gui-real-scenario.jsonl`: `mise run test-ui-gpui-real` exit 0、9/9 `pass`。
  `environment_kind=real-window`、実 OS input は `Injected`。
- `gui-real-headless.jsonl`: `mise run test-ui-gpui-real-headless` exit 0、
  9/9 `not_run`。これは blocked-probe の期待挙動であり GUI 証拠ではない。

pass 内訳:

| scenario | case | verdict |
|---|---|---|
| al.desktop.jobs | job-select-resume | pass |
| al.source.seek | seek-commit | pass |
| al.dataset.workspace | workspace-tabs | pass |
| al.real-os.input | os-input-preflight | pass |
| al.real-os.pointer | seek-pointer-click | pass |
| al.real-os.keyboard | seek-key-end | pass |
| al.real-os.visual | capture-frame-desktop | pass |
| al.real-os.visual | capture-frame-source | pass |
| al.real-os.window | close-veto-approve | pass |

## 負荷メモ

real lane に記録された production reprojection 9 回の `reprojection_ms` は
min 288 ms、max 571 ms(debug build)。時間には ViewSpec 構築に加え、
viewport 範囲の bounded waveform read、meter/ruler 集約、spectrogram の
bounded frame read と 512x128 (= 65,536) 上限 grid への集約を含む。
全長 source の全量読み出しへ退化する証拠はなく、frame range は viewport に追従した。
65,536 cells 上限自体は既存の描画上限として残るため、連続 Preview の
再投影は本 slice の non-goal のままとする。

## 正規検証 lane

| lane | 結果 |
|---|---|
| `mise run fmt` (`cargo fmt --all -- --check`) | pass |
| `mise run check al-service` | pass |
| `mise run lint al-service` | pass |
| `mise run test al-service` | pass、15/15 (lib 4 + integration 11) |
| `mise run check al-gui` | pass |
| `mise run lint al-gui` | pass |
| `mise run test al-gui` | pass、113/113 |
| `mise run check-ui-gpui` | pass |
| `mise run lint-ui-gpui` | pass |
| `mise run test-ui-gpui` | pass、132/132 |
| `mise run build-ui-gpui` | pass |
| `mise run test-ui-gpui-real-headless` | pass、blocked-probe 9/9 not_run |
| `mise run test-ui-gpui-real` | pass、real-window 9/9 pass |

補助確認として direct cargo の `cargo check -p al-gui --all-targets`、
`cargo clippy -p al-gui --all-targets -- -D warnings`、および
`cargo test -p al-gui --test scenario fake_seek_commit_reprojects_production_viewport_and_zoom_clamps`
も pass。direct cargo は昇格証拠に使わず、正規 `mise run` の結果を正本とする。
