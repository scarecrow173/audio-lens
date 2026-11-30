---
id: "SPEC-daLUDIIQQJcOoCZnGFcerK"
type: "spec"
status: "approved"
title: "ruviform pin 36867def 追従評価（AL#127 pin 追従 slice）"
created: "2026-11-30"
updated: "2026-11-30"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  changes:
    added:
      - type: "file"
        path: "docs/specs/ruviform-36867def-rev-watch.md"
      - type: "file"
        path: "docs/designs/ruviform-36867def-rev-watch.md"
      - type: "file"
        path: "docs/test-specs/ruviform-36867def-rev-watch.md"
      - type: "file"
        path: "evidence/al127/36867def-verification.md"
    modified:
      - type: "file"
        path: "Cargo.lock"
      - type: "file"
        path: "docs/evidence/ruviform-verification.md"
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on: []
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/specs/ruviform-ef848f5c-rev-watch.md"
  derives-from:
    - "docs/specs/ruviform-lockfile-source-of-truth.md"
  derived-by: []
  verifies: []
  verified-by:
    - "docs/test-specs/ruviform-36867def-rev-watch.md"
---

# ruviform pin `36867def` 追従評価

## 背景

AL#127 常設 tracker の headless pin 追従 slice。dispatch 時最新の audio-lens `origin/main` は `97c32cdbe338cf68a1d4fb22bbb6689d6351bc1b` で、その lockfile には 25 個の ruviform package が単一 SHA `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` で入っていた。タスク起稿時の前提は `eea9e2090a23e24dd5cd7a0799b25175c91cad9c` だったが、base は PR #310 まで進行しており、`ef848f5c` は `eea9e209` の descendant である。そのため本 slice では指定どおり `eea9e209..36867def` 全量を再分類しつつ、consumer へ新たに入る差分は `ef848f5c..36867def` として評価する。

Worker 開始時の `git ls-remote`（2026-11-30T04:01:16Z）は upstream ruviform main が `36867defc8db395768ddf397bfe746466dcb8542` であることを示した。target freeze は main と一致し、追加 drift はなかった。タスク起稿メモにあった `36867def..697f7377` drift は実測では成立しない。`697f7377de1abdaa9e2586134d52625aaf9b70e5` は target の ancestor であり、`36867def` は rf#1072 merge commit ではなく rf#1084 系の head commit である。rf#1072 merge commit は base pin `ef848f5c` だった。target 名や branch 名は freeze どおり `36867def` を使い、current main と一致した事実と commit 内容の修正は evidence に記録する。

## 候補

- 採用 candidate: `36867defc8db395768ddf397bfe746466dcb8542`（開始時 upstream main HEAD）
- 旧 pin: `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11`（rf#1072 merge commit。base では既に採用済み）
- 指定評価範囲 `eea9e209..36867def`: 25 commits・275 files（+120,855/−1,647）。`crates/` は 48 files（+11,989/−464）、うち production `src/` は 32 files（+5,382/−386）。docs は 25 files、evidence は 196 files、その他は 6 files。
- 本 slice で新たに consumer へ入る範囲 `ef848f5c..36867def`: 16 commits・179 files（+108,666/−274）。大半は upstream evidence。`crates/` は 21 files（+7,789/−113）、うち production `src/` は 10 files（+2,057/−70）。
- AL lock: 25 個の ruviform package が単一 resolved SHA `36867defc8db395768ddf397bfe746466dcb8542` に一致。

## 採用/保留/rollback 判定

- **採用**: `36867def` — pin 一貫性 lane と Windows local/headless の canonical 回帰 lane が exit 0 で、AL 側コード変更は不要だった。実測値は `evidence/al127/36867def-verification.md` に記録する。
- **保留**: なし。
- **rollback 条件**: ruviform 起因の Fail が後続検証で確定した場合、`node tools/update-ruviform-rev.mjs ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` で直前の pin へ復帰する（lockfile-primary のため manifest 変更は不要）。rollback した場合も対象 lane・失敗理由・復帰後結果を evidence に記録する。

## 影響範囲

### `Cargo.lock` / dependency source

`Cargo.lock` の差分は 25 個の ruviform package の git source fragment が `ef848f5c…` から `36867def…` へ更新される変更のみである。`[[package]]` section の追加・削除はなく、無関係な version bump や新規 package の混入はない。`Cargo.toml` は変更していない。

upstream では `ruviform-plugin-test-clap` / `ruviform-plugin-test-vst3` の dev-dependency edge が増えたが、これらは AL lock 25 package に入らない fixture crate であり、AL lock の dependency shape や無関係 package version を変えない。

### base で既に採用済みだった `eea9e209..ef848f5c`

rf#1015、rf#1070、rf#1071、rf#1017、rf#1072 は base pin `ef848f5c` に含まれていた。本 slice では指定範囲の確認のため再分類するが、新規 consumer risk としては扱わない。

