# 検証結果: MP4 PCM first selection bounded-length-64 tail-window

基点は `bf378c6f`（PR #419 merge 済みの `origin/main` HEAD）。検証済み implementation/proof head は本 slice の `test(formal)` commit であり、後続 commit は evidence log、audit metadata、参照補完だけを追加する。implementation/proof boundary は変更していない。tested source inputs の SHA-256 は [tested-source-sha256.txt](tested-source-sha256.txt)、artifact manifest は [audit-trail.json](audit-trail.json) に記録する。audit manifest は committed Git blob bytes の lowercase hex SHA-256 を使い、commit が自分自身の commit id を内容へ含められないため exact final PR head は PR 本文へ記録する。

[境界分析](boundary-analysis.md) を実装前に確定した。対象は MP4-PCM-EXTRACT-007 C6 の sample-description scan frontier で、production `first_pcm_declaration` が固定配列の prefix 長 57..=64（first-match position 56..=63）を declaration order どおり処理することを独立 oracle と照合する。prefix 長 0..=56 と first-match position 0..=55 は既存 bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21..=56 tail-window proof の所有領域であり、8 proof の union で prefix 長 0..=64 の全振る舞いを覆う Input Domain 分割である。MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。

実装は len56-tail と同じ singleton-len 分割をそのまま frontier へ延長した。`mp4_first_pcm_selection_bounded_len57_tail_exact` は固定 57 entry 配列（positions 0..=55 concrete 非 PCM filler、position 56 symbolic）で prefix 長 57（singleton）、len58..=64 proof は同型で固定 58..=64 entry 配列の prefix 長 58..=64（各 singleton）を所有する。len N で first-match position N-2 以下の入力は scan がその位置で止まるため len N-1 以下の proof の witness と同じ出力を与え、position N-1 のみが本 proof 固有の frontier である。`#[kani::unwind(60..=67)]` は scan・独立 oracle の prefix 照合 loop（各々高々 57..=64 iteration）と fixed 4-byte fourcc 比較を覆う structural bound である。oracle・契約は弱めていない。cost model（symbolic entry instance 数 = symbolic len case 数 × symbolic position 数が支配項）に従い singleton-len × symbolic-position-1 の分割を選び、merged len case を試さなかった。8 proof とも post-revert canonical lane で 70.225 s..118.476 s / peak RSS 2487100..2914364 KiB に収まり、1 proof 600 秒・4 GiB 予算に対して十分な余裕がある（len63/len64 は並行 native lane 実行中の計測で diagnostic lane より elapsed が大きいが budget 内）。事前に len64 単独の canary lane（87.711 s / 2914620 KiB、Pass）で最重量 proof の予算内収容を確認してから全 lane を実行した。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2、Node.js v26.12.1 で実行した。raw log は [normal-verification.log](normal-verification.log)。matrix/cost/prek の raw log は [build-matrix.log](build-matrix.log)、[validate-matrix.log](validate-matrix.log)、[cost-smoke.log](cost-smoke.log)、[prek.log](prek.log)。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 151 件、`tests/mp4.rs` 47 件を含む対象 suite |
| `mise run test-formal` | 0 | Pass。`formal_containers` 8 件、`formal_wav` 11 件、`pcm_nan_classification` 3 件 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass。[nodecheck-runner.log](nodecheck-runner.log) |
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical 178 / local 159 / legacy 19 / spike 12 / proptest 14 を生成 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=178 local=159 legacy=19 spike_excluded=12 proptest=14 deterministic=23 properties=30 |
| `mise run measure-formal-cost-smoke` | 0 | Pass。`errors: []` |
| `mise exec -- prek run --all-files` | 0 | Pass。biome formatting 後の最終 lane |
| `git diff --check` | 0 | Pass |

本 slice は新規 deterministic parser oracle を追加しない。既存 len2/len3 parser oracle が実 `decode_mp4` の固定長接続を所有し、本 proof はその接続条件を弱めない。

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。unwind は実 iteration 上限 +3 の余裕則であり、unwinding assertion は有効のままで canonical/mutation 両 lane で SUCCESS/FAILED を確認した。

