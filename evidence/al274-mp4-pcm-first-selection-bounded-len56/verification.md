# 検証結果: MP4 PCM first selection bounded-length-56 tail-window

基点は `1e3513ed`（PR #418 merge 済みの `origin/main` HEAD）。検証済み implementation/proof head は本 slice の `test(formal)` commit（`d1323214b714e8dc5ed46b6039194ff5c21153b0`）であり、後続 commit は evidence log、audit metadata、参照補完だけを追加する。implementation/proof boundary は変更していない。tested source inputs の SHA-256 は [tested-source-sha256.txt](tested-source-sha256.txt)、artifact manifest は [audit-trail.json](audit-trail.json) に記録する。audit manifest は committed Git blob bytes の lowercase hex SHA-256 を使い、commit が自分自身の commit id を内容へ含められないため exact final PR head は PR 本文へ記録する。

[境界分析](boundary-analysis.md) を実装前に確定した。対象は MP4-PCM-EXTRACT-007 C6 の sample-description scan frontier で、production `first_pcm_declaration` が固定配列の prefix 長 49..=56（first-match position 48..=55）を declaration order どおり処理することを独立 oracle と照合する。prefix 長 0..=48 と first-match position 0..=47 は既存 bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21/22/23/24/25/26/27/28/29/30/31/32/33/34/35/36/37/38/39/40/41/42/43/44/45/46/47/48 tail-window proof の所有領域であり、8 proof の union で prefix 長 0..=56 の全振る舞いを覆う Input Domain 分割である。MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。

実装は len48-tail と同じ singleton-len 分割をそのまま frontier へ延長した。`mp4_first_pcm_selection_bounded_len49_tail_exact` は固定 49 entry 配列（positions 0..=47 concrete 非 PCM filler、position 48 symbolic）で prefix 長 49（singleton）、len50..=56 proof は同型で固定 50..=56 entry 配列の prefix 長 50..=56（各 singleton）を所有する。len N で first-match position N-2 以下の入力は scan がその位置で止まるため len N-1 以下の proof の witness と同じ出力を与え、position N-1 のみが本 proof 固有の frontier である。`#[kani::unwind(52..=59)]` は scan・独立 oracle の prefix 照合 loop（各々高々 49..=56 iteration）と fixed 4-byte fourcc 比較を覆う structural bound である。oracle・契約は弱めていない。cost model（symbolic entry instance 数 = symbolic len case 数 × symbolic position 数が支配項）に従い singleton-len × symbolic-position-1 の分割を選び、merged len case を試さなかった。8 proof とも post-revert canonical lane で 60.472 s..73.555 s / peak RSS 2035388..2444604 KiB に収まり、1 proof 600 秒・4 GiB 予算に対して十分な余裕がある。事前に len56 単独の canary lane（75.361 s / 2444348 KiB、Pass）で最重量 proof の予算内収容を確認してから全 lane を実行した。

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
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical 170 / local 151 / legacy 19 / spike 12 / proptest 14 を生成 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=170 local=151 legacy=19 spike_excluded=12 proptest=14 deterministic=23 properties=30 |
| `mise run measure-formal-cost-smoke` | 0 | Pass。`errors: []` |
| `mise exec -- prek run --all-files` | 0 | Pass。biome formatting 後の最終 lane |
| `git diff --check` | 0 | Pass |

本 slice は新規 deterministic parser oracle を追加しない。既存 len2/len3 parser oracle が実 `decode_mp4` の固定長接続を所有し、本 proof はその接続条件を弱めない。

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。unwind は実 iteration 上限 +3 の余裕則であり、unwinding assertion は有効のままで canonical/mutation 両 lane で SUCCESS を確認した。

post-revert canonical commands:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len49 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len49 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len50 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len50 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len51 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len51 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len52 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len52 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len53 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len53 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len54 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len54 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len55 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len55 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len56 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len56 mise run test-formal-kani
```

全 lane exit 0、verdict `pass`。raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_first_pcm_selection_bounded_len49_tail_exact` | SUCCESSFUL | 60.472 s | 2035388 KiB |
| `mp4_first_pcm_selection_bounded_len50_tail_exact` | SUCCESSFUL | 64.156 s | 2105660 KiB |
| `mp4_first_pcm_selection_bounded_len51_tail_exact` | SUCCESSFUL | 61.709 s | 2141112 KiB |
| `mp4_first_pcm_selection_bounded_len52_tail_exact` | SUCCESSFUL | 64.094 s | 2200504 KiB |
| `mp4_first_pcm_selection_bounded_len53_tail_exact` | SUCCESSFUL | 63.600 s | 2270652 KiB |
| `mp4_first_pcm_selection_bounded_len54_tail_exact` | SUCCESSFUL | 67.670 s | 2313408 KiB |
| `mp4_first_pcm_selection_bounded_len55_tail_exact` | SUCCESSFUL | 73.245 s | 2366652 KiB |
| `mp4_first_pcm_selection_bounded_len56_tail_exact` | SUCCESSFUL | 73.555 s | 2444604 KiB |

