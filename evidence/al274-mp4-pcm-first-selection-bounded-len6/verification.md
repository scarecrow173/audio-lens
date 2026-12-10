# 検証結果: MP4 PCM first selection bounded-length-6

基点は `ca21db1480f05a247dcf5ef37ae8962186e3464b`（PR #402 merge 済みの作業開始時 HEAD）。検証済み implementation/proof head は `4fe0616379148c146690fb85f0fcc0df12fda517` であり、後続 commit は evidence log、audit metadata、参照補完だけを追加する。implementation/proof boundary は変更していない。tested source inputs の SHA-256 は [tested-source-sha256.txt](tested-source-sha256.txt)、artifact manifest は [audit-trail.json](audit-trail.json) に記録する。audit manifest は committed Git blob bytes の lowercase hex SHA-256 を使い、commit が自分自身の commit id を内容へ含められないため exact final PR head は PR 本文へ記録する。

[境界分析](boundary-analysis.md) を実装前に確定した。対象は MP4-PCM-EXTRACT-007 C6 の fixed 6 entry declaration domain の任意 prefix（長さ 0..=6）に対する production `first_pcm_declaration` の first-match/stop rule/exact complement である。MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。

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
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical 128 / local 109 / legacy 19 / spike 12 / proptest 14 を生成 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=128 local=109 legacy=19 spike_excluded=12 proptest=14 deterministic=23 properties=30 |
| `mise run measure-formal-cost-smoke` | 0 | Pass。`errors: []` |
| `mise exec -- prek run --all-files` | 0 | Pass。biome formatting 後の最終 lane |
| `git diff --check` | 0 | Pass |

本 slice は新規 deterministic parser oracle を追加しない。既存 len2/len3 parser oracle が実 `decode_mp4` の固定長接続を所有し、本 proof はその接続条件を弱めない。

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。`#[kani::unwind(14)]` は symbolic length の scan（高々 6 iteration）・独立 oracle の prefix 照合 loop（高々 6 iteration）・fixed 4-byte fourcc 比較を覆う structural bound である。

post-revert canonical command:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len6 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len6/kani-post-revert mise run test-formal-kani
```

exit 0、lane verdict `pass`。raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_first_pcm_selection_bounded_len6_exact` | SUCCESSFUL | 59.076 s | 1968808 KiB |

設計予算の 1 proof 600 秒以内・peak RSS 4 GiB 未満を満たす。timeout は Pass として扱っていない。pre-mutation canonical lane も 86.620 s / 1966368 KiB で Pass したが、canonical evidence は byte-for-byte revert 後の lane とする。

動的 `Vec<SoundEntry>` 構築（`(0..len).map(..).collect()`）・unwind 20・bound 8 の組合せは本 slice の初回試行で cbmc peak RSS が 4 GiB 予算を超過（20 GiB 超、未完了のまま中断）したため採用せず、fixed-array の proven pattern を bound 6 へ拡張する方針へ切り替えた。動的 Vec 表現上の scan と allocation/Vec growth は別 slice の対象として残す。

## Mutation detection と byte-for-byte revert

semantic mutation は production `first_pcm_declaration` の scan を先頭 5 entry へ制限する変更である。patch は [mutation-take5.diff](mutation-take5.diff) に記録した。diagnostic-only mutation ではない。`.take(5)` は prefix 長 0..=4 を覆う bounded-length proof では全 prefix を包含するため検出できず、本 proof の長さ 6 prefix で `entries[5]` が唯一の PCM declaration の領域だけが新たに検出対象になる。

