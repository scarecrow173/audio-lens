---
id: "SPEC-PWbXQpLqdHgEPCAkjGvEZd"
type: "spec"
status: "approved"
title: "ruviform pin ef848f5c 追従評価（AL#127 pin 追従 slice）"
created: "2026-11-29"
updated: "2026-11-29"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  changes:
    added:
      - type: "file"
        path: "docs/specs/ruviform-ef848f5c-rev-watch.md"
      - type: "file"
        path: "docs/designs/ruviform-ef848f5c-rev-watch.md"
      - type: "file"
        path: "docs/test-specs/ruviform-ef848f5c-rev-watch.md"
      - type: "file"
        path: "evidence/al127/ef848f5c-verification.md"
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
    - "docs/specs/ruviform-eea9e209-rev-watch.md"
  derives-from:
    - "docs/specs/ruviform-lockfile-source-of-truth.md"
  derived-by: []
  verifies: []
  verified-by:
    - "docs/test-specs/ruviform-ef848f5c-rev-watch.md"
---

# ruviform pin `ef848f5c` 追従評価

## 背景

AL#127 常設 tracker の headless pin 追従 slice。現行 pin
`eea9e2090a23e24dd5cd7a0799b25175c91cad9c` に対し、Coordinator が freeze
した target candidate `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` への
bump を実施し、差分影響と採用/保留/rollback 判断を記録する。

Worker 開始時の `git ls-remote`（2026-11-29T09:56:51Z）では upstream
ruviform main は `697f7377de1abdaa9e2586134d52625aaf9b70e5` だった。
`ef848f5c..697f7377` は rf#1009 の merge commit 1 件で、変更は
`docs/designs/README.md`、rf#1009 design 2 件、`evidence/rf1009` 1 件の
docs/evidence-only（+380/−7）であることを read-only clone で再確認した。
`crates/`、upstream manifest、依存 edge の差分はない。したがって Coordinator
決定どおり target freeze を `ef848f5c` に維持し、本 slice の採否対象は
candidate freeze SHA とする。`697f7377` 以降の drift は次回 rev-watch の
対象とする。

## 候補

- 採用 candidate: `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11`
  （rf#1072 PR #1076 merge commit。upstream main の direct descendant
  `697f7377` は docs/evidence-only）
- 旧 pin: `eea9e2090a23e24dd5cd7a0799b25175c91cad9c`
- upstream 差分: 9 commits・120 files（+12,361/−1,545）。`crates/` は
  37 files（+4,258/−409）、うち production `src/` は 29 files
  （+3,359/−350）。docs は 13 files、evidence は 68 files、その他は
  agent skill と `mise.toml` の 2 files。upstream crate manifest と
  `Cargo.lock` に差分はない。
- AL lock: 25 個の ruviform package が単一 resolved SHA
  `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` に一致。

## 採用/保留/rollback 判定

- **採用**: `ef848f5c` — pin 一貫性 lane、analysis/service/CLI/GUI の
  check/lint/test、GPUI semantic lane、`al-desktop` Native Build/Link、
  real-headless blocked-probe、pre-commit が全て exit 0。AL 側コード
  変更は不要だった。
- **保留**: なし。
- **rollback 条件**: ruviform 起因の Fail が後続検証で確定した場合、
  `node tools/update-ruviform-rev.mjs
  eea9e2090a23e24dd5cd7a0799b25175c91cad9c` で旧 SHA へ復帰する
  （lockfile-primary のため manifest 変更は不要）。rollback した場合も
  対象 lane・失敗理由・復帰後結果を evidence に記録する。

## 影響範囲

### `Cargo.lock` / dependency source

`Cargo.lock` の差分は 25 個の ruviform package の git source fragment が
`eea9e209…` から `ef848f5c…` へ更新される変更のみである。
`[[package]]` section の追加・削除はなく、無関係な version bump や新規
package の混入はない。upstream crate manifest には差分がない。

### rf#1015: WAV declaration boundary / SampleFormat inventory

rf#1015 系は `ruviform-io-wav` の WAV declaration decision boundary と
formal proof 整理、`ruviform-audio-core` の `SampleFormat::ALL` additive
inventory/private exhaustive-match probeを含む。`ruviform-io-wav` は AL lock
25 package に入らない。`ruviform-audio-core` は AL lock 内だが、`SampleFormat`
enum variant や既存 API の意味を変えるものではない。

AL の production direct use は `crates/al-media/src/ruviform_backend.rs` の
`ruviform_audio_core::SampleFormat` map で、未知 variant を `_ => Other`
へ落とす既存の非 exhaustive な扱いがある。`SampleFormat::ALL` の direct use
は 0 件で、AL 側適合変更は不要である。upstream formal proof を AL の
formal proof の代用にはしない。

### rf#1070: plugin state permission denial / wire v10

rf#1070 は `ruviform-plugin-core` に plugin-originated の
`HostError::PermissionDenied` を additive に追加し、wire version を 9 から
10 へ進める。byte-only save/restore の default `Unsupported` は維持される。
`ruviform-plugin-clap`/`ruviform-plugin-vst3`/`ruviform-plugin-test-*` の
adapter/fixture propagation evidence を含むが、これらは AL lock 外である。

AL lock 内では `ruviform-plugin-core` と `ruviform-plugin-host` が
`al-analysis` dev-dependency の `ruviform-audio-test` 経由で transitive
compile surface に入る（normal dependency tree には入らない）。AL
`crates/`/`ui`/`tools` で `ruviform_plugin_core`、`ruviform_plugin_host`、
`HostError`、`PermissionDenied` の direct use は 0 件であり、consumer 適合
変更は不要である。

