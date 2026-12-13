# Issue #456 — verification evidence

実行環境: Windows/x86_64、interactive desktop session あり、rustc 1.99.0
(b940084d7 2026-09-28)。worktree は
`G:\orca\workspaces\audio-lens\al456-viewport-oracle`。
`CARGO_BUILD_JOBS=4` を linker/build lane に指定し、正規入口は `mise run`
を使った。task preamble の `fmt-check` は現行 `mise.toml` に無く、canonical
task は `mise run fmt` (`cargo fmt --all -- --check`)。

real lane は製品・test・docs の lane 入力を commit した
`886fe6e3e28853041f0b7808fac5cb2ac8cc4b2f` で実行した。実行直前に
tracked diff と index が clean で、untracked file は `evidence/al456/` の
scaffold だけだったことを確認した。JSONL の `repo.sha` は同じ 40-hex SHA を
記録している。evidence commit 後の最終 head とは evidence 以外で差分が無い
ことを、下記の final-head input tree check で確認する。最終 head 自身の
40-hex SHA は evidence file に埋め込むと commit hash が循環するため、PR 本文と
worker_done に stamp する。

## ファイル

| ファイル | 内容 |
| --- | --- |
| `actions.jsonl` | action → 観測結果の 1 行台帳 |
| `gui-real-scenario.jsonl` | `mise run test-ui-gpui-real` の raw JSONL 写し |
| `gui-real-headless.jsonl` | `mise run test-ui-gpui-real-headless` の raw JSONL 写し |

## verdict(POLICIES §3 — 要求状態 × 実行結果)

| 項目 | 要求状態 | 結果 | 根拠 |
| --- | --- | --- | --- |
| 1. real 入力経路の viewport delta 直接証明 | Required | Pass | zoom clamp 後に reset 10s を追加。real lane で waveform/spectrogram の before ≠ after を `viewport_delta` として記録 |
| 2. receipt の real-OS window への post | Required | Pass | routed receipt を scenario target へ post し、Seek binding phase `Applied` を semantic/pointer/keyboard で記録 |
| 3. zero sample rate fail-closed | Required | Pass | `zero_sample_rate_spectrum_metadata_fails_closed` が typed error `code()=="io"` と `audio.sample_rate=0` message を確認、panic なし |
| 4. `al.view.spectrogram` bounded contract | Required | Pass | 製品契約として native projection と揃える判断を design doc に記録。共有実装 `tile_spectrogram_by_columns` を service/native view の両方が使用 |
| 5. real-lane final-head stamp 規律 | Required | Pass | `docs/evidence/gui-verification.md` に規律を追加し、本 lane は commit 済み head `886fe6e3e28853041f0b7808fac5cb2ac8cc4b2f` で実行 |
| interactive real lane | Required(実行可能なため) | Pass | `gui-real-scenario.jsonl` で 9/9 pass、`environment_kind=real-window` |

Required lane の NotRun は無い。`gui-real-headless.jsonl` の 9/9 `not_run` は
blocked-probe の期待出力であり、GUI pass へ昇格していない。

## 項目 1/2 — viewport delta と receipt post

zoom sequence は widths `[5.0, 2.5, 10.0, 20.0, 30.0, 30.0, 10.0]`、
reprojected `[true, true, true, true, true, false, true]`。duration clamp の
no-op を検証した後に 10 秒 viewport へ戻るため、後続の real OS input case は
狭い viewport から開始する。

real lane `al.source.seek/seek-commit` の direct delta:

- waveform viewport: `[0, 480000]` → `[480000, 960000]` (`changed=true`)
- spectrogram frames: `[0, 469]` → `[467, 938]` (`changed=true`)
- receipt post: `posted_events=3`、Seek binding phase `Applied`

real OS input でも direct delta が記録された:

- pointer click: waveform `[480000, 960000]` → `[839437, 1319437]`、
  spectrogram `[467, 938]` → `[818, 1289]`、receipt post phase `Applied`
