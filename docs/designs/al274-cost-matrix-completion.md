---
id: "DESIGN-al274CostMatrixCompletion"
type: "design"
status: "draft"
title: "Issue #274 controlled assurance-pack cost matrix completion の設計"
created: "2026-12-03"
updated: "2026-12-03"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/274"
  changes:
    added:
      - type: "doc"
        path: "docs/designs/al274-cost-matrix-completion.md"
      - type: "dir"
        path: "evidence/al274-cost-matrix-completion/"
    modified:
      - type: "file"
        path: "tools/run-formal-kani.mjs"
      - type: "file"
        path: "tools/measure-formal-cost.mjs"
      - type: "file"
        path: "mise.toml"
      - type: "dir"
        path: "evidence/al274-kani-coverage-matrix/"
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements:
    - "docs/specs/al274-cost-matrix-completion.md"
  implemented-by: []
  depends-on:
    - "docs/specs/al274-cost-matrix-completion.md"
    - "evidence/al274-kani-coverage-matrix/cost-matrix-design.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/designs/al274-formal-verification-boundary.md"
  refines: []
  refined-by: []
  derives-from:
    - "POLICIES.md"
  derived-by: []
  verifies: []
  verified-by:
    - "docs/test-specs/al274-cost-matrix-completion.md"
  references:
    - "evidence/al274-kani-coverage-matrix/coverage-matrix.json"
    - "evidence/al274-cost-matrix-completion/cost-measurement.json"
  defers: []
  deferred-by: []
---

# Issue #274 controlled assurance-pack cost matrix completion の設計

## Context

当初の coverage matrix は 85 件の canonical local proof を 34 の rerun group に分類し、現行は 106 件を 46 group に分類して、group ごとの verdict、elapsed、max RSS を保持する。しかし各 group は別々の日付、cache 状態、lane boundary で実行された。closeout evaluation が要求したのは、legacy inventory を除く Required local proof を同一条件で選択した controlled assurance-pack lane の実測である。

この設計は proof の意味論を変えない。変更は runner の選択 alias、proof ごとの timestamp、cost measurement tool、matrix/evidence の集約だけである。production parser/decoder、入力領域、oracle、既存 verdict は変更しない。

## Measurement unit

assurance pack の member は、coverage matrix で `canonical_classification = "canonical local"` かつ `requirement_state = "Required"` の harness である。現行 baseline では 106 件である（当初の controlled measurement 設計時は 85 件だった）。runner 側では `HARNESS_GROUPS` の宣言順に flatten し、harness 名で dedupe する。選択 alias は `assurance-pack` とする。

`assurance-pack` は rerun group ではない。matrix row の `rerun_group` には書かず、既存 group membership を変更しない。未指定の全件 lane は従来どおり legacy inventory を含む 125 件の運用確認である。全件 lane と assurance pack を同義にしない。

## Data shape

cost measurement の正本は `evidence/al274-cost-matrix-completion/cost-measurement.json` とする。schema は `al274-cost-matrix-completion/v1`。

- `run`: `run_id`、SHA、branch、lockfile hash、runner revision、measurement tool revision、command、selection order、lane、OS/arch、WSL/native 環境、Rust/Kani/CBMC 版、profile/features、parallelism、timeout、memory limit、cache 条件、lane wall time、runner verdict、evidence path。
- `attempts[]`: `(run_id, member_id, attempt_index)`、Property ID、検証対象、assurance kind、domain/bound/assume/stub、requirement state、verdict、失敗分類、開始/終了時刻、elapsed、max RSS、RSS 測定方法、raw evidence path。
- `aggregates.assurance_pack`: selected member、missing/extra attempt、verdict breakdown、observed elapsed、completed proof cost、lane wall time、max RSS、RSS 欠測、lane process tree peak RSS の欠測理由。
- `aggregates.properties[]`: Property ごとの selected member、missing member、verdict breakdown、observed elapsed、completed proof cost、RSS 欠測、Property overall verdict、未計測の assurance。
- `rerun_scenarios[]`: 変更対象、影響 Property、選択規則、選択 member、予想 cost、未実施の lane wall time。
- `comparisons[]`: 比較対象、保証差、環境差、`comparable` / `partial` / `not-comparable`、理由、観測値。

`null` は未計測または不完全を示す。欠測を 0 や別 lane の値で埋めない。

## Execution procedure

