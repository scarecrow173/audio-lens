# 検証結果: MP4 decode_pcm_bytes error sweep wide domain

基点は `origin/main`（作業開始時、PR #432 merge 後、HEAD
`8eeda7b3`）。検証対象 SHA は implementation/proof commit
（`test(formal)` commit）であり、evidence commit は logs・audit
metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR
head は push 後に PR 本文へ記録する（commit は自身の commit id を
含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定した。slice 選定の
経緯として、coverage matrix の残 Required/NotRun を走査し、
`mp4-pcm-decode-error`（slice21、PR #432）が `unproven_scope` に
明示した「3 frame 以上の (channels,data_len) 組合せへの一般化」を
対象にした。当初は channels{0..7} への拡張も併せて設計したが、
canary の width8 proof が 600 秒 timeout で budget 超過を実測した
ため、data_len 軸のみを frames≤4・data_len≤96 byte へ拡張し、
channels は {0,1,2,3} のまま据え置いた（channels≥4 は residual
として残る）。proof 数・harness 名・group 名・oracle・unwind(48)
は slice21 と同一で、canonical harness 数 228 は変わらない。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2 で実行した。
生ログは `normal-verification.log` に集約した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 151 件を含む全対象テスト |
| `mise run test-formal` | 0 | Pass。formal_containers 8・formal_wav 11・pcm_nan_classification 3 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass |
| `mise exec -- prek run --all-files` | 0 | Pass |

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。
runner は Windows 側 `mise run test-formal-kani` が WSL mirror 内で
実行する。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を
無効化する runner flag はなく、proof の `#[kani::unwind(48)]`
（30 byte reason literal の memcmp 走査が支配的。shape 反復 4・
len 反復 ≤12・accept decode sample 反復 ≤12 より深い）、loop
bound、`kani::assume`、fmt/alloc/IO stub は slice21 と同一。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-decode-error AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-decode-error-wide/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary（channels{0..7}×frames≤4 初版） | not_run | width8 が 600 秒 timeout（budget 超過を実測） | 600013 ms | - |
| canary（縮小 domain 確認: width8+float32） | pass | 2 proofs | 計 431981 ms | max 2444972 KiB |
| canary（pre-mutation、全 6 proofs） | pass | 6 proofs 全件 | 計 1543256 ms | max 4033060 KiB |
| mutation | fail（期待どおり） | 6 proofs 全件 FAILED（reason text assertion） | 計 76176 ms | max 562624 KiB |
| post-revert canonical | pass | 6 proofs 全件 | 計 1686665 ms | max 4037336 KiB |

post-revert canonical lane の verdict は
`kani-post-revert/verdict.json`、raw log は
`kani-post-revert/kani-*.txt` に各 `VERIFICATION:- SUCCESSFUL` が
ある。設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす（最遅は
`integer_error_width24` の 386268 ms、最大 RSS は
`integer_error_width32` の 4037336 KiB ≈ 3.85 GiB で budget の
約 96% と余裕は薄い）。synvelis-gateway の別 Kani job が WSL2
上で CPU を競合しており、wall time は非競合時より膨らんでいる
（RSS は競合の影響をほぼ受けない）。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `decode_pcm_bytes` の
MidSample/MidFrame static reason literal を相互に swap した
（`mutation-mid-frame-reason-swap.diff`）。slice21 と同じ
composition-layer mutation であり、拡張 domain でも oracle が
機能することを実証する。production `pcm_decode_validation` と
`decode_pcm_bytes` の写像に frame 数依存の分岐は存在しないため、
深い frame 境界だけを狙う mutation は構造上存在せず、reason text
照合が本 group の oracle 契約の中核である。

- mutation lane: exit 1、lane verdict `fail`（0 verified / 6 failed）。
- 6 proof 全件が `VERIFICATION:- FAILED`。raw log の assertion は
  `reason == "PCM sample data ends mid-frame"` /
  `reason == "PCM sample data ends mid-sample"` の exact 一致照合。
- mutation raw log: `kani-mutation/`。
- 復元: pre-mutation backup から byte-for-byte 復元し、
  `revert-check.txt` が pre-mutation/mutated/post-revert の mp4.rs
  sha256 を記録する（pre-mutation = post-revert =
  `840d89fbbda4f8da10a5d69af24fc136e4e01fa138e5b5b4f2dc016a8a3fc504`、
  mutated = `ce133d3df5e29505be2a8c27065fa1a675d2822008ce7e0b995af3e97ea4c2d6`）。
  `mp4.rs.before-mutation` は検証済み復元 bytes を保存し、
  mutation diff の再現に使う。revert 後の bytes は fmt-clean で
  変更を受けておらず、post-revert canonical lane がこの bytes を
  そのまま検証した。最終 commit 対象 source の sha256 は
  `tested-source-sha256.txt` に記録する。