設計予算の 1 proof 600 秒以内・peak RSS 4 GiB 未満を満たす。timeout は Pass として扱っていない。pre-mutation canary lane（[kani-canary-len56/](kani-canary-len56/)）は len56 で 75.361 s / 2444348 KiB、diagnostic lane（[kani-diagnostic/](kani-diagnostic/)）は len49 60.119 s / 2035388 KiB、len50 60.021 s / 2105532 KiB、len51 61.876 s / 2141120 KiB、len52 62.933 s / 2200512 KiB、len53 64.514 s / 2270912 KiB、len54 67.916 s / 2313472 KiB、len55 71.206 s / 2366520 KiB、len56 67.214 s / 2445112 KiB で Pass した。

## Mutation detection と byte-for-byte revert

semantic mutation は production `first_pcm_declaration` の scan を先頭 48 entry へ制限する変更（`.take(48)`）である。patch は [mutation-take48.diff](mutation-take48.diff) に記録した。diagnostic-only mutation ではない。`.take(48)` は scan 対象を positions 0..=47 に限るため、positions 0..=47 のみを scan する既存 proof（bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21/22/23/24/25/26/27/28/29/30/31/32/33/34/35/36/37/38/39/40/41/42/43/44/45/46/47/48 tail-window）では検出できない。本 slice の len 49..=56 prefix で positions 48..=55 のいずれかが唯一の PCM declaration の領域だけが新たに検出対象になる。

mutation lane:

```bash
AL_KANI_HARNESSES=mp4_first_pcm_selection_bounded_len49_tail_exact,mp4_first_pcm_selection_bounded_len50_tail_exact,mp4_first_pcm_selection_bounded_len51_tail_exact,mp4_first_pcm_selection_bounded_len52_tail_exact,mp4_first_pcm_selection_bounded_len53_tail_exact,mp4_first_pcm_selection_bounded_len54_tail_exact,mp4_first_pcm_selection_bounded_len55_tail_exact,mp4_first_pcm_selection_bounded_len56_tail_exact AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-mutation-take48 node tools/run-formal-kani.mjs
```

exit 1、lane verdict `fail`。8 harness すべてが `VERIFICATION:- FAILED` で、positions 48..=55 が唯一の PCM declaration の領域が no-match exact-complement assertion `expected[j].is_none()`（mp4.rs の `None` 分岐 loop）の FAILURE になった。他の assertion と unwinding assertion は SUCCESS のままであり、unwinding assertion や runner error を検出証拠には使っていない。mutation lane cost は合計 255.991 s / max RSS 701880 KiB。

復元は `mp4.rs.before-mutation` の byte-for-byte copy で行った。`cmp` は exit 0、復元後 SHA-256 は `07551ddd92eb93e5c25bd7a35ecf1a5924266462acb3137e25463f19daf6c4e0` で一致した。記録は [revert-check.txt](revert-check.txt)。post-revert lane は上記のとおり exit 0 / verdict `pass` で、これを canonical evidence とする。

## Production connection と保証範囲

proof harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回していない。独立 oracle は specification-level `expected_pcm_layout` を使い、first-match 条件を「最初の `Some` 位置」という位置条件として記述し、production の `find_map` を再実装していない。production `pcm_tracks` と extraction selection が同じ `first_pcm_declaration` を共有する構造は維持した。production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更していない。

証明範囲は prefix 長 0..=56（first-match position 0..=55）の scan order と stop rule、no-match exact complement に限る。len49..=56 は各 singleton len の exact domain であり、input narrowing `kani::assume` は置いていない。len ≤ 48 と first-match position 0..=47 は既存 proof が所有し、union で prefix 長 0..=56 を覆う。長さ 57 以降、任意長 Vec、動的 Vec 表現、whole parser symbolic proof は未証明である。

## Cost matrix

matrix build/validate は Pass し、新規 harness は現行 registry の 151 canonical local member に含まれる。一方、controlled assurance-pack measurement は当時の member 集合の実測であり、本 slice の harness は `current_registry_extension` の `NotRun` controlled-pack extension として示され、selective lane evidence だけを参照する。選択 lane の cost を controlled pack wall time へ合算・補間していない。validator は measurement evidence と現行 registry の差分で unmeasured extension を判定する。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 Property 全体: NotRun。C1/C2/C5 arbitrary-length production connection、caller-loop composition、allocation/Vec growth、長さ 57 以降の scan、whole parser symbolic proof などが残る。
- 長さ 57 以降の sample description scan、任意長 Vec、動的 entry count、動的 `Vec<SoundEntry>` 表現上の scan、multi-chunk、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic: この slice では NotRun。
- f32 NaN sign/payload/quiet bit exactness: Accepted residual。NaN 分類は維持する。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign: NotRun。この slice の対象外。
- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- Ruviform 還元: NotApplicable。新規の上流契約は確定しなかった。
