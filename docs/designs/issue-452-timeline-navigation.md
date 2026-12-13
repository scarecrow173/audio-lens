---
id: "DESIGN-034Al452TimelineNav01"
type: "design"
status: "draft"
title: "Native GUI timeline navigation viewport と Seek/Zoom 適用の設計"
created: "2026-12-13"
updated: "2026-12-14"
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
  implements:
    - "../specs/issue-452-timeline-navigation.md"
  implemented-by: []
  depends-on:
    - "../specs/issue-452-timeline-navigation.md"
    - "native-gui-waveform-seek-screen.md"
    - "native-gui-spectrogram-analysis-projection.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "../specs/issue-452-timeline-navigation.md"
  refines:
    - "native-gui-waveform-seek-screen.md"
    - "native-gui-spectrogram-analysis-projection.md"
  refined-by: []
  derives-from:
    - "../specs/issue-452-timeline-navigation.md"
  derived-by: []
  verifies: []
  verified-by: []
  references: []
  defers: []
  deferred-by: []
---

# Native GUI timeline navigation viewport と Seek/Zoom 適用の設計

## 概要

現行の欠陥は 2 段ある。GPUI は Begin/Preview/Commit/Action をすべて
`rvf.ui.command.v1` へ載せるが、al-gui の `decode_action` が
`CommandIntent::Action` 以外を落とし、service も Commit を拒否する。
さらに射影は常に全長 viewport なので、Commit が届いても表示が
変わらない。本設計は、command decode を製品 intent 全般へ広げ、
timeline navigation state を `DesktopSession` が所有し、applied
receipt 後の再射影で同じ秒 viewport を waveform/ruler/meter/
spectrogram へ写す。

## 責務の境界

| 層 | 責務 | 持たないもの |
| --- | --- | --- |
| `al_gui::timeline` | navigation state、centered viewport、zoom clamp | dataset I/O |
| `al_gui::command` | command intent の decode と製品語彙の定数 | 適用意味論 |
| `AlGuiService` | intent 検証、Commit/zoom の `applied` 応答、gesture lifecycle の `accepted` 応答 | viewport 状態 |
| `DesktopSession` | navigation state の適用、job 切替時 reset、`projection_dirty` | ViewSpec 生成 |
| `view::desktop` / `view::workspace` | navigation state を Source/Spectrogram 射影へ渡す | receipt 解釈 |
| `al-service` | FrameGrid 契約に従う秒→STFT frame 変換の共有実装 | 表示解像度 |
| `SpectrumView` | viewport tile を column 単位の bounded read で組み立てる | STFT 再計算 |

navigation state を service ではなく session に置くのは、既存の
job 選択と同じく「service の applied receipt を session が観察して
画面 state に採用する」構成を保つためである。service が viewport を
所有すると dataset/job 選択の lifecycle を service へ漏らすことになる。

## D1: command decode は Action 専用から製品 intent decode へ分離する

`command::decode_intent` が `{command_id, expect_receipt, intent}` から
`CommandIntent` を返す。既存の `decode_action` は Action だけを取り出す
薄い wrapper として残し、既存 job/tab 経路を広げない。

service の分岐:

- `Action`: 既存の job/tab command に加え、`al.timeline` の
  `zoom-in`/`zoom-out`/`zoom-reset` を受理する。button params の
  `duration_s` が正の有限値のときだけ `applied` を返す。
- `Commit`: target `al.timeline.seek`、plain が有限かつ 0 以上のとき
  `applied` と `position_s` を返す。他 target は `INVALID_PARAMS`。
- `Begin`/`Preview`/`Cancel`: target `al.timeline.seek` のみ
  lifecycle 受理として `ok` を返す。`status` は付けず、この `ok`
  receipt をもって accepted とする。再投影も viewport 適用もしない。

`transport.seek` は採用しない。製品に playback/transport が無く、
操作対象は timeline viewport なので、target は `al.timeline.seek` と
する。旧名称を残すと将来の playback semantics と衝突する。

## D2: navigation state は centered viewport の最小 state にする

`TimelineNavigation` は `seek_position_s` と `zoom_width_s` だけを持ち、
viewport start/end を独立状態として持たない。初期値は
`seek_position_s = 0`、`zoom_width_s = 10` 秒。実効 viewport は
`viewport(duration_s)` が一箇所で計算する。

```text
width = clamp(zoom_width_s, min(0.001, duration_s), duration_s)
center = clamp(seek_position_s, 0, duration_s)
start = clamp(center - width / 2, 0, duration_s - width)
end = start + width
```

zoom button は射影時の `duration_s` を params に持つ。session は
applied receipt を確認した後、その duration で現在の実効 width を
正規化してから factor を掛ける。これにより短い source で内部 width が
10 秒のまま残り、zoom-in が見かけ上効かない問題を避ける。

- zoom-in: `width = max(current_effective * 0.5, min(0.001, duration))`
- zoom-out: `width = min(current_effective * 2.0, duration)`
- reset: `width = min(10.0, duration)`

Commit は `seek_position_s` を更新する。duration は Commit params に
無いため state 自体は非負への clamp に留め、duration 上限は viewport
計算で clamp する。control の ranged descriptor が既に duration を
上限にしているため、通常経路で範囲外は発生しない。

`projection_dirty` は receipt が `applied` で、かつ state が変わった
ときだけ立てる。Begin/Preview/Cancel と拒否 receipt では立てない。
job selection が別 job を adopt したとき navigation state を初期値へ
戻す。

## D3: 射影は既存 API を保ち、navigation 付き variant を production が使う