post-revert canonical commands:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len57 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len57 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len58 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len58 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len59 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len59 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len60 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len60 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len61 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len61 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len62 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len62 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len63 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len63 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len64 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len64 mise run test-formal-kani
```

全 lane exit 0、verdict `pass`。raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_first_pcm_selection_bounded_len57_tail_exact` | SUCCESSFUL | 71.227 s | 2487100 KiB |
| `mp4_first_pcm_selection_bounded_len58_tail_exact` | SUCCESSFUL | 70.225 s | 2542140 KiB |
| `mp4_first_pcm_selection_bounded_len59_tail_exact` | SUCCESSFUL | 75.369 s | 2603580 KiB |
| `mp4_first_pcm_selection_bounded_len60_tail_exact` | SUCCESSFUL | 73.931 s | 2682812 KiB |
| `mp4_first_pcm_selection_bounded_len61_tail_exact` | SUCCESSFUL | 75.494 s | 2742080 KiB |
| `mp4_first_pcm_selection_bounded_len62_tail_exact` | SUCCESSFUL | 77.164 s | 2805312 KiB |
| `mp4_first_pcm_selection_bounded_len63_tail_exact` | SUCCESSFUL | 116.469 s | 2847040 KiB |
| `mp4_first_pcm_selection_bounded_len64_tail_exact` | SUCCESSFUL | 118.476 s | 2914364 KiB |

pre-mutation run として、最重量 proof len64 の canary lane（87.711 s / 2914620 KiB、Pass、[kani-canary-len64](kani-canary-len64/verdict.json)）と 8 proof 一括の diagnostic lane（全 Pass、[kani-diagnostic](kani-diagnostic/verdict.json)）を実行した。いずれも canonical evidence ではなく予算確認用である。

mutation lane は production `first_pcm_declaration` の `sound.iter()` へ `.take(56)` を挿入する scan 制限変更（[mutation-take56.diff](mutation-take56.diff)）で実行した。結果は全 8 harness `VERIFICATION:- FAILED`（lane verdict `fail`、exit 1、355.653 s、max observed RSS 883644 KiB）。各 raw log は positions 56..=63 領域の no-match exact complement（`expected[j].is_none()`）で FAILURE となり、bounded-length-56 以下の既存 proof では到達不能な領域を新規 proof が検出することを確認した。diagnostic-only mutation、runner error、compile error、unwind error ではない。mutation 前の対象 file hash は [mutation-hashes-before.txt](mutation-hashes-before.txt)、byte copy は [mp4.rs.before-mutation](mp4.rs.before-mutation) に記録した。

revert は保存した byte copy の復元で行い、`cmp` が identical、SHA-256 が `ba7976d4a9f98faa56715d9eab3071d3b450c335b5dbefdebdcb895adb0267ed` で一致することを [revert-check.txt](revert-check.txt) に記録した。post-revert canonical lane を canonical evidence とする。

## Coverage / Cost Matrix

build-matrix は canonical harness 178（local 159 / legacy 19 / spike excluded 12 / proptest 14 / deterministic regression 23 / Property 30）を生成した。新規 8 group は `mp4-pcm-first-selection-bounded-len57`..`bounded-len64` で、各 1 proof・post-revert verdict.json を cost evidence とする。controlled assurance-pack の member 集合は変わらず、今回追加の 53 member（len3 以降の first-selection extension）は selective lane の実測のみを持ち、pack 全体の controlled 再測定は NotRun を維持する。cost の比較は同一 runner/環境/lane 内に限定し、旧 whole-call timeout や異なる cache 条件との速度比は計算しない。

## 残る NotRun

- 長さ 65 以上の sample description scan、真の任意長 Vec・動的 entry count、動的 `Vec<SoundEntry>` 表現上の scan、whole parser symbolic proof。
- C1/C2/C5 の arbitrary-length production connection、caller-loop composition、sample table/payload extraction の任意長接続、multi-chunk table、任意長/大容量 stream。
- MP4-PCM-EXTRACT-007 Property 全体、Issue #274 全体の Pass。
