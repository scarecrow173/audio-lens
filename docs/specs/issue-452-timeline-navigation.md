---
id: "SPEC-034Al452TimelineNav01"
type: "spec"
status: "draft"
title: "Native GUI timeline navigation viewport と Seek/Zoom 適用 (Issue #452)"
created: "2026-12-13"
updated: "2026-12-13"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/452"
  changes:
    added: []
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on:
    - "native-gui-waveform-seek-screen.md"
    - "native-gui-spectrogram-analysis-projection.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "../designs/issue-452-timeline-navigation.md"
  refines: []
  refined-by: []
  derives-from:
    - "native-gui-waveform-seek-screen.md"
    - "native-gui-spectrogram-analysis-projection.md"
  derived-by: []
  verifies: []
  verified-by: []
  references: []
  defers: []
  deferred-by: []
---

# Native GUI timeline navigation viewport と Seek/Zoom 適用

## What Should Be Built

Dataset workspace の Source waveform・Seek・TimeAxis・Meterと
Spectrogramを、1つの製品 timeline navigation state が決める秒
viewport `[start_s, end_s)` で再投影する。Seek の Commit intent と
Zoom In/Out/Reset button を production の `AlGuiService` /
`DesktopSession` / `desktop_screen` 経路へ接続し、操作が実際の
表示 payload を変えるようにする。

## Product Contract

### Timeline navigation state

製品状態は次の値を持つ。

- `seek_position_s`: commit 済み seek 位置(秒)。初期値 `0.0`。
- `zoom_width_s`: viewport の希望幅(秒)。初期値 `10.0`。
- viewport は state から導出する派生値で、独立した truth を持たない。

source の長さを `duration_s` とすると、実効 zoom width は
`min(zoom_width_s, duration_s)`、下限は `min(0.001, duration_s)` とする。
`duration_s < 10.0` では初期 viewport は全長、`duration_s >= 10.0` では
初期 viewport は `[0, 10)` 秒である。全長初期表示のままでは Seek で
表示が変わらないため、長尺 source では初期幅を 10 秒に制限する。

viewport は commit 済み seek 位置を中心に置き、source 境界へ clamp する:

```text
center = clamp(seek_position_s, 0, duration_s)
width = clamp(zoom_width_s, min(0.001, duration_s), duration_s)
start = clamp(center - width / 2, 0, duration_s - width)
end = start + width
```

`duration_s <= width` では常に `[0, duration_s)`。seek position が
viewport 内にあるかどうかで挙動を変えず、Commit 後は常にこの規則で
centered viewport を再計算する。

### Command vocabulary

playback/transport は実装しないため、`transport.seek` は使わない。
Seek control の target は製品語彙 `al.timeline.seek` とする。
Zoom button の target は `al.timeline`、action は `zoom-in`・
`zoom-out`・`zoom-reset` とする。

- `al.timeline.seek` への `CommandIntent::Commit` だけが viewport を
  動かす。Begin/Preview/Cancel はこの slice では再投影せず、
  gateway が受け取ったこと(`accepted`)だけを返す。
- Commit は有限かつ `0.0` 以上の plain 秒値を要求する。不正値は
  `INVALID_PARAMS` で拒否する。
- zoom-in は現行の実効 width を `0.5` 倍、zoom-out は `2.0` 倍、
  zoom-reset は初期規則(`min(10.0, duration_s)`)へ戻す。
  いずれも上記の下限・`duration_s` 上限で clamp する。zoom button
  は projection 時の `duration_s` を params に持ち、service は
  正の有限値だけを受理する。
- Commit・zoom の receipt が `applied` のときだけ
  `DesktopSession::projection_dirty` を立てる。`accepted`、
  Begin/Preview/Cancel、拒否 receipt では立てない。state が変わらない
  冪等な適用では再投影を省略してよい。
- job 選択が変わったとき timeline navigation state は初期値へ戻す。

### Viewport projection と bounded read

- Source waveform・Seek の時間範囲・TimeAxis・Meter は同じ
  `[start_s, end_s)` を使う。waveform bins は `WaveformView::window`
  と同じ range/read 規則で bit-exact に保ち、別計算しない。
- Spectrogram も同じ秒範囲に同期する。秒→STFT frame は
  `SpectrumInfo.grid`(`window`/`hop`/`first_start`)の FrameGrid
  契約に従い、frame interval `[frame_start, frame_end)` が viewport
  sample 区間と交差する frame を含める。`s * sample_rate / hop` の
  簡易換算や `first_start`/`window` を無視した換算は使わない。
- 読み出しは viewport がカバーする range に限定し、viewport と無関係な
  全量 read に退化しない。Spectrogram の出力は `128 × 512` cells に
  bounded のままとし、入力 tile read は column 単位へ分割して peak
  memory を viewport 比例かつ bounded に保つ。column 分割は ruviform
  `Tile::columns` と同じ規則で、one-shot tile と cell 値が一致する。
- zoom 操作後も同じ規則で waveform/ruler/meter/spectrogram を再投影する。

## Non-goals

- mouse wheel zoom、drag 中 Preview の連続再投影、range selection、
  channel 選択、input 切替。
- playback/transport 実装、event/alignment overlay、artifact browser、
  native file picker、pixel golden。
- ruviform・gpui 側の変更、pin 更新、新規外部依存。

## Acceptance

- 長尺 synthetic source で `al.timeline.seek` Commit 後、viewport が
  契約どおりの秒範囲へ変わり、waveform bins が `WaveformView::window`
  と bit-exact、TimeAxis/Meter viewport が一致する。
- Spectrogram の frame range が FrameGrid の交差規則と一致し、tile
  cell が one-shot 集約と一致する。読み出し peak は column 単位に bounded。
- zoom-in/out/reset が width clamp に従い、 Commit/zoom の `applied`
  receipt 時だけ `projection_dirty` が立つ。Begin/Preview と拒否
  receipt では立たない。
- Fake と GPUI simulated で同じ semantic intent と production session
  適用結果が得られる。real-OS lane は production service/session へ
  intent を接続し、oracle を viewport/payload 更新へ強化する。
  interactive lane を実行できない場合は Pass とせず NotRun と明記する。
- 65,536 cells の Spectrogram 再投影が ruviform の paint layer 改善に
  依存していること、および広い viewport では入力集計コストが viewport
  比例で増えることを evidence に記録する。