既存の `source_screen`・`workspace_screen`・`desktop_screen` は
default navigation で動く薄い wrapper にし、既存 fixture の短い source
では従来どおり全長が見える。production composition root と scenario
bridge は `desktop_screen_with_navigation` を使う。

`source_screen` の Panel に zoom-in/out/reset の 3 button を追加する。
button key は `timeline-zoom-in`・`timeline-zoom-out`・
`timeline-zoom-reset`、target/action は `command` module の定数を使う。

## D4: Spectrogram は FrameGrid 交差規則と column-chunk read を使う

秒 viewport `[s0, s1)` を waveform と同じ `SampleTimebase` で sample
区間 `[a, b)` へ写し、FrameGrid 上で次を満たす frame を含める:

```text
frame_start(f) < b && frame_end(f) > a
frame_start(f) = first_start + f * hop
frame_end(f) = frame_start(f) + window
```

整数で解くと、最初の frame は
`floor((a - first_start - window) / hop) + 1`、終端(exclusive)は
`ceil((b - first_start) / hop)`。0 未満と source の `frames` 上限へ
clamp する。交差が空になる境界では empty tile を invent せず、
`frame_at` に近い 1 frame を clamp して表示可能性を保つ。

この変換は `al-service` に置き、`al.view.spectrogram` op と al-gui
workspace の両方が使う。これにより op の旧式 `s * rate / hop` と
`first_start`/`window` 無視を排除する。

ruviform `Spectrogram::tile` は要求 frame 全体を一度に読んでから
出力 cells へ集計するため、広い viewport で peak memory が大きい。
`al.view.spectrogram` は GUI 固有の内部実装ではなく、CLI/headless
client からも長尺 frame range を指定できる製品 API なので、native
workspace projection と同じ bounded-memory 契約の対象と判断する。
そこで `al-service::tile_spectrogram_by_columns` を唯一の実装とし、
`DatasetSession::spectrogram_tile` と `SpectrumView::tile_by_columns`
の両方が使う。32 output column ずつ、その column 群がカバーする
frame 範囲だけを storage から読み、各 column を `cols = 1` の tile
として集計して連結する。column ごとの集計は独立なので one-shot tile
と値は一致し、read peak は要求 span 全体ではなく chunk がカバーする
frame span × bins 比例へ抑えられる。total 集計コストは viewport に
含まれる frame 数に比例する。これは全量固定 read ではなく、zoom で
viewport が狭まれば縮小する。

## D5: real-OS scenario は production service/session bridge を通す

real lane の source window は静的な `source_spec` ではなく、長尺
synthetic job(30 秒)を持つ production `desktop_screen_with_navigation`
を mount する。test-only bridge は production の
`UiRuntime + AlGuiService + DesktopSession` を持ち、adapter が drain
した `MintedIntent` を GPUI と同じ envelope
(`{command_id, expect_receipt, intent}`)で `DesktopSession` へ送る。

bridge は `DesktopSession` が返した receipt event を scenario adapter
の `post_event` で view へ戻し、`projection_dirty` が立ったときだけ
新しい `desktop_screen_with_navigation` を `update_view` へ適用する。
oracle は次を合取する。

1. Commit intent が `al.timeline.seek` を target にすること。
2. receipt を戻した後の Seek binding phase が `applied` であること。
3. 再射影 spec の waveform/ruler/meter viewport が navigation state
   から導いた audio frame range と一致すること。
4. Spectrogram frame range が FrameGrid 交差規則と一致すること。
5. 入力前の viewport が source 全幅より狭いことを前提に、Commit 前後で
   waveform viewport と Spectrogram frame range が実際に変わること。
   zoom clamp の検証後は reset で狭い viewport へ戻し、real OS input
   case が全幅 viewport の同一 payload を見て pass しないようにする。

adapter から component payload を直接読む公開 API は無いため、payload
照合は update へ投入した spec の独立検査で行い、mount/update 生存は
adapter の `observe` で確認する。semantic dispatch を pixel 証拠へ
昇格しない従来の正直性は変えない。

## 代替案と棄却理由

- `transport.seek` を残す: playback の無い製品語彙に合わず、将来の
  transport と意味が衝突するため棄却。
- viewport start/end を state に持つ: seek/zoom 両方の不変条件を
  二重に保つ必要があり、drift しやすいため棄却。center/width から
  導出する。
- navigation state を service に置く: job 選択 lifecycle と画面再射影を
  service へ結合するため棄却。
- Spectrogram を最大 4096 frame に切り詰める: viewport と表示範囲が
  ずれ、同じ秒範囲への同期契約を満たさないため棄却。代わりに
  column chunk で peak memory を抑える。
- Preview でも再投影する: drag 中の連続読み出しと coalescing 設計が
  必要で本 slice の範囲外。Commit のみ適用する。

## 検証方針

- unit/service/session: navigation clamp、FrameGrid 変換、service の
  applied/accepted/rejected、applied のみ `projection_dirty`。
- projection: 長尺 synthetic source で viewport 移動、waveform bins
  bit-exact、ruler/meter 一致、spectrogram frame range と column-chunk
  one-shot 等価。
- scenario: Fake/GPUI simulated で production bridge の semantic 一致。
  real-OS lane は interactive session でのみ実行し、headless では
  NotRun/environment_blocked を維持する。
- performance evidence: 出力は既存の 65,536 cells 上限のままであり、
  paint cost は ruviform の paint layer batching に依存する。再投影の
  入力集計コストは viewport 比例であることを evidence に記録する。
