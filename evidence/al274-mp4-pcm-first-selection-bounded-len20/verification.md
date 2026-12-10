# 検証結果: MP4 PCM first selection bounded-length-20 tail-window

基点は `69ead2ea`（PR #410 merge 済みの作業開始時 `origin/main` HEAD）。検証済み implementation/proof head は本 slice の `test(formal)` commit であり、後続 commit は evidence log、audit metadata、参照補完だけを追加する。implementation/proof boundary は変更していない。tested source inputs の SHA-256 は [tested-source-sha256.txt](tested-source-sha256.txt)、artifact manifest は [audit-trail.json](audit-trail.json) に記録する。audit manifest は committed Git blob bytes の lowercase hex SHA-256 を使い、commit が自分自身の commit id を内容へ含められないため exact final PR head は PR 本文へ記録する。

[境界分析](boundary-analysis.md) を実装前に確定した。対象は MP4-PCM-EXTRACT-007 C6 の sample-description scan frontier で、production `first_pcm_declaration` が固定配列の prefix 長 17..=20（first-match position 16..=19）を declaration order どおり処理することを独立 oracle と照合する。prefix 長 0..=16 と first-match position 0..=15 は既存 bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window proof の所有領域であり、3 proof の union で prefix 長 0..=20 の全振る舞いを覆う Input Domain 分割である。MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。

実装は len16-tail の cost-decomposition 手法を適用したが、budget 駆動の再分割が 1 段多く必要だった。scan の出力は first PCM position `p` までの entry のみの関数であるため、`mp4_first_pcm_selection_bounded_len18_tail_exact` は固定 18 entry 配列（positions 0..=15 concrete 非 PCM filler、positions 16..=17 symbolic）で prefix 長 17..=18（`17 + u8 % 2`）、`mp4_first_pcm_selection_bounded_len19_tail_exact` は固定 19 entry 配列（positions 0..=17 concrete、position 18 symbolic）で prefix 長 19（singleton）、`mp4_first_pcm_selection_bounded_len20_tail_exact` は固定 20 entry 配列（positions 0..=18 concrete、position 19 symbolic）で prefix 長 20（singleton）を所有する。len20 で first-match position 18 の入力は scan が position 18 で止まるため len19 proof の witness と同じ出力を与える。`#[kani::unwind(21/22/23)]` は scan・独立 oracle の prefix 照合 loop（各々高々 18/19/20 iteration）と fixed 4-byte fourcc 比較を覆う structural bound である。oracle・契約は弱めていない。

budget 判断の経緯: 初回は len18 と len19..=20 統合 1 proof（len case 2 × symbolic position 2、`19 + u8 % 2`、unwind 23）の 2 proof 構成を試行した。len18 は 199.658 s / peak RSS 3598288 KiB で Pass したが、統合 len20 proof は検証自体は SUCCESSFUL（187.679 s）であったものの peak RSS 4436856 KiB で 4 GiB 予算（4194304 KiB）を超過した。budget 超過を Pass にしない契約に従い len19..=20 を singleton len × symbolic position 1 の 2 proof へ再分割し、len19 は 98.838 s / 680960 KiB、len20 は 57.541 s / 713884 KiB（post-revert canonical）に収まった。超過した初回 lane の生ログと verdict は [kani-canonical/](kani-canonical/) に budget 判断の証拠として保存する。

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
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical 134 / local 115 / legacy 19 / spike 12 / proptest 14 を生成 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=134 local=115 legacy=19 spike_excluded=12 proptest=14 deterministic=23 properties=30 |
| `mise run measure-formal-cost-smoke` | 0 | Pass。`errors: []` |
| `mise exec -- prek run --all-files` | 0 | Pass。biome formatting 後の最終 lane |
| `git diff --check` | 0 | Pass |

本 slice は新規 deterministic parser oracle を追加しない。既存 len2/len3 parser oracle が実 `decode_mp4` の固定長接続を所有し、本 proof はその接続条件を弱めない。

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。unwind は実 iteration 上限 +3 の余裕則であり、unwinding assertion は有効のままで canonical/mutation 両 lane で SUCCESS を確認した。

post-revert canonical commands:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len18 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len20/kani-post-revert-len18 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len19 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len20/kani-post-revert-len19 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len20 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len20/kani-post-revert-len20 mise run test-formal-kani
```

全 lane exit 0、verdict `pass`。raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_first_pcm_selection_bounded_len18_tail_exact` | SUCCESSFUL | 546.600 s | 3589452 KiB |
| `mp4_first_pcm_selection_bounded_len19_tail_exact` | SUCCESSFUL | 98.838 s | 680960 KiB |
| `mp4_first_pcm_selection_bounded_len20_tail_exact` | SUCCESSFUL | 57.541 s | 713884 KiB |

