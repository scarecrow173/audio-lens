---
id: "DESIGN-al458JobCreateForm00000"
type: "design"
status: "draft"
title: "Native GUI の Job 作成フォーム設計 (Issue #458)"
created: "2026-12-14"
updated: "2026-12-14"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/458"
  changes:
    added: []
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements:
    - "../specs/native-gui-job-create-form.md"
  implemented-by: []
  depends-on:
    - "native-gui-interactive-job-run.md"
    - "native-gui-job-receipt-consumption.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "../specs/native-gui-job-create-form.md"
    - "https://github.com/scarecrow173/ruviform/issues/1324"
  refines:
    - "native-gui-interactive-job-run.md"
  refined-by: []
  derives-from:
    - "../specs/native-gui-job-create-form.md"
  derived-by: []
  verifies: []
  verified-by: []
  references: []
  defers: []
  deferred-by: []
---

# Native GUI の Job 作成フォーム設計 (Issue #458)

## 概要

desktop root Tabs の 4 番目に Job 作成フォームを追加し、ruviform Input の submit を
`AlGuiService` 側 draft へ集約して `al.job.run` を起動する。job 終端では runtime の
terminal receipt と finished job event を相関し、作成された永続 JobId を `selected_job` へ
adopt する。

## 1. pin 検証

`Cargo.lock` の ruviform resolved SHA は `60519d022002566c737d53eb7994baef61b3cd4f`。
この pin の `ruviform-ui-gpui/src/render.rs` は `InputEditor` と
`ComponentSpec::Input` の render を持ち、Enter 押下を `ViewHost::submit_input` へ送る。
したがって pin bump は不要で、本 slice では ruviform・gpui・`Cargo.lock` を変更しない。

## 2. command 語彙と draft 集約

ruviform `InputSpec` は 1 submit で 1 param の `CommandIntent::Action` しか発行しない。
form batching が無いため、input key は送信先フィールドを表す安定な識別子にする。

| control key | action | params | 意味 |
| --- | --- | --- | --- |
| `job-create-input-<row>-path` | `set-field` | `{value}` | input row の file path |
| `job-create-input-<row>-role` | `set-field` | `{value}` | input row の role |
| `job-create-input-<row>-input_id` | `set-field` | `{value}` | input row の任意 input_id |
| `job-create-stages` | `set-field` | `{value}` | comma-separated stages |
| `job-create-config` | `set-field` | `{value}` | 任意 config path |
| `job-create-add-input` | `add-input` | なし | 空の入力行追加 |
| `job-create-run` | `run` | なし | draft で `al.job.run` |

`set-field` は control key から row/field を復元し、直接 command を送る caller のために
`{row, field, value}` の params fallback も受け付ける。draft 更新に成功した場合だけ
`status: applied` と `input_count` を返す。role・stage・input_id・行番号の不正は
`invalid_params` で拒否し、draft を書き換えない。

stage の解釈は `al_service::parse_stage`、role は `InputRole` の serde vocabulary、
path+role の `JobInput` 解釈は `al_service::parse_input_spec` を使う。GUI 側に第二の
parser を置かない。

## 3. 明示的な既定 stages

stages 欄の空文字は未指定ではなくフォーム既定を意味する。既定は

```text
ingest,locate,cheap_analysis,reference_analysis,expensive_analysis,dataset
```

とし、Export を含めない。これは MVP spec の「Dataset まで+解析系」に合わせた
フォーム既定であり、CLI の `default_stage_kinds`（Export を含む全 pipeline）とは
意図的に異なる。silent default を避けるため、input label と `gui-app-mvp.md` に同じ
語彙で表示・記録する。

## 4. 第二の正本を作らない invariant

入力文字列は renderer 側（GPUI では `InputEditor.text`）と ViewHost の command 発行
状態に一時的に存在する。しかし run 可能かどうかを決める draft の正本は
`AlGuiService::job_create` だけとする。

画面側は次の最小投影だけを持つ。

- `JobCreateProjection.input_count`: 行数。Add input 後に必要な input key を mount するため。
- `JobCreateProjection.validation`: service が返した直近の error。表示専用。

`DesktopSession` は path・role・stages・config の文字列を保持しない。再射影でも入力
component key を変えないため、renderer 内の編集文字列は key 単位で残り、service draft と
同じ入力列を参照する。service draft を画面へ全量複写する設計は取らない。これにより
「 service が正本」「renderer が編集中 text」「session が validation 投影」という三層の
責務を分け、draft の第二正本化を防ぐ。

