---
id: "SPEC-eSNMYqSsiqUlWyjfftTcF"
type: "spec"
status: "approved"
title: "ruviform pin f4d1334e 追従評価（AL#127 pin 追従 slice）"
created: "2026-11-30"
updated: "2026-11-30"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  changes:
    added:
      - type: "file"
        path: "docs/specs/ruviform-f4d1334e-rev-watch.md"
      - type: "file"
        path: "docs/designs/ruviform-f4d1334e-rev-watch.md"
      - type: "file"
        path: "docs/test-specs/ruviform-f4d1334e-rev-watch.md"
      - type: "file"
        path: "evidence/al127/f4d1334e-verification.md"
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
    - "docs/specs/ruviform-36867def-rev-watch.md"
  derives-from:
    - "docs/specs/ruviform-lockfile-source-of-truth.md"
  derived-by: []
  verifies: []
  verified-by:
    - "docs/test-specs/ruviform-f4d1334e-rev-watch.md"
---

# ruviform pin `f4d1334e` 追従評価

## 背景

AL#127 常設 tracker の headless pin 追従 slice。base の audio-lens `origin/main` は `fadd09be1631114f476208099d7e1f2b6dd9990d` で、その lockfile には 25 個の ruviform package が単一 SHA `36867defc8db395768ddf397bfe746466dcb8542` で入っていた。Coordinator が freeze した target candidate は ruviform `f4d1334ef22af7b9781b27166c763512e8b1f44c`（rf#1090 PR #1100 merge commit）である。