設計予算の 1 proof 600 秒以内・peak RSS 4 GiB 未満を満たす。len18 の elapsed は並行 cargo lane の contention で増大した参考値であり（無競合の diagnostic lane は 199.658 s）、RSS と verdict を budget 判定の主根拠とする。timeout は Pass として扱っていない。pre-mutation diagnostic lane（[kani-diagnostic/](kani-diagnostic/)）でも len19 61.067 s / 681088 KiB、len20 62.969 s / 713788 KiB で Pass した。

## Mutation detection と byte-for-byte revert

semantic mutation は production `first_pcm_declaration` の scan を先頭 16 entry へ制限する変更（`.take(16)`）である。patch は [mutation-take16.diff](mutation-take16.diff) に記録した。diagnostic-only mutation ではない。`.take(16)` は scan 対象を positions 0..=15 に限るため、positions 0..=15 のみを scan する既存 proof（bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window）では検出できない。本 slice の len 17..=20 prefix で positions 16..=19 のいずれかが唯一の PCM declaration の領域だけが新たに検出対象になる。

mutation lane:

```bash
AL_KANI_HARNESSES=mp4_first_pcm_selection_bounded_len18_tail_exact,mp4_first_pcm_selection_bounded_len19_tail_exact,mp4_first_pcm_selection_bounded_len20_tail_exact AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len20/kani-mutation-take16 node tools/run-formal-kani.mjs
```

exit 1、lane verdict `fail`。3 harness すべてが `VERIFICATION:- FAILED` で、positions 16..=19 が唯一の PCM declaration の領域が no-match exact-complement assertion `expected[j].is_none()`（mp4.rs の `None` 分岐 loop）の FAILURE になった。他の assertion と unwinding assertion は SUCCESS のままであり、unwinding assertion や runner error を検出証拠には使っていない。mutation lane cost は合計 315.455 s / max RSS 2495596 KiB。

復元は `mp4.rs.before-mutation` の byte-for-byte copy で行った。`cmp` は exit 0、復元後 SHA-256 は `f42698d83c457e2b0a30449096a651df0c18120dc7e92b101a31b5bf51211cef` で一致した。記録は [revert-check.txt](revert-check.txt)。post-revert lane は上記のとおり exit 0 / verdict `pass` で、これを canonical evidence とする。

## Production connection と保証範囲

proof harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回していない。独立 oracle は specification-level `expected_pcm_layout` を使い、first-match 条件を「最初の `Some` 位置」という位置条件として記述し、production の `find_map` を再実装していない。production `pcm_tracks` と extraction selection が同じ `first_pcm_declaration` を共有する構造は維持した。production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更していない。

証明範囲は prefix 長 0..=20（first-match position 0..=19）の scan order と stop rule、no-match exact complement に限る。len18 は `17 + u8 % 2` の exact reparameterization、len19/len20 は singleton len の exact domain であり、input narrowing `kani::assume` は置いていない。len ≤ 16 と first-match position 0..=15 は既存 proof が所有し、union で prefix 長 0..=20 を覆う。len 20 で first-match position 18 は scan が position 18 で止まるため len19 proof の witness と一致する。長さ 21 以降、任意長 Vec、動的 Vec 表現、whole parser symbolic proof は未証明である。

## Cost matrix

matrix build/validate は Pass し、新規 harness は現行 registry の 115 canonical local member に含まれる。一方、controlled assurance-pack measurement は当時の member 集合の実測であり、本 slice の harness は `current_registry_extension` の `NotRun` controlled-pack extension として示され、selective lane evidence だけを参照する。選択 lane の cost を controlled pack wall time へ合算・補間していない。validator は measurement evidence と現行 registry の差分で unmeasured extension を判定する。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 Property 全体: NotRun。C1/C2/C5 arbitrary-length production connection、caller-loop composition、allocation/Vec growth、長さ 21 以降の scan、whole parser symbolic proof などが残る。
- 長さ 21 以降の sample description scan、任意長 Vec、動的 entry count、動的 `Vec<SoundEntry>` 表現上の scan、multi-chunk、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic: この slice では NotRun。
- f32 NaN sign/payload/quiet bit exactness: Accepted residual。NaN 分類は維持する。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign: NotRun。この slice の対象外。
- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- Ruviform 還元: NotApplicable。新規の上流契約は確定しなかった。
