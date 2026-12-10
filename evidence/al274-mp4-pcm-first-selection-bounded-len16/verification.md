# 検証結果: MP4 PCM first selection bounded-length-16 tail-window

基点は `f9a4cb1f2e4f8d135d3f6c798ff6f43608ba03e2`（PR #408 merge 済みの作業開始時 `origin/main` HEAD）。検証済み implementation/proof head は `ba33420289f50f5b3ac0c68bc08e5e159044e96d` であり、後続 commit は evidence log、audit metadata、参照補完だけを追加する。implementation/proof boundary は変更していない。tested source inputs の SHA-256 は [tested-source-sha256.txt](tested-source-sha256.txt)、artifact manifest は [audit-trail.json](audit-trail.json) に記録する。audit manifest は committed Git blob bytes の lowercase hex SHA-256 を使い、commit が自分自身の commit id を内容へ含められないため exact final PR head は PR 本文へ記録する。

[境界分析](boundary-analysis.md) を実装前に確定した。対象は MP4-PCM-EXTRACT-007 C6 の固定 16 entry declaration domain（positions 0..=11 は concrete 非 PCM filler、positions 12..=15 は full symbolic）の prefix 長 13..=16 に対する production `first_pcm_declaration` の first-match/stop rule/exact complement である。prefix 長 0..=8 と first-match position 0..=7 は bounded-length-8 proof、prefix 長 9..=12 と first-match position 8..=11 は bounded-length-12 tail-window proof の所有領域であり、3 proof の union で prefix 長 0..=16 の全振る舞いを覆う Input Domain 分割である。MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。

実装は len12 tail-window proof の cost-decomposition 手法をそのまま適用した。scan の出力は first PCM position `p` までの entry のみの関数であるため、配列全体を symbolic に保たず、positions 0..=11 を concrete 非 PCM filler、positions 12..=15 のみを symbolic entry とし、prefix 長を `13 + u8 % 4` の exact reparameterization（4 case）に絞った。`#[kani::unwind(19)]` は scan・独立 oracle の prefix 照合 loop（各々高々 16 iteration）と fixed 4-byte fourcc 比較を覆う structural bound である。oracle・契約は弱めていない。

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
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical 131 / local 112 / legacy 19 / spike 12 / proptest 14 を生成 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=131 local=112 legacy=19 spike_excluded=12 proptest=14 deterministic=23 properties=30 |
| `mise run measure-formal-cost-smoke` | 0 | Pass。`errors: []` |
| `mise exec -- prek run --all-files` | 0 | Pass。biome formatting 後の最終 lane |
| `git diff --check` | 0 | Pass |

本 slice は新規 deterministic parser oracle を追加しない。既存 len2/len3 parser oracle が実 `decode_mp4` の固定長接続を所有し、本 proof はその接続条件を弱めない。

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。`#[kani::unwind(19)]` は scan（高々 16 iteration）・独立 oracle の prefix 照合 loop（高々 16 iteration）・fixed 4-byte fourcc 比較を覆う structural bound である。len12-tail の実 iteration 上限 +3 と同じ余裕則であり、unwinding assertion は有効のままで canonical/mutation 両 lane で SUCCESS を確認した。

post-revert canonical command:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len16 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len16/kani-post-revert mise run test-formal-kani
```

exit 0、lane verdict `pass`。raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_first_pcm_selection_bounded_len16_tail_exact` | SUCCESSFUL | 246.519 s | 3944700 KiB |

設計予算の 1 proof 600 秒以内・peak RSS 4 GiB 未満を満たす。timeout は Pass として扱っていない。pre-mutation canonical lane も 237.143 s / 3955064 KiB で Pass したが、canonical evidence は byte-for-byte revert 後の lane とする。elapsed は solver 時間が環境負荷で変動するため参考値であり、RSS と verdict を budget 判定の主根拠とする。

## Mutation detection と byte-for-byte revert

semantic mutation は production `first_pcm_declaration` の scan を先頭 12 entry へ制限する変更（`.take(12)`）である。patch は [mutation-take12.diff](mutation-take12.diff) に記録した。diagnostic-only mutation ではない。`.take(12)` は scan 対象を positions 0..=11 に限るため、prefix 長 0..=8・positions 0..=7 のみを覆う bounded-length-8 proof と、prefix 長 9..=12・positions 8..=11 を覆う bounded-length-12 tail-window proof では検出できない。本 proof の len 13..=16 prefix で positions 12..=15 のいずれかが唯一の PCM declaration の領域だけが新たに検出対象になる。

mutation lane:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len16 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len16/kani-mutation-take12 mise run test-formal-kani
```

exit 1、lane verdict `fail`。`mp4_first_pcm_selection_bounded_len16_tail_exact` は `VERIFICATION:- FAILED`（1 of 811 failed）で、positions 12..=15 が唯一の PCM declaration の領域が no-match exact-complement assertion `expected[j].is_none()`（mp4.rs line 3642）の FAILURE になった。他の assertion と unwinding assertion は SUCCESS のままであり、unwinding assertion や runner error を検出証拠には使っていない。mutation lane cost は 196.651 s / 1906724 KiB。

復元は `mp4.rs.before-mutation` の byte-for-byte copy で行った。`cmp` は exit 0、復元後 SHA-256 は `3dbeb2e75738254f29a29fe4fc5e6999a7bd854a741c20301af1d2b23bf9f3fa` で一致した。記録は [revert-check.txt](revert-check.txt)。post-revert lane は上記のとおり exit 0 / verdict `pass` で、これを canonical evidence とする。

## Production connection と保証範囲

proof harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回していない。独立 oracle は specification-level `expected_pcm_layout` を使い、first-match 条件を「最初の `Some` 位置」という位置条件として記述し、production の `find_map` を再実装していない。production `pcm_tracks` と extraction selection が同じ `first_pcm_declaration` を共有する構造は維持した。production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更していない。

証明範囲は固定 16 entry declaration domain（positions 0..=11 concrete 非 PCM filler、positions 12..=15 full symbolic）の prefix 長 13..=16 の scan order と stop rule、no-match exact complement に限る。長さは `13 + u8 % 4` の exact reparameterization であり、input narrowing `kani::assume` は置いていない。len ≤ 12 の全振る舞いと first-match position 0..=11 は bounded-length-8 / bounded-length-12 tail-window proof が所有し、union で prefix 長 0..=16 を覆う。長さ 17 以降、任意長 Vec、動的 Vec 表現、whole parser symbolic proof は未証明である。

## Cost matrix

matrix build/validate は Pass し、新規 harness は現行 registry の 112 canonical local member に含まれる。一方、controlled assurance-pack measurement は当時の member 集合の実測であり、本 slice の harness は `current_registry_extension` の `NotRun` controlled-pack extension として示され、selective lane evidence だけを参照する。選択 lane の cost を controlled pack wall time へ合算・補間していない。validator は measurement evidence と現行 registry の差分で unmeasured extension を判定する。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 Property 全体: NotRun。C1/C2/C5 arbitrary-length production connection、caller-loop composition、allocation/Vec growth、長さ 17 以降の scan、whole parser symbolic proof などが残る。
- 長さ 17 以降の sample description scan、任意長 Vec、動的 entry count、動的 `Vec<SoundEntry>` 表現上の scan、multi-chunk、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic: この slice では NotRun。
- f32 NaN sign/payload/quiet bit exactness: Accepted residual。NaN 分類は維持する。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign: NotRun。この slice の対象外。
- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- Ruviform 還元: NotApplicable。新規の上流契約は確定しなかった。