post-revert canonical lane は上表のとおり Pass に戻った。

## Production seam と保証範囲

proof harness は production `decode_pcm_bytes` を concrete
`PcmLayout` + concrete data prefix で直接呼び、返り値を独立 oracle
`expected_decode_pcm_validation` の分類と照合する。分類器
`pcm_decode_validation` の全域正しさは既存
`mp4_decode_pcm_validation_bounded_exact` が所有し、本 group は
その分類が production から `MediaError`/`Ok` へ正しく写像される
接続層を所有する。scalar 変換 semantics は既存 scalar/stream-order/
shape-enum proof 群が所有する。

証明範囲は 6 concrete layout（integer width8/16/24/32・float
32/64）× channels{0,1,2,3} × frame 幅由来 bounded data_len 候補
（0..4 frame 相当、最大 96 byte concrete zero data、accept 最大
4 frame）のみに限る。channels≥4・5 frame 以上・任意長 stream・
全 byte domain・symbolic layout field・accept 経路 per-sample wire
value・UnsupportedWidth の `format!` reason text・parser
integration whole-call・multi-chunk materialization・compressed
codec semantics・diagnostics・I/O・allocation・公開 API 全体
no-panic は証明していない。MP4-PCM-EXTRACT-007 Property overall は
引き続き Required/NotRun である。

## Cost comparison

本 group は post-revert 計 1686665 ms / max observed RSS 4037336
KiB。1 proof あたり約 143〜386 秒・約 1.93〜3.85 GiB で、reason
literal の memcmp 走査（unwind 48）と accept decode の concrete
sample 反復（最大 12 sample/accept case、frames≤4 で slice21 の
約 3.3 倍）が支配的 cost である。`integer_error_width32` の
4037336 KiB は 4 GiB budget の約 96% で、同 group 内で最も余裕が
薄い。slice21 post-revert（計 507339 ms・max 1481024 KiB）比で
時間は約 3.3 倍・RSS は約 2.7 倍に増えたが、いずれも budget 内に
収まる。channels{0..7}×frames≤4 の全面拡張は width8 が 600 秒
で timeout し infeasible と実測した（`kani-canary-infeasible/`）。
`cost-comparison.md` の `current_registry_extension` に 6 member
の未計測枠として記録される（selective 実測を assurance-pack
cost へ合算しない既存規則どおり）。

## Coverage matrix

`build-matrix.mjs` で `coverage-matrix.json` / `coverage-matrix.md` /
`cost-comparison.md` を再生成し、`validate-matrix.mjs` が
`canonical=228 local=209 legacy=19 spike_excluded=12 proptest=14
deterministic=23 properties=30` で PASS した（`build-matrix.log`、
`validate-matrix.log`）。`measure-formal-cost-smoke` も exit 0
（`cost-smoke.log`、print-plan のみで Kani 実行なし）。
MP4-PCM-EXTRACT-007 の `overall_verdict` は
「local proof Pass / Property overall NotRun」のまま。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 の channels≥4・5 frame 以上の
  (channels,data_len)・任意長 stream・alphabet 外 byte domain・
  symbolic layout field・accept per-sample wire value・
  UnsupportedWidth `format!` reason text・parser integration
  whole-call: NotRun。
- WAV-PCM-CONV-007 overall・symbolic fmt decode_samples 統合:
  NotRun（slice19 で measured-infeasible 確定済み、再挑戦せず）。
- WAV-ROUNDTRIP-010 arbitrary length/symbolic fmt/whole-call:
  NotRun。
- MP4-PCM-EXTRACT-007 C6 len65+・任意長 Vec・whole parser
  symbolic: NotRun（RSS 予算超過の実測により証明不能確定済み）。
- 未選択 Kani group、legacy timeout proof を含む全件 lane:
  NotRun。この slice の必須検証ではない。
- controlled assurance-pack の現行 member 集合に対する再測定:
  NotRun（`cost_matrix.current_registry_extension` の規則どおり、
  selective 実測を合算しない）。
- branch CI: NotApplicable/NotRun。merge 後の main SHA に対する
  CI 証拠は Coordinator が確認する。
- 統合 CI: NotRun。
- GUI/hardware/audio-device gate: NotApplicable。
- `/usr/bin/time -v`: WSL Ubuntu で利用可能であり、全 Kani proof で
  max RSS を測定した。
