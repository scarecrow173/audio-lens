# 検証結果: MP4 PCM track-inclusion predicate

基点は `e3d39279`（作業開始時の `origin/main`、PR #420 merge 後）。検証対象 SHA は
implementation/proof commit（`test(formal)` commit）であり、evidence commit は
logs・audit metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR head は push 後に
PR 本文へ記録する（commit は自身の commit id を含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定した。slice 選定の経緯として、
len 65..=72 tail-window 延伸の canary/diagnostic 実測（len 65: 5043516 KiB、
len 66: 5161788 KiB、len 72: 5800380 KiB、いずれも 4194304 KiB 予算超過）により
frontier 延伸が閉じていることを確認し、C6 の別残件である pcm_tracks filter の
per-track predicate を対象に切り替えた。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2 で実行した。生ログは
`normal-verification.log` に集約した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 125 件を含む全対象テスト |
| `mise run test-formal` | 0 | Pass。float32 classification 3 件 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass |
| `mise exec -- prek run --all-files` | 0 | Pass（初回は biome が 1 file を整形修正し exit 1、修正後の再実行で Pass） |

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL
mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更して
いない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag
はなく、新規 proof には `#[kani::unwind(10)]`、loop bound、`kani::assume`、
fmt/alloc/IO stub がない。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-track-inclusion AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-track-inclusion-proof/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary（pre-mutation） | pass | `mp4_pcm_track_inclusion_bounded_exact` | 30.293 s | 1182380 KiB |
| mutation | fail（期待どおり） | 同上 | 17.028 s | 1010860 KiB |
| post-revert canonical | pass | 同上 | 26.892 s | 1182224 KiB |

post-revert canonical lane の verdict は `kani-post-revert/verdict.json`、
raw log は `kani-post-revert/kani-mp4_pcm_track_inclusion_bounded_exact.txt` に
`VERIFICATION:- SUCCESSFUL` がある。設計予算の 1 proof 600 秒以内・4 GiB 未満を
満たす。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `pcm_supported_width` の zero
channels/sample_rate guard を `||` から `&&` へ変更した
（`mutation-guard-and.diff`）。capability gate を first-match 結果へ合成する本
proof の対象を直接反転させる mutation であり、診断的 mutation ではない。

- mutation lane: exit 1、lane verdict `fail`。
- `mp4_pcm_track_inclusion_bounded_exact`: `VERIFICATION:- FAILED`、
  `Failed Checks: assertion failed: included == oracle`。
- mutation raw log: `kani-mutation-guard-and/`。
- 復元: byte-for-byte copy `mp4.rs.before-mutation` で復元し、
  `revert-check.txt` が `BYTE-FOR-BYTE IDENTICAL` と 8 file の sha256 一致
  （`mutation-hashes-before.txt` == `mutation-hashes-after.txt`）を記録する。
  mp4.rs sha256: `22b0719460472745a81101f2911b1703dc4e17296aa3cfc262441644759b7dcc`。

post-revert canonical lane は上表のとおり Pass に戻った。

## Production seam と保証範囲

proof harness は production `first_pcm_declaration` と `pcm_supported_width` を
直接呼び、`decode_mp4` の `pcm_tracks` filter が使うのと同じ production 関数の
`is_some_and` 合成を検査する。proof-only implementation で本物の判定を迂回して
いない。filter 式の適用形（`is_some_and` の構文）は seam 合成の再構成であり、
filter 式自体の drift は parser oracle / deterministic test 側の接続条件が担う
（既存 C6 seam proof と同じ限界）。track 列挙、handler 判定、`extract_pcm` gate、
index/entry/layout の同一性、declaration 分類・capability 単体 semantics は
それぞれ既存 proof 群が所有する。

証明範囲は固定 4 entry sound entry 配列の prefix 長 0..=4 における per-track
inclusion predicate に限る。prefix 長 5 以降、任意長 Vec、track 列挙を越える
filter 振る舞い、sample table、PCM extraction/endian conversion/payload decode
semantics、secondary track observation、parser integration whole-call、
compressed codec、diagnostics、I/O、allocation、公開 API 全体 no-panic は
証明していない。

## Cost comparison

本 proof は canary 30.293 s / 1182380 KiB、post-revert 26.892 s / 1182224 KiB。
比較対象として、同じ 4-entry/len≤4 shape の `mp4_first_pcm_selection_bounded_len_exact`
や declaration/capability proof と同程度の cost であり、bounded tail-window 系
（len 64 で約 2.91 GB）とは input domain が異なるため直接の速度比は計算しない。
len 65..=72 延伸試行の canary/diagnostic 実測（RSS 約 4.81〜5.53 GiB 超過）は
[slice 選定の経緯](boundary-analysis.md)に記録した。

## Coverage matrix

`build-matrix.mjs` で `coverage-matrix.json` / `coverage-matrix.md` /
`cost-comparison.md` を再生成し、`validate-matrix.mjs` が
`canonical=179 local=160 legacy=19 spike_excluded=12 proptest=14
deterministic=23 properties=30` で PASS した（`build-matrix.log`、
`validate-matrix.log`）。`measure-formal-cost-smoke` も exit 0
（`cost-smoke.log`）。

## NotRun / Unsupported / NotApplicable

- len 65..=72 tail-window first PCM selection、len 73+、任意長 Vec、whole parser
  symbolic proof: NotRun（len 65..=72 は RSS 予算超過の実測により今回も実装せず）。
- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この slice の
  必須検証ではない。
- controlled assurance-pack の現行 member 集合に対する再測定: NotRun
  （`cost_matrix.current_registry_extension` の規則どおり、selective 実測を合算しない）。
- branch CI: NotApplicable/NotRun。merge 後の main SHA に対する CI 証拠は
  Coordinator が確認する。
- 統合 CI: NotRun。
- GUI/hardware/audio-device gate: NotApplicable。
- `/usr/bin/time -v`: WSL Ubuntu で利用可能であり、全 Kani proof で max RSS を
  測定した。