- keyboard focus click: waveform `[839437, 1319437]` → `[478873, 958873]`、
  spectrogram `[818, 1289]` → `[466, 937]`、receipt post phase `Applied`
- keyboard End: waveform `[478873, 958873]` → `[960000, 1440000]`、
  spectrogram `[466, 937]` → `[936, 1405]`、receipt post phase `Applied`

## 項目 3 — zero sample rate

`DatasetSpectrum::open` は `audio.sample_rate=0` を `InvalidData` で reject
する。回帰テスト `zero_sample_rate_spectrum_metadata_fails_closed` は破損
metadata を持つ dataset で `spectrogram_tile` を呼び、panic ではなく typed
error (`code()=="io"`, message に `audio.sample_rate=0`) が返ることを確認して
pass した。

## 項目 4 — spectrogram bounded contract

`al.view.spectrogram` は CLI/headless client から長尺 frame range を指定できる
製品 API なので、native workspace projection と同じ bounded-memory 契約の
対象と判断した。`al-service::tile_spectrogram_by_columns` を唯一の実装とし、
`DatasetSession::spectrogram_tile` と `SpectrumView::tile_by_columns` が共用する。

検証:

- `column_chunked_tile_matches_one_shot_tile`: chunked tile と one-shot tile の値一致
- `column_chunks_bound_each_storage_read_below_the_viewport_span`: 複数 chunk read になり、各 storage read が要求 viewport span 未満
- `run_to_dataset_then_query_features_and_range_reads`: service op が RVST-f32 tile metadata/bytes を返す
- `real_dataset_produces_view_models`: native view が `tile_by_columns` で dataset tile を返す

real lane の production reprojection 10 回の `reprojection_ms` は min 299 ms、
max 566 ms (debug build)。frame range は viewport に追従し、全量固定 read への
退化は観測されなかった。

## 項目 5 — final-head stamp

実行前条件:

- `git diff --quiet`: pass (tracked working tree clean)
- `git diff --cached --quiet`: pass (index clean)
- untracked file は `evidence/al456/actions.jsonl` と
  `evidence/al456/verification.md` の scaffold のみ

real/headless lane はともに repo SHA
`886fe6e3e28853041f0b7808fac5cb2ac8cc4b2f` を記録した。canonical lane が
`evidence/al219/` に出力した raw JSONL は `evidence/al456/` へ写し、
`evidence/al219/` は HEAD の内容へ戻した。evidence commit 後に
`git diff --quiet 886fe6e3e28853041f0b7808fac5cb2ac8cc4b2f HEAD -- . ':(exclude)evidence/al456'`
を実行し、exit 0 を確認した。これにより `evidence/al456/` 以外の lane
入力 tree が real-lane 実行 head と同一であることを検証する。exact な最終
PR head SHA は PR 本文と worker_done に記録する。

## real-OS lane

`gui-real-scenario.jsonl`: `mise run test-ui-gpui-real` exit 0、9/9 `pass`、
`environment_kind=real-window`。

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

`gui-real-headless.jsonl`: `mise run test-ui-gpui-real-headless` exit 0、
9/9 `not_run`、`environment_kind=deterministic-backend`。これは fail-closed
blocked-probe の期待挙動であり、GUI 証拠ではない。

## 正規検証 lane

| lane | 結果 |
|---|---|
| `mise run fmt` | pass |
| `mise run check al-service` | pass |
| `mise run lint al-service` | pass |
| `mise run test al-service` | pass、18/18 (lib 6 + integration 12) |
| `mise run check al-gui` | pass |
| `mise run lint al-gui` | pass |
| `mise run test al-gui` | pass、113/113 |
| `mise run check-ui-gpui` | pass |
| `mise run lint-ui-gpui` | pass |
| `mise run test-ui-gpui` | pass、132/132 |
| `mise run build-ui-gpui` | pass |
| `mise run test-ui-gpui-real-headless` | pass、blocked-probe 9/9 not_run |
| `mise run test-ui-gpui-real` | pass、real-window 9/9 pass |