validation の成功/失敗は service receipt のみが決める。画面は独自に role/stage を解釈
しない。field 更新が成功したら直前の transient error を消し、run/field の error は
次の成功更新まで label に残す。

## 5. run・終端 receipt・selection adoption

`run` は service が `job_create.run_params()` を作り、既存の `al.job.run` op 内部経路へ
そのまま渡す。base_dir 未設定・config 読み出し失敗・input path 不足などは既存 op と同じく
`invalid_params` または job 失敗として扱い、GUI だけの成功を装わない。

runtime は job spawn 直後に ack を返し、worker 終端で同じ command id へ
`status: applied` の terminal receipt を返す。finished job event には永続 `job_id` が
あるが command id は無い。一方 terminal receipt には command id 相関と runtime job 番号
がある。`DesktopSession` は form run command id を保持し、同じ drain 内で

1. terminal receipt `applied` の runtime job 番号を読む
2. 同じ番号の finished job event から永続 `job_id` を読む
3. `selected_job` へ adopt し、timeline を初期化して projection dirty にする

という一段の相関を行う。失敗 receipt では pending 相関だけを破棄し、選択は変えない。
job 終端自体は既存規則どおり projection dirty にする。

## 6. 画面射影

`desktop_screen_with_form` は `base_dir`・`selected_job`・timeline に加えて
`JobCreateProjection` を受け取る。既存 `desktop_screen` / `desktop_screen_with_navigation`
は default projection（1 行・validation なし）へ委譲するため、headless な既存呼び出しは
同じ入口を保つ。`bin/al-desktop.rs` だけが dirty 再射影時に session projection を渡す。

Job 作成 tab は `base_dir` が無くても mount する。run は service が `base_dir` 不足を
validation error として返すため、入力と error 表示の経路を失わない方がよい。
永続層を読む Jobs/Run/Dataset の 3 tab は従来どおり missing base label を出す。

## 7. upstream gap と real-OS lane

`ruviform-ui-test` の semantic scenario `GuiAction` は `Input`（ControlInput gesture）、
`SelectRow`、`SelectTab`、`Invoke` だけで、text を入力して Enter submit する
cross-driver action が無い。したがって form text entry の real-OS parity は consumer 側で
実装できない。upstream `ruviform` issue `1324` に起票し、本 slice では NotRun とする。

real-OS lane では form case を catalog に追加せず、既存 case の非回帰のみを確認する。
これは issue #456 の oracle hardening worker と `tests/common/scenario.rs` /
`src/bin/al-gui-real-scenario.rs` が並行変更中であるためでもある。headless/Fake の Pass は
GUI pass に昇格しない。

## 8. 代替案

| 案 | 内容 | 判断 |
| --- | --- | --- |
| A | form の全入力を ViewHost/画面側 state に保持し、Run 時にまとめて読む | 不採用。driver 固有状態が正本になり、headless/service 経路と検証が分かれる |
| B | ruviform に form batching を足してから実装する | 不採用。pin bump と upstream 契約変更を伴い、本 slice の範囲を超える |
| C | role を dropdown/select component にする | 不採用。ruviform `ComponentSpec` に存在しない。text + service validation で MVP を構成する |
| D | 作成 job を finished job event だけで adopt する | 不採用。event には command 相関がなく、form run 以外の job と区別できない |
| E | `al-service` を変更して form 専用 run を足す | 不採用。既存 `al.job.run` と RunSpec で十分であり、service layer は変更しない |

## 9. リスク

- 複数 run を連続で起動した場合、terminal receipt 順に作成 job が adopt され、同じ
  drain で複数終端が揃ったときは最後の完了が選択に残る。個々の job の進行表示や
  起動取消しの選択 UI は持たない（P3）。
- Add input 後の再射影で input row の key は安定だが、row 削除は無いため index の
  ずれは起きない。削除が必要になった場合は stable row id が要る（非スコープ）。
- validation label は直近 error の transient 表示であり、draft 全体の常時完全な
  診断一覧ではない。run 時の incomplete error が次の field 成功で消えるのは意図的な
  MVP 挙動である（P3）。
- role/stage を free text で入れるため typo は実行前 validation に依存する。dropdown は
  upstream に選択 component が入ってから検討する（非スコープ）。