mutation lane:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len6 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len6/kani-mutation-take5 mise run test-formal-kani
```

exit 1、lane verdict `fail`。`mp4_first_pcm_selection_bounded_len6_exact` は `VERIFICATION:- FAILED` で、長さ 6 prefix で `entries[5]` が唯一の PCM declaration の領域が no-match exact-complement assertion `expected[j].is_none()`（mp4.rs line 3423）の FAILURE になった。unwinding assertion や runner error を検出証拠には使っていない。mutation lane cost は 57.445 s / 997164 KiB。

復元は `mp4.rs.before-mutation` の byte-for-byte copy で行った。`cmp` は exit 0、復元後 SHA-256 は `b88cd2f180eed7ccad39e395ea5664bd2ff32afb77a565c0799ef587b7734bd6` で一致した。記録は [revert-check.txt](revert-check.txt)。post-revert lane は上記のとおり exit 0 / verdict `pass` で、これを canonical evidence とする。

## Production connection と保証範囲

proof harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回していない。独立 oracle は specification-level `expected_pcm_layout` を使い、first-match 条件を「最初の `Some` 位置」という位置条件として記述し、production の `find_map` を再実装していない。production `pcm_tracks` と extraction selection が同じ `first_pcm_declaration` を共有する構造は維持した。production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更していない。

証明範囲は固定 6 entry declaration domain の任意 prefix（長さ 0..=6）の scan order と stop rule、no-match exact complement に限る。長さは `u8 % 7` の exact reparameterization であり、input narrowing `kani::assume` は置いていない。長さ 7 以降、任意長 Vec、動的 Vec 表現、whole parser symbolic proof は未証明である。

## Cost matrix

matrix build/validate は Pass し、新規 harness は現行 registry の 109 canonical local member に含まれる。一方、controlled assurance-pack measurement は当時の 106 member の実測であり、len3・bounded-len・本 slice の 3 harness は `current_registry_extension` の `NotRun` controlled-pack extension として示され、selective lane evidence だけを参照する。選択 lane の cost を controlled pack wall time へ合算・補間していない。validator は measurement evidence と現行 registry の差分で unmeasured extension を判定する。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 Property 全体: NotRun。C1/C2/C5 arbitrary-length production connection、caller-loop composition、allocation/Vec growth、長さ 7 以降の scan、whole parser symbolic proof などが残る。
- 長さ 7 以降の sample description scan、任意長 Vec、動的 entry count、動的 `Vec<SoundEntry>` 表現上の scan、multi-chunk、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic: この slice では NotRun。
- f32 NaN sign/payload/quiet bit exactness: Accepted residual。NaN 分類は維持する。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign: NotRun。この slice の対象外。
- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- Ruviform 還元: NotApplicable。新規の上流契約は確定しなかった。

## Post-merge freshness rebase 再検証

`origin/main` (`37c2b22c`、PR #404 の ruviform pin `b2526842` と PR #406 を含む) を merge した head `d6a5d0132bf4a0a228c159dc69dcaedbc2816bfb` で全 lane を再実行した。merge は conflict なしで、Cargo.lock は main 側 pin `b252684211675b7bcc1f5cfd0a0611f7858d9165` に解決された。merge が branch へ持ち込んだ差分は Cargo.lock と `evidence/al127/202b560c-consumer-audit.md` のみで、implementation/proof boundary・tested source は merge 前と同一である。上記の pre-merge 証跡 (ruviform `202b560c` 時点) はそのまま保持し、本節を merge 後 head の再検証記録とする。

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2、Node.js v26.12.1 で実行した。raw log は [normal-verification-post-merge.log](normal-verification-post-merge.log)。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run sync-ui-deps` | 0 | Pass。ruviform ui/* @ b2526842 → `ui/vendor/ruviform` |
| `mise run check-ruviform-rev` | 0 | Pass。resolved `b2526842…`、25 lockfile sources、REV match |
| `mise run check-ruviform-lock` | 0 | Pass。25 packages が単一 SHA `b2526842…` に解決 |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 151 件、`tests/mp4.rs` 47 件を含む対象 suite |
| `mise run test-formal` | 0 | Pass。`formal_containers` 8 件、`formal_wav` 11 件、`pcm_nan_classification` 3 件 |

Kani lane は Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。post-merge head の canonical lane:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len6 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len6/kani-post-merge mise run test-formal-kani
```

exit 0、lane verdict `pass`。`mp4_first_pcm_selection_bounded_len6_exact` は `VERIFICATION:- SUCCESSFUL` で、elapsed 128.671 s、peak RSS 1965460 KiB (1 proof 600 秒・4 GiB の設計予算内、timeout ではない)。raw log は [kani-post-merge/](kani-post-merge/)、verdict は [kani-post-merge/verdict.json](kani-post-merge/verdict.json)。unwinding assertions 無効化・`kani::assume`・proof-only production 置換は pre-merge と同様に存在しない。

`d6a5d013` 以降の commit は本 evidence 追記のみであり、tested source・implementation/proof boundary は変わらない。