1. `tools/measure-formal-cost.mjs --print-plan` が runner と coverage matrix を read-only で照合する。assurance pack が canonical local rows と一致し、legacy inventory を含まないことを確認する。
2. `mise run measure-formal-cost` が環境情報と cache 観測を記録する。
3. 同じ tool が `AL_KANI_HARNESS_GROUP=assurance-pack` と `AL_KANI_LOG_DIR` を設定し、`mise run test-formal-kani` を 1 回実行する。
4. runner は proof を逐次実行する。各 proof の raw output、verdict JSON、開始/終了時刻、elapsed、max RSS を残す。
5. measurement tool は lane wall time と runner verdict を記録し、失敗、timeout、missing attempt を分類する。runner が途中で止まった場合でも、記録済み attempt と missing attempt を分けて集計する。
6. measurement tool は `cost-measurement.json`、人間向け Markdown、coverage matrix の `cost_matrix`、`cost-comparison.md` の managed section を更新する。
7. 集計 rule や比較 metadata だけを修正する場合は `--reaggregate` が保存済み Run/Attempt を使って Aggregate/Comparison を再生成する。Kani を再実行せず、proof cost を再測定した扱いにしない。

WSL mirror は従来どおり source を再展開し、target directory を保持する。したがって cache は `unknown` とする。target directory の有無と top-level entry 数だけを観測値として記録し、warm/cold と断定しない。

## Aggregation rules

- proof elapsed は同じ run の重複しない attempt だけを足す。
- 全 member が Pass の場合だけ、同じ合計を completed proof cost に入れる。Fail、timeout、missing がある場合は completed proof cost を `null` にする。
- observed attempt elapsed は実測された attempt の経過時間である。timeout を完了時間へ転記しない。
- max RSS は proof ごとの `/usr/bin/time -v` の観測最大値である。lane process tree peak RSS ではない。lane peak は測定しない限り `null`。
- Property aggregate は member_id で dedupe する。複数 Property に跨る proof は各 Property view に現れるが、assurance pack では一度だけ数える。Property 同士の cost を合計しない。
- proptest、接続条件、Deferred、legacy whole-call proof は controlled Kani lane の cost に含めない。

## Rerun scenario

初回 scenario は `rerun-mp4-extract-sample-bytes-v1` とする。対象は `crates/al-media/src/mp4.rs` の `extract_sample_bytes` で、影響 Property は `MP4-PCM-EXTRACT-007`、選択 member は `mp4-pcm-stream-copy` group の 2 proof である。

選択根拠は coverage matrix の `production_subject` が `extract_sample_bytes` であることである。copy order と first-error semantics を変える変更はこの 2 proof を直接再実行する。`append_mp4_sample_bytes` や prefix connection seam へ変更が及ぶ場合は `mp4-pcm-connection` を別 scenario として追加する。今回の scenario に無条件で含めないのは、必要な member だけを選び再実行 cost を抑えるためである。

予想 cost は controlled lane の同 member measured elapsed と max RSS から作る。scenario 自体はまだ実行しないため、lane wall time は `null` とする。controlled laneの wall time を按分しない。

## Comparison decisions

`comparable` は今回も同一 runner、同一環境、同一 lane boundary、同等保証の内部比較に限る。controlled pack と従来 group 集計は proof population が同じでも cache と lane boundary が違うため `partial` とする。member ごとの新旧値も checkout と cache が完全には同じではないため `partial` とする。

legacy whole-call proof との比較は `not-comparable` とする。旧 proof は大半が timeout/NotRun で完了時間と完了時 peak RSS がない。保証範囲も公開 API whole-call/round-trip と narrow local seam で異なる。RSS の測定範囲も違う。速度比やメモリ削減率を計算しない。

## Failure handling

runner verdict が `fail`、`not_run`、missing の場合でも measurement evidence を残す。attempt verdict は `Pass`、`Fail`、`Timeout`、`NotRun` に分類する。runner の verification failure は product defect と model error を区別しない。tool は cause を推測しない。

measurement lane 全体が timeout または process error で終わった場合は、runner verdict を `missing` として exit 1 にする。記録済み attempt は欠測理由とともに残る。未記録 member は missing attempt であり、0 秒や timeout budget で補間しない。

## Verification boundary

この slice は Rust production code を変更しない。それでも task 指定に従い `mise run check al-media` と `mise run lint al-media` を実行する。formal property lane は `mise run test-formal` で確認する。controlled Kani measurement は長時間 lane であり、smoke とは別に 1 回だけ実行する。post-merge CI/Daily は統合検証であり、この slice の local evidence に含めない。
