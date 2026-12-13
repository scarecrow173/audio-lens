# AL#274 Kani coverage/assurance-cost matrix evidence

対象 Issue: `audio-lens#274`（本 slice は `Refs #274` であり、Issue close ではない）。

WAV-PCM-CONV-007 と WAV-ROUNDTRIP-010 は処理境界適用後の現行判定が Required/NotRun。Windows native の旧 bit 同一性 assertion は Fail のまま証跡に残す。観測された quiet 化は精度変換で許容し、無変換転送で発生すれば不具合と判定する。CBMC の NaN 固定表現の診断は native bit 保存の保証と canonical proof 集計から除外する。[処理境界の判断](../al274-nan-processing-contract/decision.md)・[Kani 診断](../al274-native-kani-float-semantics/verification.md)

2026-12-04 の[assurance 境界判断](../al274-assurance-boundary-decision/decision.md)では、MP4-PCM-EXTRACT-007 の任意長合成に machine-checked theorem と production 対応を求め、Required/NotRun とした。

baseline `origin/main`: `4a1261dd21b77c55e5ee49bdd43edfc1afb98527`。

現行は 247 canonical / 228 local / 19 legacy / spike excluded 12 / 正規 proptest 14 / deterministic regression 23 / Property 30。WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 closeout は proof harness や runner を追加せず、scalar、stream-order、shape enum wide/wider、bounded-length reject、writer stream-order、bounded round-trip の既存 bounded local evidence と、measured-infeasible / deferred / accepted NaN residual / product-contract gap の分類を同期する。C6 bounded-length tail-window first PCM selection の frontier は prefix 長 0..=64 union、track-inclusion predicate は prefix 長 0..=4 のまま（len 65..=72 の singleton-len 拡張は canary/diagnostic で RSS 約 4.81〜5.53 GiB を実測し 4 GiB 予算超過のため未証明のまま）。WAV/MP4/AVI の公開 Float32 接続は固定例 3 件で検証する。現行の base と件数は [coverage matrix](coverage-matrix.json) を参照。

## 目的

本 directory は、PR #306 時点で増えた Media Parser assurance pack を、新規 proof や runner 変更を行わずに Property 起点の coverage matrix と assurance-cost matrix へ正規化した evidence である。`tools/run-formal-kani.mjs` は read-only で解析し、製品コード、proof harness、runner semantics、CI/workflow、proptest/test semantics は変更しない。

## 正本ファイル

- `coverage-matrix.json`: machine-readable matrix の正本。controlled measurement 後は top-level `cost_matrix` もここに保持する。
- `coverage-matrix.md`: `coverage-matrix.json` の人間向け写し。
- `cost-comparison.md`: proof group 別 elapsed/max RSS/選択再実行 cost と比較不能条件。
- `validate-matrix.mjs`: matrix/runner/proptest/spike/evidence path の fail-closed 照合 script。
- `build-matrix.mjs`: 本 slice で matrix を生成した evidence-local generator。runner と既存 evidence を read-only で読み、判断メタデータを固定する。
- `actions.jsonl`: 判断・照合・検証コマンドの時系列記録。
- `ledger.json`: verdict、件数、残件、判断の集約。
- `verification.md`: 必須検証のコマンド、exit code、結果、境界。
- `environment.txt`: OS/toolchain/host 条件。

`coverage-matrix.md` と `cost-comparison.md` は自己完結した要約を持つが、数値の正本は `coverage-matrix.json` と参照先 evidence の `verdict.json` である。

## Matrix schema

`coverage-matrix.json` の schema は `al274-kani-coverage-matrix/v1`。

top-level keys:

- `baseline_origin_main`: matrix を作製した基準 SHA。
- `vocabulary`: requirement state、verdict、assurance kind、canonical classification、residual classification の語彙。
- `counts`: canonical 247、canonical local 228、legacy inventory 19、spike excluded 12、正規 proptest 14、deterministic regression 23、Property 30。初版の記録は 76/57 だった。
- `execution_contract`: registry、選択再実行、assurance pack shape、Daily 集約の実行契約。runner semantics や CI 契約を変更しない。
- `properties`: 30 Property の要求状態、Property-level verdict、Kani/proptest/Lean/Deferred 分担、接続条件、未証明 scope。WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 には `assurance_boundary_closeout` を持たせ、proven bounded local evidence、measured-infeasible、deferred、accepted residual、product-contract gap、Required/NotRun を分ける。
- `harnesses`: 247 canonical harness の row。
- `spike_excluded`: canonical coverage へ混ぜない 12 spike harness。
- `proptest`: 14 正規 proptest。
- `deterministic_regressions`: proptest 数に含めない deterministic regression 23 件。
- `group_costs`: local proof group 別 cost summary。
- `pcm_processing_boundaries`: 処理別の保証範囲、要求状態、verdict、既存証跡または判断根拠。精度変換の NaN 表現に限り Accepted residual を記録する。局所結果は `properties` の overall と独立して扱う。
- `approval_required_decisions`: 既存 Required を弱める再分類。本 slice では空。

各 harness row は少なくとも次を持つ。

