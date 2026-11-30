---
id: "DESIGN-ePSeRjqQjfccNtLIYTkSu"
type: "design"
status: "approved"
title: "ruviform f4d1334e pin 追従の設計"
created: "2026-11-30"
updated: "2026-11-30"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  changes:
    added:
      - type: "file"
        path: "docs/designs/ruviform-f4d1334e-rev-watch.md"
    modified:
      - type: "file"
        path: "Cargo.lock"
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements:
    - "docs/specs/ruviform-f4d1334e-rev-watch.md"
  implemented-by: []
  depends-on:
    - "docs/specs/ruviform-f4d1334e-rev-watch.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/designs/ruviform-36867def-rev-watch.md"
---

# ruviform `f4d1334e` pin 追従の設計

## 方針

lockfile-primary 方式を維持する。manifest に `rev`/`branch`/`tag` を書かず、`node tools/update-ruviform-rev.mjs <sha>` が全 `ruviform-*` package を単一 resolved SHA に原子解決する。`ui/vendor/ruviform/` は `mise run sync-ui-deps` の生成物で、gitignore 済みのため commit しない。

target freeze は `f4d1334ef22af7b9781b27166c763512e8b1f44c` に固定する。upstream main が target と一致することを開始時と最終確認時に再解決する。1 SHA でも異なる場合は、差分が docs/evidence-only に見えても Worker は freeze 継続・re-target・命名変更を自己承認せず Coordinator へ確認する。base は audio-lens `origin/main` `fadd09be1631114f476208099d7e1f2b6dd9990d` とし、base drift 時も勝手に rebase/merge しない。

## 実施手順

1. `git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` で upstream main を再解決し、freeze candidate と一致したことを記録する。
2. `node tools/update-ruviform-rev.mjs f4d1334ef22af7b9781b27166c763512e8b1f44c` を実行し、25 個の ruviform package を単一 SHA に更新する。
3. `mise run sync-ui-deps` で `ui/vendor/ruviform` を追随させる。fresh worktree で `ui/node_modules` がなかったため、UI lane 前に `mise run setup-ui` を実行する。
4. `mise exec -- cargo fetch --locked` で locked dependency を fetch する。
5. `mise run check-ruviform-lock`、`mise run check-ruviform-rev`、`mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` を実行し、lockfile-primary・単一 SHA・vendor REV 一致を確認する。
6. canonical 回帰 lane を実行し、結果を `evidence/al127/f4d1334e-verification.md` に記録する。

`tools/`、manifest、CI workflow、`mise.toml`、`crates/` は変更しない。失敗して AL `crates/` の適合が必要になる場合は本 slice の編集範囲外なので、変更前に Coordinator へ確認する。

## 差分の切り分け

評価範囲は `36867def..f4d1334e` の 13 commits だけである。base で既に採用済みの rf#1072 foundation や rf#1084 系 evidence を再採用しない。今回の切り分けは次の 3 層で行う。

1. **AL lock 内 transitive compile surface**: `ruviform-plugin-core`、`ruviform-plugin-host`、`ruviform-audio-plugin-bridge` の production `src/` diff。AL direct use はないが、dev-dependency `ruviform-audio-test` 経由で compile されるため非退行を確認する。
2. **AL lock 外 adapter/fixture/driver evidence**: `ruviform-plugin-clap`、`ruviform-plugin-vst3`、`ruviform-plugin-export`、`ruviform-plugin-test-clap`、`ruviform-plugin-test-vst3`、virtual audio driver/tooling。upstream evidence の意味は記録するが、AL dependency shape や capability には繰り上げない。
3. **docs/evidence-only**: upstream docs index、spec/design/test-spec、evidence artifact。分類と意味境界の記録には使うが、AL の Pass 根拠にはしない。

## 互換性判断

### lockfile / transitive dependency