### rf#1071: scoped offline render attestation

rf#1071 は `ruviform-audio` の offline capability preflight 抽出と
`OfflineRenderSupport::Verified` の scoped 意味論、`ruviform-audio-plugin-
bridge` の scoped `OfflineRenderAttestation` 群と
`attach_with_offline_attestation`、capability matrix の `offline_render`
独立次元を追加する。`AdapterCapability` public struct への field 追加は
struct literal を直接組み立てる consumer には breaking になり得るが、AL の
direct reference は 0 件である。

upstream evidence でも real ABI positive harness、deterministic stateful
oracle、block split proof、failure matrix は residual NotRun であり、全
backend の `offline_render` は `Unknown` とされている。AL は offline
attestation/plugin boundary を採用せず、transitive compile 非退行として
扱う。型だけの synthetic projection を offline render capability Pass と
みなさない。

### rf#1017: formal verification documentation restructuring

rf#1017 は upstream の formal verification 仕様書再構成であり、AL
production compile surface ではない。upstream evidence/CI の意味境界を
読み違えないよう docs/evidence 差分として分類する。AL 固有 WAV/MP4/AVI
formal property suites は `mise run test-formal` で独立に確認する。

### rf#1072: coordinated state capture agreement foundation / wire v11

rf#1072（merge commit `ef848f5c`）は `ruviform-plugin-core` に state
capture scope/token/context/mode/capability/outcome/provenance/issuer、
`BeginStateCapture`/`CaptureState` 系の wire vocabulary を追加し、wire
version は 11 になる。`ruviform-plugin-host` command/host/composite/L1
fixture propagation、`ruviform-audio-plugin-bridge` capability matrix に
`coordinated_state_capture` が追加される。

upstream の capability 分類は、L0 fake-plugin foundation が Verified、L1
fixture propagation は Declared、CLAP/VST3 adapter negotiation surface は
Unavailable である。production runner positive pass-through と real ABI
positive coordinated capture evidence は foundation slice では未実装/未実行
と記録されている。AL はこの API を採用・消費しないが、
`ruviform-plugin-core`/`ruviform-plugin-host`/`ruviform-audio-plugin-bridge`
は AL lock 内なので transitive compile surface として確認する。AL の
capability Pass と混同しない。

### production `src/` 差分がないもの / 依存木外

AL lock 内で production `src/` 差分がないものは、少なくとも
`ruviform-audio-analysis`、`ruviform-audio-test`、`ruviform-dsp`、
`ruviform-exec`、`ruviform-graph`、`ruviform-io-avi`、`ruviform-io-file`、
`ruviform-io-symphonia`、`ruviform-math`、`ruviform-media-core`、
`ruviform-media-io`、`ruviform-numeric`、`ruviform-observability`、
`ruviform-rt`、`ruviform-ui`、`ruviform-ui-gpui`、`ruviform-ui-test`、
`ruviform-ui-theme`、`ruviform-video-core`、`ruviform-viz` である。

`ruviform-io-wav`、`ruviform-plugin-clap`、`ruviform-plugin-vst3`、
`ruviform-plugin-test-clap`、`ruviform-plugin-test-vst3` は AL lock 外で
ある。fixture/adapter evidence として分類し、AL の採用条件に繰り上げない。
`ruviform-observability` には candidate range の production diff がない。

## AL direct use と新 API の採用/見送り

- `ruviform_audio_core::SampleFormat`: 既存利用。additive inventory は
  pin 追随として採用し、AL 側変更は不要。
- `ruviform_audio_test::{oracle,pcm}`: rf628 oracle の既存利用。production
  `src/` 差分がなく、AL 側変更は不要。
- offline render attestation、`attach_with_offline_attestation`、
  `AdapterCapability::offline_render`: **見送り**。AL direct use 0 件で、
  real ABI positive evidence も upstream residual NotRun。
- coordinated state capture、`BeginStateCapture`/`CaptureState`、
  `AdapterCapability::coordinated_state_capture`: **見送り**。AL direct
  use 0 件で、AL は plugin host/device boundary を製品機能として提供しない。
- `HostError::PermissionDenied` / wire v10-v11: **pin 追随として採用**。
  AL から direct consumer はなく、transitive compile 非退行として受け入れる。
- `ruviform-io-wav` formal/decision boundary: **NotApplicable**。AL lock 外。
  AL の WAV ingest/formal verification は AL 固有 lane で検証する。
- plugin CLAP/VST3 adapter/test fixture propagation: **NotApplicable**。
  AL lock 外であり、AL の capability 判定へ昇格しない。

## 独立検証

`evidence/al127/ef848f5c-verification.md` に pin 手順、差分実測、canonical
回帰 lane、upstream covering CI、NotRun/Unsupported/Deferred を記録する。
target `ef848f5c` exact の upstream `ci` run と consumer-verify exact run は
本 slice 開始時点では観測できなかった。ancestor `0cd61a31` exact の
upstream `ci` run 46240110193 success（23/23 jobs）は参考証拠であり、
target exact や AL 実 lock 収斂の Pass へ昇格しない。consumer-verify の最新
success 参照は `e3f65016` head の run 46175125070 だが、同じく target exact
ではない。

AL 側の統合検証は merge 後の対象 SHA に対する branch/Daily CI 証拠とし、
本 slice の local/headless lane と混同しない。
