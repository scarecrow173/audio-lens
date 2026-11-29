---
id: "DESIGN-fAUSGsnipiITlgdGIqXeqv"
type: "design"
status: "approved"
title: "ruviform ef848f5c pin 追従の設計"
created: "2026-11-29"
updated: "2026-11-29"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/127"
  changes:
    added:
      - type: "file"
        path: "docs/designs/ruviform-ef848f5c-rev-watch.md"
    modified:
      - type: "file"
        path: "Cargo.lock"
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements:
    - "docs/specs/ruviform-ef848f5c-rev-watch.md"
  implemented-by: []
  depends-on:
    - "docs/specs/ruviform-ef848f5c-rev-watch.md"
  blocks: []
  supersedes: []
  superseded-by: []
  related:
    - "docs/designs/ruviform-eea9e209-rev-watch.md"
---

# ruviform `ef848f5c` pin 追従の設計

## 方針

lockfile-primary 方式を維持する。manifest に `rev`/`branch`/`tag` を書かず、
`node tools/update-ruviform-rev.mjs <sha>` が全 `ruviform-*` package を単一
resolved SHA に原子解決する。失敗時は lockfile を変更しない fail-closed
契約を維持する。`ui/vendor/ruviform/` は `mise run sync-ui-deps` の生成物で、
gitignore 済みのため commit しない。

本 slice では candidate freeze 後の upstream drift を追いかけない。Worker
開始時の upstream main は `697f7377de1abdaa9e2586134d52625aaf9b70e5` だが、
`ef848f5c..697f7377` が rf#1009 の docs/evidence-only diff であることを
read-only clone で再確認したため、Coordinator 決定どおり
`ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` を評価対象に固定する。対象を
固定することで、検証中に採否対象が動くことを防ぐ。

## 実施手順

1. `git ls-remote https://github.com/scarecrow173/ruviform.git
   refs/heads/main` で upstream main を再解決し、freeze candidate との差を
   記録する。docs/evidence-only drift 以外があれば命名を変えず Coordinator
   へ確認する。
2. `node tools/update-ruviform-rev.mjs
   ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` を実行し、25 個の
   ruviform package を単一 SHA に更新する。
3. `mise run sync-ui-deps` で `ui/vendor/ruviform` を追随させ、
   `ui/vendor/ruviform/REV` が candidate と一致することを確認する。
   vendor は生成物なので commit しない。
4. `mise exec -- cargo fetch --locked` で locked dependency を fetch する。
5. `mise run check-ruviform-lock`、`mise run check-ruviform-rev`、
   `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` を
   実行し、lockfile-primary・単一 SHA・vendor REV 一致を確認する。
6. canonical 回帰 lane を実行し、結果を
   `evidence/al127/ef848f5c-verification.md` に記録する。

`tools/` の pin 手順スクリプト自体は変更しない。現行の案内文と fail-closed
契約は本 slice の手順と一致している。

## 互換性判断

### lockfile / transitive dependency

`Cargo.lock` の差分は 25 個の ruviform source fragment のみである。
`[[package]]` section の追加・削除はなく、無関係な version bump はない。
upstream crate manifest diff もないため、本 slice では dependency shape の
変化を採用判断へ繰り上げない。

AL lock 内で upstream production `src/` diff を持つのは
`ruviform-audio-core`、`ruviform-audio`、
`ruviform-audio-plugin-bridge`、`ruviform-plugin-core`、
`ruviform-plugin-host` である。ただし `ruviform-audio` と plugin chain は
`al-analysis` dev-dependency の `ruviform-audio-test` 経由で解決され、
`cargo tree -p al-analysis -e normal` では現れない。AL direct use は
`ruviform_audio_core::SampleFormat` map と dev/test の rf628 oracle に限定
されるため、plugin/offline/state capture API は test dependency 経由の
transitive compile surface として扱う。

### SampleFormat inventory

`SampleFormat::ALL` は additive inventory metadata であり、enum variant の
意味や既存 constructor/method を変更しない。AL の `sample_format` map は
`F::U8` など既知 variant を個別に map し、未知 variant を `_ => Other` に
落とす。inventory 追加は direct break を起こさない。将来 AL が exhaustive
inventory を使う場合は、upstream enum が non-exhaustive であることと、
AL 側 `Other` の意味を分離して設計する。

### offline render attestation

`OfflineRenderSupport::Verified` の scoped 意味論と
`OfflineRenderAttestation` 群は、plugin instance 条件に結び付く証拠モデルで
ある。`AdapterCapability` の `offline_render` は independent dimension であり、
state save/restore Verified から昇格しない。upstream でも real ABI positive
harness は residual NotRun で、全 backend `Unknown` が正直な値とされている。

AL は offline render driver、plugin bridge、plugin host boundary を直接
消費しない。struct literal breaking の可能性は direct reference 0 件のため
顕在化しない。compile が通れば transitive dependency として採用可能と
判断するが、AL の offline render 能力を宣言しない。

### permission denial / coordinated state capture

`HostError::PermissionDenied` は plugin-originated refusal の additive error
vocabulary であり、host/OS/filesystem permission failure と区別される。
state capture agreement は token/provenance を持つ host-mediated contract で、
wire v11 の `BeginStateCapture`/`CaptureState` によって伝播する。byte-only
save/restore は agreement へ自動昇格しない。

upstream capability matrix は L0 fake-plugin foundation Verified、L1 fixture
propagation Declared、CLAP/VST3 Unavailable である。これは upstream の
foundation 分類であり、AL の plugin capability ではない。AL は direct use
0 件で採用しないため、consumer 適合コードは不要である。

### 依存木外

`ruviform-io-wav` の WAV decision boundary/formal proof、CLAP/VST3 adapter、
plugin test fixture propagation は AL lock 外、または AL dependency tree の
直接対象外である。本 slice では採用条件にしない。AL 固有 WAV ingest と
formal property suites は `mise run test-formal` で確認し、upstream proof を
転用しない。

## 新 API の採用/見送り

- `SampleFormat::ALL`: 見送り（既存 map は非 exhaustive を維持）。
- offline render attestation API: 見送り。AL 側利用要件がなく、real ABI
  positive evidence も upstream residual NotRun。
- coordinated state capture API: 見送り。AL は plugin host/device boundary
  を提供しない。
- permission denial / wire v10-v11: pin 追随として採用。AL 側変更は不要。
- `ruviform-io-wav` decision boundary/formal proof、plugin adapter/test
  fixture propagation: NotApplicable。AL lock 外として記録する。

## リスク

- `AdapterCapability` への field 追加は struct literal を直接組み立てる
  consumer では compile error を起こしうる。AL では direct use がなく
  compile/test は非回帰だったが、将来 plugin bridge capability matrix を
  消費する場合は struct update ではなく upstream constructor/matrix accessor
  の契約を確認する。
- upstream `ci`/`consumer-verify` の exact target run は未観測であり、
  ancestor/scratch pin の success を target exact の Pass に昇格できない。
- local/headless lane の成功は interactive real window、pixel、OS input、
  実機、macOS/Linux OS-L1 の証拠ではない。
- cross-consumer tuple、Synvelis 側収斂、exact consumer-verify、interactive
  real GUI-L2、EXT-L3 は本 slice の残件である。