`Cargo.lock` の差分は 25 個の ruviform source fragment のみである。`[[package]]` section の追加・削除や無関係な version bump はない。upstream fixture crate の変更は AL lock 外であり、AL dependency shape の変更として採用判断へ繰り上げない。

`ruviform-audio` と plugin chain は `al-analysis` dev-dependency の `ruviform-audio-test` 経由で解決される。normal dependency tree には入らないため、direct production capability の採用ではなく transitive compile 非退行として検証する。

### rf#1071 provenance query / wire v12

wire v12 は `QueryProvenance` verb、`Provenance` reply、`WIRE_CAPABILITY_PROVENANCE` bit、bounded owned provenance encoding を追加する。bridge は scoped attestation の positive projection を provenance query へ結び付け、descriptor/artifact/ABI/host mode/adapter revision/instance identity の不一致を fail-closed にする。

この変更は host/wire vocabulary の additive bump だが、AL は plugin host boundary を direct use しない。AL 側で API 適合を行わず compile/test が通るなら transitive dependency として採用可能と判断する。AL の offline render capability や plugin ABI 能力を宣言しない。

### rf#1072 negative evidence / Created boundary

real-time expiry と echo-mismatch は、token 失効と成功 echo mismatch を成功へ昇格しない negative/fail-closed evidence である。`Created` positive cell は現行 VST3/CLAP real ABI scope では `NotApplicable` であり、`Initialized`/`Activated` evidence から転用しない。AL は state capture API を消費しないため、upstream の negative evidence を AL capability Pass へ読み替えない。

### rf#1009 xrun contract

non-notification shared-mode capture では、公開契約を保った deterministic positive overflow 注入が成立しないという upstream 判断を分類する。content gap negative case の frame quantum 移行は後続 implementation slice であり、本 slice で driver/device provisioning や remediation を採用しない。driver diagnostics は cause-isolation evidence であって Pass/Fail oracle ではない。

### rf#1089 / rf#1090 parameter vocabulary

read-only fixture は AL lock 外の fixture evidence である。`ParameterSnapshot` vocabulary は AL lock 内 `ruviform-plugin-core` に入るが、wire/host/bridge/adapter/fixture/RT path への接続は後続 upstream slice で、AL direct use もない。したがって本 slice では transitive compile 非退行だけを確認し、AL の parameter API や capability generation 契約を採用しない。

## 新 API の採用/見送り

- offline attestation/host provenance API: 見送り。direct use 0 件、AL 側利用要件なし。transitive compile 非退行のみ確認する。
- coordinated state capture API: 見送り。AL は plugin host/device boundary を提供しない。
- virtual audio xrun diagnostics/contract: 採用しない。driver/device provisioning は AL の製品提供領域外であり、意味分類だけを記録する。
- read-only parameter fixture: AL lock 外 evidence として分類。AL の parameter API 採用とはみなさない。
- `ParameterSnapshot` vocabulary: pin 追随として compile 非退行を確認するが、AL 側消費は見送る。

## リスク

- wire v12 bump は out-of-process plugin host boundary の互換性に関わる。AL は direct use しないが、将来採用時は upstream capability negotiation と defined `Unsupported` の意味を消費側で再確認する。
- `HostCommand`/`HostReply`/`ParamWriteRejection` への variant 追加は `#[non_exhaustive]` 契約を前提にする。AL direct use がないため現時点では compile 影響を限定できるが、将来 direct consume する場合は wildcard arm と typed reject の分岐を確認する。
- upstream scoped evidence の文言を fixture 外 plugin、driver positive remediation、consumer quality に一般化すると誤分類になる。rev-watch では upstream scope を引用しても AL の Pass に昇格しない。
- exact target の upstream `ci`/`consumer-verify` は調査時点で未観測であり、AL local/headless lane を upstream covering CI や cross-consumer tuple の代用にしない。
- local/headless lane の成功は interactive real window、pixel、OS input、実機、macOS/Linux OS-L1 の証拠ではない。
