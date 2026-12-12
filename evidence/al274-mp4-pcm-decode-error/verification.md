# 検証結果: MP4 decode_pcm_bytes error/accept boundary proofs

基点は `origin/main`（作業開始時、PR #431 merge 後、HEAD
`93c6cf68`）。検証対象 SHA は implementation/proof commit
（`test(formal)` commit）であり、evidence commit は logs・audit
metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR
head は push 後に PR 本文へ記録する（commit は自身の commit id を
含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定した。slice 選定の
経緯として、coverage matrix の残 Required/NotRun を走査し、
`mp4-pcm-decode-shape-enum`（slice20、PR #431）が `unproven_scope`
に明示した「decode_pcm_bytes error 経路の reason text」のうち
static reason を持つ MidSample/MidFrame 分類と accept 境界・
`SampleFormat` label を対象に切り替えた。symbolic fmt・大 shape
grid・C6 len65+ は measured-infeasible/証明不能が確定済みのため
再挑戦していない。

設計は production `decode_pcm_bytes` を concrete `PcmLayout` +
concrete zero byte 列で直接呼び、分類の期待値を既存独立 oracle
`expected_decode_pcm_validation`（u128 剰余・channels==0 明示分岐）
から得て、返り値契約（`Ok` の `samples.len()`/`SampleFormat` label、
`Err(MediaError::Malformed)` の variant と static reason text exact
一致）を照合する。proof-only implementation で本物の判定を迂回
していない。`UnsupportedWidth` は `format!` 構築の solver budget
リスクがあるため domain から除外し `unreachable!` で明示した
（受理判定は `mp4_decode_pcm_validation_bounded_exact` が全域を
所有済み）。

`cargo fmt` の正規化（let-else の行結合、意味変更なし）を lane
実行後に適用したため、post-revert canonical lane は最終 bytes で
再実行した。実測値はすべて最終 proof code に対する結果である。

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
無効化する runner flag はなく、新規 proof には `#[kani::unwind(48)]`
（30 byte reason literal の memcmp 走査が支配的。channels 反復 4・
len 反復 ≤8・accept decode 反復 ≤6 より深い）、loop bound、
`kani::assume`、fmt/alloc/IO stub がない。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-decode-error AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-decode-error/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary（pre-mutation、unwind(12) 初版） | fail | 6 proofs 全件が memcmp unwinding assertion で FAILED | 計 95083 ms | max 561028 KiB |
| canary（unwind(48) 修正版） | pass | 6 proofs 全件 | 計 418348 ms | max 1479724 KiB |
| mutation | fail（期待どおり） | 6 proofs 全件 FAILED（reason text assertion） | 計 67436 ms | max 559928 KiB |
| post-revert canonical | pass | 6 proofs 全件 | 計 507339 ms | max 1481024 KiB |

post-revert canonical lane の verdict は
`kani-post-revert/verdict.json`、raw log は
`kani-post-revert/kani-*.txt` に各 `VERIFICATION:- SUCCESSFUL` が
ある。設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす（最遅は
`float_error_width32` の 143774 ms、最大 RSS は
`integer_error_width32` の 1481024 KiB ≈ 1.41 GiB）。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `decode_pcm_bytes` の
MidSample/MidFrame static reason literal を相互に swap した
（`mutation-mid-frame-reason-swap.diff`）。error 経路の reason text
所有を直接反転させる composition-layer mutation であり、診断的
mutation ではない。

- mutation lane: exit 1、lane verdict `fail`（0 verified / 6 failed）。
- 6 proof 全件が `VERIFICATION:- FAILED`。raw log の assertion は
  `reason == "PCM sample data ends mid-frame"` /
  `reason == "PCM sample data ends mid-sample"` の exact 一致照合。
- mutation raw log: `kani-mutation/`。
- 復元: pre-mutation backup から byte-for-byte 復元し、
  `revert-check.txt` が pre-mutation/mutated/post-revert の mp4.rs
  sha256 を記録する（pre-mutation = post-revert =
  `8711003f04bc427f75ce66abb945d69b187fa11abdb9a88f4ca91d1b277345b4`、
  mutated = `2ddda23d1e4e31261415b81331cd78eb982249849cfe99d65ee7ff665ae34a61`）。
  `mp4.rs.before-mutation` は検証済み復元 bytes を保存し、
  mutation diff の再現に使う。その後の `cargo fmt` 正規化で最終
  bytes の sha256 は `2ef254b6...`（`tested-source-sha256.txt`）。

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
（最大 48 byte concrete zero data）のみに限る。channels≥4・
3 frame 以上・任意長 stream・全 byte domain・symbolic layout
field・accept 経路 per-sample wire value・UnsupportedWidth の
`format!` reason text・parser integration whole-call・multi-chunk
materialization・compressed codec semantics・diagnostics・I/O・
allocation・公開 API 全体 no-panic は証明していない。
MP4-PCM-EXTRACT-007 Property overall は引き続き Required/NotRun
である。

## Cost comparison

本 group は post-revert 計 507339 ms / max observed RSS 1481024
KiB。1 proof あたり約 53〜144 秒・約 0.95〜1.41 GiB で、reason
literal の memcmp 走査（unwind 48）が支配的 cost である。
`mp4-pcm-decode-shape-enum`（計約 359 秒・max 約 0.54 GiB）より
重いが、error 経路の静的文字列照合という別 seam の cost であり、
4 GiB budget・600 秒 timeout 内に収まる。`cost-comparison.md` の
`current_registry_extension` に 6 member の未計測枠として記録される
（selective 実測を assurance-pack cost へ合算しない既存規則どおり）。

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

- MP4-PCM-EXTRACT-007 の channels≥4・3 frame 以上の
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