- rf#1015: `ruviform-io-wav` の WAV declaration decision boundary/formal proof 整理、`ruviform-audio-core` の `SampleFormat::ALL` additive inventory/private exhaustive-match probe。`ruviform-io-wav` は AL lock 外、`ruviform-audio-core` は AL lock 内。
- rf#1070: `ruviform-plugin-core` に plugin-originated `HostError::PermissionDenied` を additive に追加し、wire version を 9→10。
- rf#1071: `ruviform-audio` の offline capability preflight 抽出、`OfflineRenderSupport::Verified` scoped 意味論、`ruviform-audio-plugin-bridge` の scoped attestation API、`AdapterCapability::offline_render`。
- rf#1017: upstream formal verification 仕様書再構成。AL production compile surface ではない。
- rf#1072: `ruviform-plugin-core` wire v11 state capture vocabulary、`ruviform-plugin-host` propagation、`ruviform-audio-plugin-bridge` の `coordinated_state_capture` capability 次元。

### 本 slice で新たに入る `ef848f5c..36867def`

AL lock 内で production `src/` diff を持つのは `ruviform-audio-plugin-bridge` のみである。`attach.rs`/`cap.rs`/`lib.rs` に capture provenance 付き offline attestation が入る。`ruviform-plugin-host` は test file のみ変更で、production `src/` diff はない。`ruviform-plugin-core` を含む他 23 package には production `src/` diff がない。

- rf#1080/rf#1083: production L1 runner の coordinated state capture pass-through、VST3/CLAP adapter と `test_stateful` fixture の real ABI capture seam。adapter/fixture/export crate は AL lock 外だが、bridge capability matrix は AL lock 内で scoped `Verified` 表記へ更新される。`Verified` は fixture-private opt-in seam と測定条件に限定され、標準 state verb のみの plugin、市販 plugin 一般、AL consumer capability を意味しない。
- rf#1079/rf#1082/rf#1086: real ABI offline render harness、crash/timeout/missing artifact/scope mismatch outcome matrix、capture provenance を含む offline attestation 統合。`OfflineRenderScope` に `capture` field、`OfflineRenderEvidenceRef` に capture evidence field が追加され、positive `Verified` constructor は Agreed capture、VerifiedAgreement provenance、stable lifecycle boundary、CoordinatedCapture source、ExactEchoConsumed、SaveState byte oracle 一致を要求する。struct literal を直接組み立てる consumer では breaking になり得るが、AL direct use は 0 件。
- rf#1081: upstream `consumer-verify.yml` に OBS consumer oracle lane を追加。AudioLens の `observability` / `obs_noninterference` を file probe→run→record する workflow wiring であり、AL repo の CI 契約や mise task は変えない。
- rf#1085: exact tuple oracle evidence の追加。fixed tuple は ruviform `ef848f5c`、audio-lens `6b5c2e6`、synvelis `20088f32` であり、target `36867def` exact や本 PR の tuple 証拠ではない。
- rf#1084/rf#1009 evidence: input xrun PortCls/WMI trace と output underrun 調査の docs/evidence/tooling。AL production compile surface ではない。

### AL 利用面

AL の direct use は従来どおり、`crates/al-media/src/ruviform_backend.rs` の `ruviform_audio_core::SampleFormat` map、rf628 oracle の `ruviform_audio_core::SampleRate` と `ruviform_audio_test::{oracle,pcm}` に限定される。`ruviform_plugin_core`、`ruviform_plugin_host`、`ruviform_audio_plugin_bridge`、`AdapterCapability`、`OfflineRender*`、`BeginStateCapture`、`CaptureState`、`StateCapture`、`PermissionDenied`、`attach_with_offline_attestation`、`SampleFormat::ALL` の direct use は `crates/`/`ui`/`tools` で 0 件だった。

補助確認として `cargo tree --locked -p al-analysis -e normal` には `ruviform-audio`/`ruviform-audio-plugin-bridge`/`ruviform-plugin-core`/`ruviform-plugin-host` が現れず、`-e normal,dev` では `ruviform-audio-test` 経由で現れる。したがって plugin/offline/state capture API は test dependency 経由の transitive compile surface であり、AL の offline render や plugin capability を採用した意味にはしない。

## 依存木外/無差分

`ruviform-io-wav`、`ruviform-plugin-clap`、`ruviform-plugin-vst3`、`ruviform-plugin-test-clap`、`ruviform-plugin-test-vst3`、`ruviform-plugin-export` は AL lock 外の adapter/fixture/runner evidence として分類する。`ruviform-observability`、`ruviform-ui`、`ruviform-ui-test`、`ruviform-ui-gpui`、`ruviform-viz`、`ruviform-numeric`、`ruviform-dsp`、media/io/rt 系には本 range で production `src/` diff がない。

## upstream covering evidence

target `36867def` exact の upstream `ci` run 46342654418 は workflow_dispatch、success で、23/23 jobs success（`ci-summary` を含む）だった。これは upstream covering evidence であり、AL local/headless や統合受入の代用にしない。target exact の upstream `consumer-verify` run は未観測で NotRun/unknown。直近の consumer-verify success run 46298936199 は workflow head `2cd67b18`、fixed ruviform candidate `ef848f5c` の evidence であり、target exact や本 PR の cross-consumer tuple へ昇格しない。

## 残件

cross-consumer tuple、exact target consumer-verify、interactive Windows real GUI/pixel/OS input/IME、macOS/Linux OS-L1 の統合判定、外部実機/EXT-L3、rf#1071/rf#1072 API の AL 側消費は本 slice の対象外とする。docs index（`docs/**/README.md`）は更新せず、Coordinator が統合時に整備する。