Worker 開始時の `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は target candidate と一致し、時刻記録付きの再確認（2026-11-30T13:17:57Z）でも upstream main は `f4d1334ef22af7b9781b27166c763512e8b1f44c` だった。ruviform open PR #1057 は target に含まれず、本 slice の freeze 継続事由にも re-target 事由にもしない。target が upstream main から外れた場合の命名変更や再 target は行わず、Coordinator へ確認する。

## 候補

- 採用 candidate: `f4d1334ef22af7b9781b27166c763512e8b1f44c`
- 旧 pin: `36867defc8db395768ddf397bfe746466dcb8542`
- 評価範囲 `36867def..f4d1334e`: 13 commits・150 files（+27,059/−1,927）。`crates/` は 37 files（+6,152/−416）、docs は 22 files、evidence は 88 files、driver/tooling は 3 files。
- AL lock: 25 個の ruviform package が単一 resolved SHA `f4d1334ef22af7b9781b27166c763512e8b1f44c` に一致する。

## 採用/保留/rollback 判定

- **採用**: `f4d1334e` — pin 一貫性 lane と Windows local/headless の canonical 回帰 lane が exit 0 で、AL 側コード変更は不要だった。実測値は `evidence/al127/f4d1334e-verification.md` に記録する。
- **保留**: なし。
- **rollback 条件**: ruviform 起因の Fail が後続検証で確定した場合、`node tools/update-ruviform-rev.mjs 36867defc8db395768ddf397bfe746466dcb8542` で直前の pin へ復帰する（lockfile-primary のため manifest 変更は不要）。rollback した場合は対象 lane、失敗理由、復帰後結果を evidence に記録する。

## 影響範囲

### `Cargo.lock` / dependency source

`Cargo.lock` の差分は 25 個の ruviform package の git source fragment が `36867def…` から `f4d1334e…` へ更新される変更のみである。`[[package]]` section の追加・削除はなく、無関係な version bump や新規 package の混入はない。`Cargo.toml` は変更していない。

upstream では `ruviform-plugin-core`/`ruviform-plugin-host`/`ruviform-audio-plugin-bridge` の production `src/` が変更されている。これらは AL lock 内にあるが、AL からの direct dependency ではなく、`al-analysis` の dev-dependency `ruviform-audio-test` 経由の transitive compile surface である。`ruviform-plugin-clap`、`ruviform-plugin-vst3`、`ruviform-plugin-export`、`ruviform-plugin-test-clap`、`ruviform-plugin-test-vst3`、virtual audio driver は AL lock 外である。

### rf#1071: offline digest / host provenance / wire v12

`7cc2f843` と `d8b0d334` で、offline render program digest の runtime verification、host provenance query、`PluginProvenance`/instance identity/artifact identity、`Command::QueryProvenance`・`Reply::Provenance`・`WIRE_CAPABILITY_PROVENANCE` を伴う wire v12 が入る。bridge は attach 時に descriptor、artifact、ABI、host mode、adapter revision、instance identity を provenance query と照合し、query 不能や 1 次元の不一致を `Verified` へ投影しない。

AL direct use は 0 件で、AL は offline attestation/plugin boundary を採用しない。`ruviform-plugin-core`、`ruviform-plugin-host`、`ruviform-audio-plugin-bridge` は transitive compile surface として非退行を確認する。

### rf#1072: coordinated capture expiry/echo-mismatch negative evidence と Created boundary

`c6cee58f`、`836c9add`、`15c48c81` で、real-time expiry evidence、echo-mismatch capture fixture evidence、Created boundary の capture 契約確定が入る。`Created` は現行 VST3/CLAP real ABI positive capture scope に含めず、positive cell は `NotApplicable`、real ABI positive scope は `Initialized`/`Activated` とする。L0 fake-plugin positive evidence は real ABI へ転用しない。expiry/echo-mismatch は negative/fail-closed evidence であり、AL capability Pass ではない。

AL direct use は 0 件で、AL は coordinated state capture API を消費しない。state capture API は transitive compile surface として分類する。

### rf#1009: xrun diagnostics / non-notification capture xrun contract

`8fcaa773` と `cd2c0011` で、allocation path、notification registration、timer state、completion/position progression、zero-range derivation skip reason の bounded ETW diagnostics、driver trace/decode evidence、non-notification capture xrun contract docs/evidence が入る。non-notification shared-mode capture では、position/ring/timestamp correlation を壊さず missing frame/drop を deterministic に注入する公開契約がないという upstream 判断を、そのまま positive remediation の成功とは読み替えない。

`drivers/rvf-virtual-audio/`、`tools/virtual-audio-driver/`、virtual audio device/driver 周辺は AL が製品提供しない領域であり、`ruviform-audio-device` は AL lock 外である。AL は driver/device provisioning や xrun remediation を本 slice で採用・検証しない。

### rf#1089: read-only parameter fixture

`9931eb79` で、VST3/CLAP `test_gain` fixture に read-only parameter `ReadOnlyMeter`、typed reject、plan/ledger 非搭乗、writable positive control、rogue event 不変 oracle、target/instance isolation、generation/descriptor 不変性の fixture evidence が入る。`ruviform-plugin-test-vst3`/`ruviform-plugin-test-clap` は AL lock 外なので dependency tree 外 fixture evidence として分類し、AL の parameter API 採用とはみなさない。

### rf#1090: post-attach parameter contract / ParameterSnapshot vocabulary

`456ff18f` で post-attach parameter re-enumeration/removal contract docs、`f4d1334e` で plugin-core の中立語彙として host-owned `CapabilityGeneration`、owned `ParameterSnapshot`、enumeration status、bounded validation、fingerprint、generation/tombstone transition、`ParamWriteRejection::ParamRemoved`、`CapabilityGenerationMismatch` が追加される。rf#1090 commit 自体は wire/host/bridge/adapter/fixture/RT path へ接続しない。wire v12 は rf#1071 provenance query により既に range 内へ入っている。

AL direct use は 0 件で、AL はこの語彙を消費しない。`ruviform-plugin-core` は AL lock 内なので transitive compile 非退行として分類する。

### 残余 docs/evidence 差分

`b2c88e29`、`85a53977`、`121b4f7c` の docs index 更新と、rf#1071/rf#1072/rf#1089/rf#1009 の upstream evidence 更新は、AL production compile surface ではない。upstream evidence の意味分類には使うが、AL の capability Pass や GUI/EXT 受入へ昇格しない。

## AL 利用面

AL の direct use は従来どおり、`crates/al-media/src/ruviform_backend.rs` の `ruviform_audio_core::SampleFormat` map、rf628 oracle の `ruviform_audio_core::SampleRate` と `ruviform_audio_test::{oracle,pcm}` に限定される。最新 worktree での focused grep では、`crates/`、`ui/src`、`tools` に `OfflineRenderScope`、`HostProvenance`、`CoordinatedCapture`、`ParamWriteRejection`、`CapabilityGeneration`、`ParameterSnapshot`、`PluginNode`、`PluginHost`、`save_state`、`restore_state`、`BeginStateCapture`、`CaptureState`、`attach_with_offline_attestation` の direct use は 0 件だった。

補助確認として `cargo tree --locked -p al-analysis -e normal` には `ruviform-audio`/`ruviform-audio-plugin-bridge`/`ruviform-plugin-core`/`ruviform-plugin-host` が現れず、`-e normal,dev` では `ruviform-audio-test` 経由で現れる。したがって plugin/offline/state capture/parameter vocabulary は test dependency 経由の transitive compile surface であり、AL の offline render、plugin capability、parameter API を採用した意味にはしない。

## upstream covering evidence

2026-11-30T13:26:14Z と 13:27:49Z の再クエリでは、target `f4d1334e` exact の upstream `ci` run・`consumer-verify` run は `gh run list --commit` で未観測（`[]`）だった。後から観測できた場合も upstream covering evidence と AL local/headless evidence を分け、ancestor/scratch pin/旧 pin exact の結果を target exact の Pass へ昇格しない。

## 残件

cross-consumer tuple、exact target consumer-verify、interactive Windows real GUI/pixel/OS input/IME、macOS/Linux OS-L1 の統合判定、外部実機/EXT-L3、rf#1071/rf#1072/rf#1090 API の AL 側消費は本 slice の対象外とする。docs index（`docs/**/README.md`）は更新せず、Coordinator が統合時に整備する。