- `harness`: runner registry 上の canonical 名。
- `property_ids`: 対応 Property ID。signature/corruption のように跨る場合は複数 ID を持つ。
- `production_subject`: 検証対象の production seam または legacy whole-call 対象。
- `canonical_classification`: `canonical local` / `legacy inventory` / `Deferred` / `retired-candidate` の一意分類。現行 matrix では 228 local、19 legacy inventoryであり、`Deferred`/`retired-candidate` 単独 row はない。
- `requirement_state`: `Required` / `Deferred` / `NotApplicable`。
- `verdict`: `Pass` / `Fail` / `NotRun` / `Unsupported`。timeout、missing environment、exit 0、CI green は Pass にしない。
- `assurance_kind`: `Bounded Exhaustive` / `Property Tested` / `Model` / `None`。Property Tested Pass と Bounded Exhaustive Pass を同一視しない。
- `input_state_domain` / `bound` / `assume_stub`: 入力領域、境界、assume/stub条件。
- `boundary_split`: `Harness`、`Input Domain`、`Boundary` の 3 種別。
- `connection_conditions`: local proof を production integration へ接続するために必要な条件。接続条件が未証明なら Property 全体 Pass にしない。
- `unproven_scope`: 未証明範囲。dynamic arbitrary length、parser integration、公開 API 全体 no-panic、diagnostics、I/O、allocation は local proof Pass に含めない。
- `mutation_evidence`: mutation の検出状態と evidence path。
- `rerun_group`: local proof の選択再実行 group。legacy inventory には付けない。
- `evidence_path`: verdict の根拠 path。
- `cost`: proof elapsed/max RSS、group rerun cost、comparability。timeoutを完了コストにしない。

## 語彙と判断規則

1. 要求状態と verdict は別軸である。Required でも未実走なら `NotRun`。
2. local proof row の `Pass` は、その row に書いた input domain、bound、assume/stub、boundary内だけの `Bounded Exhaustive` verdict である。
3. Property row の verdict は Property 全体の状態であり、local proof Pass と同義ではない。例えば `MP4-PCM-EXTRACT-007`、AVI stream/movi/time/PCM は local proof Pass でも Property overall NotRun である。`MP4-TABLE-005` は finite-shape local proof の current fresh verdict が proof-cost decomposition 後に Pass へ戻ったため、bounded connection assembly の宣言範囲では Property overall Pass である。historical pre-refactor Pass/cost は current assurance の根拠ではなく、任意長/full integer table と parser whole-call symbolic proof は Deferred のままである。
4. legacy whole-call/end-to-end proof は assurance 計算へ使わない legacy inventory である。timeout evidence を proof 完了コストにしない。
5. `spike_` harness は ablation/solver/stub 比較の実験資産であり、canonical coverage、件数、assurance verdict、cost集計へ混ぜない。
6. `detect_format_signature_rules` は small legacy proof として Pass evidence を持つが、置換 proof とは境界が違うため、新旧の直接速度比には使わない。
7. 既存 Required を弱める再分類は適用しない。必要に見えた場合は `approval_required_decisions` へ分離して適用を保留する。本 slice では該当なし。

## 分類結果

- canonical harness: 247
- canonical local proof: 228（111 group。個別 verdict と evidence は row/group を参照）
- legacy inventory: 19（`detect_format_signature_rules` だけ Pass、残り 18 は timeout/NotRun inventory）
- spike excluded: 12
- 正規 proptest: 14
- deterministic regression: 23（proptest 数に含めない）
- Property: 30

## Execution contract

WAV-FMT-005 と WAV-WRITER-009 は `wav-fmt` / `wav-writer-structure` の各 2 proof を追加した。
境界、mutation、復元、再実行は [WAV slice](../al274-wav-selective-closure/verification.md) を参照する。
AVI-PCM-005 の `avi-pcm-integration` は局所 proof 3 件を追加した。
接続の保証範囲と選択再実行の結果は [AVI slice](../al274-avi-pcm-conversion-proof/verification.md) を参照する。
`cost_matrix.assurance_pack` は現行 106 member controlled pack の実測を保持する。
`current_registry_extension` は測定対象外の追加 member が残る場合だけ NotRun/null を示す optional field であり、完全測定では残さない。
validator は controlled measurement の member集合を現行 registry と照合し、過去の部分集合を現行 pack の cost へ補間しないことを検査する。

- runner registry は `tools/run-formal-kani.mjs` の `HARNESSES` が正本であり、本 matrix は read-only で照合する。
- `AL_KANI_HARNESS_GROUP` / `AL_KANI_HARNESSES` は選択再実行の入口である。group と subset は排他、unknown harness は fail-closed `not_run`。
- Required assurance pack は local proof group で選択再実行する。legacy inventory は Required assurance 計算に入れない。
- `assurance-pack` は legacy inventory を除く canonical local proof を 1 lane で選択する cost measurement 用 alias である。matrix row の `rerun_group` ではない。
- 未指定の全件 lane は現行 runner semantics 上 247 件を逐次実行し、legacy timeout を含む。したがって全件 lane の非ゼロ/timeoutを assurance pack の Fail と読み替えない。
- Daily Full CI への集約は design contract として管理する。選択 group の登録は既存の runner と CI の実行契約に従う。

## Validation

正規コマンド:

```sh
mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs
```

期待結果:

```text
validate-matrix: PASS canonical=247 local=228 legacy=19 spike_excluded=12 proptest=14 deterministic=23 properties=30
```

script は runner registry、group membership、matrix Property ID、canonical 247 harness の網羅、spike exclusion、正規 proptest inventory、evidence path existence、unknown harness、matrix 漏れ、重複、canonical local proof の Pass mutation evidence、controlled cost measurement の member 集合、WAV closeout 分類と `unproven_scope`/`deferred_scope` の一致を fail-closed に検査する。`tools/run-formal-kani.mjs` と formal test file は read-only で解析する。
