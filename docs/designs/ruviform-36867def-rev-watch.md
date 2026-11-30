---
id: "DESIGN-ZtXcfoAlWRdRnRZFYQKLuM"
type: "design"
status: "approved"
title: "ruviform 36867def pin 追従の設計"
created: "2026-11-30"
updated: "2026-11-30"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  changes:
    added:
      - type: "file"
        path: "docs/designs/ruviform-36867def-rev-watch.md"
    modified:
      - type: "file"
        path: "Cargo.lock"
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements:
    - "docs/specs/ruviform-36867def-rev-watch.md"
  implemented-by: []
  depends-on:
    - "docs/specs/ruviform-36867def-rev-watch.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/designs/ruviform-ef848f5c-rev-watch.md"
---

# ruviform `36867def` pin 追従の設計

## 方針

lockfile-primary 方式を維持する。manifest に `rev`/`branch`/`tag` を書かず、`node tools/update-ruviform-rev.mjs <sha>` が全 `ruviform-*` package を単一 resolved SHA に原子解決する。`ui/vendor/ruviform/` は `mise run sync-ui-deps` の生成物で、gitignore 済みのため commit しない。

target freeze は開始時の upstream main と一致した `36867defc8db395768ddf397bfe746466dcb8542` に固定する。起稿メモとの差は対象名を変えずに evidence へ記録する。具体的には、base lockfile は `eea9e209` ではなく `ef848f5c` であり、`ef848f5c` は rf#1072 merge commit、target `36867def` はその後の rf#1084 系 head commit である。`697f7377` は target の ancestor なので、起稿時に想定された `36867def..697f7377` の docs-only drift は存在しない。

## 実施手順

1. `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` で upstream main を再解決し、freeze candidate と一致したことを記録する。
2. `node tools/update-ruviform-rev.mjs 36867defc8db395768ddf397bfe746466dcb8542` を実行し、25 個の ruviform package を単一 SHA に更新する。
3. `mise run sync-ui-deps` で `ui/vendor/ruviform` を追随させる。fresh worktree で `ui/node_modules` がなかったため、UI lane 前に `mise run setup-ui` を実行する。
4. `mise exec -- cargo fetch --locked` で locked dependency を fetch する。
5. `mise run check-ruviform-lock`、`mise run check-ruviform-rev`、`mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` を実行し、lockfile-primary・単一 SHA・vendor REV 一致を確認する。
6. canonical 回帰 lane を実行し、結果を `evidence/al127/36867def-verification.md` に記録する。

`tools/`、manifest、CI workflow、`mise.toml` は変更しない。失敗して AL `crates/` の適合が必要になる場合は本 slice の編集範囲外なので、変更前に Coordinator へ確認する。

## 差分の切り分け

指定範囲 `eea9e209..36867def` は 25 commits だが、最初の 9 commits（rf#1015/rf#1070/rf#1071/rf#1017/rf#1072）は base pin `ef848f5c` に既に含まれる。したがって採否判断では次の 2 層を分ける。

1. **再確認層**: `eea9e209..ef848f5c` は前 slice で採用済みの base 差分。API 分類を再確認し、本 slice の新規 risk に二重計上しない。
2. **新規導入層**: `ef848f5c..36867def` は今回 consumer に新たに入る 16 commits。AL lock 内 production diff は `ruviform-audio-plugin-bridge` の capture provenance 付き offline attestation 統合に限定される。

この切り分けは前置きの stale な前提を引き写さないためのものであり、`eea9e209..36867def` 全量を未評価のままにする意味ではない。

## 互換性判断

### lockfile / transitive dependency

`Cargo.lock` の差分は 25 個の ruviform source fragment のみである。`[[package]]` section の追加・削除や無関係な version bump はない。upstream fixture crate の dev-dependency edge は AL lock 外であり、AL dependency shape の変更として採用判断へ繰り上げない。

`ruviform-audio` と plugin chain は `al-analysis` dev-dependency の `ruviform-audio-test` 経由で解決される。normal dependency tree には入らないため、direct production capability の採用ではなく transitive compile 非退行として検証する。

### capture provenance 付き offline attestation

`OfflineRenderScope::capture` と `OfflineRenderEvidenceRef::capture` は positive verification の provenance を固定する追加 field である。positive `Verified` は capability `Declared`、mode `Agreed`、provenance `VerifiedAgreement`、stable non-processing lifecycle boundary、initial state source `CoordinatedCapture`、token outcome `ExactEchoConsumed`、SaveState byte oracle 一致を要求する。byte-only save、host-stable/ad-hoc capture、token reuse/mismatch、unsupported capability は positive evidence へ昇格しない。

この API は direct consumer が struct literal を使う場合には breaking になり得る。ただし AL では direct reference が 0 件であり、AL は offline attestation/plugin boundary を採用しない。compile/test が通れば transitive dependency として採用可能と判断するが、AL の offline render capability を宣言しない。

### capability matrix

`coordinated_state_capture` の L1/Vst3/Clap scoped `Verified` は、ruviform `test_stateful` fixture の明示的 opt-in seam（VST3 `IRvfStateCapture`、CLAP `ruviform.state-capture`）と real ABI harness の測定条件に限定される。`offline_render` の L1 `Verified` も 48 kHz stereo、8192-frame activation/callback、lookahead 64、deterministic gain program 等の scoped baseline に限定され、sub-`max_frames` split や arbitrary plugin を含まない。AL は capability matrix を直接消費しないため、AL の plugin capability Pass へ転用しない。

### OBS consumer oracle wiring

rf#1081 は upstream consumer-verify workflow に AL/SV の OBS oracle lane を追加する。AL 側で workflow/task を変更する必要はない。本 slice で実行する `mise run test al-cli --test obs_noninterference` は AL consumer oracle の candidate 証拠であり、upstream exact consumer-verify、rf#281 acceptance、Synvelis independent result、cross-consumer tuple ではない。

### 依存木外

`ruviform-plugin-export`、CLAP/VST3 adapter、`test_stateful` fixture、offline render harness、input xrun PortCls/WMI trace tooling は AL lock 外、または production compile surface ではない。upstream evidence の意味分類には使うが、AL の capability Pass や GUI/EXT 受入へ昇格しない。

## 新 API の採用/見送り

- capture provenance 付き offline attestation API: 見送り。direct use 0 件、AL 側利用要件なし。transitive compile 非退行のみ確認する。
- coordinated state capture API: 見送り。AL は plugin host/device boundary を提供しない。
- scoped capability matrix 更新: pin 追随として採用。AL capability とはみなさない。
- OBS consumer oracle wiring: upstream workflow の分類として記録。AL 側変更は不要。
- rf#1015/rf#1070/rf#1071/rf#1072 foundation: base で採用済み。再確認し、新規採用とはしない。

## リスク

- `OfflineRenderScope`/`OfflineRenderEvidenceRef` の field 追加は direct struct literal consumer では compile error を起こし得る。AL direct use は 0 件だが、将来採用時は upstream constructor/scope contract に従う。
- upstream scoped `Verified` の文言を fixture 外 plugin や consumer quality に一般化すると誤分類になる。rev-watch では upstream scope を引用しても AL の Pass に昇格しない。
- exact target の upstream consumer-verify は未観測であり、rf#1085 の evidence は古い fixed tuple（ruviform `ef848f5c`）を対象にする。本 PR を cross-consumer exact tuple の証拠にしない。
- local/headless lane の成功は interactive real window、pixel、OS input、実機、macOS/Linux OS-L1 の証拠ではない。
