# 検証結果: MP4 PCM first selection bounded-length-12 tail-window

基点は `7453e9c083ff4c1688f1b53eaac483642426a66e`（PR #407 merge 済みの作業開始時 `origin/main` HEAD）。検証済み implementation/proof head は `920e0065107d0ee8e297aee7d2fe17b01ec58032` であり、後続 commit は evidence log、audit metadata、参照補完だけを追加する。implementation/proof boundary は変更していない。tested source inputs の SHA-256 は [tested-source-sha256.txt](tested-source-sha256.txt)、artifact manifest は [audit-trail.json](audit-trail.json) に記録する。audit manifest は committed Git blob bytes の lowercase hex SHA-256 を使い、commit が自分自身の commit id を内容へ含められないため exact final PR head は PR 本文へ記録する。

[境界分析](boundary-analysis.md) を実装前に確定した。対象は MP4-PCM-EXTRACT-007 C6 の固定 12 entry declaration domain（positions 0..=7 は concrete 非 PCM filler、positions 8..=11 は full symbolic）の prefix 長 9..=12 に対する production `first_pcm_declaration` の first-match/stop rule/exact complement である。prefix 長 0..=8 と first-match position 0..=7 は既存 bounded-length-8 proof の所有領域であり、両 proof の union で prefix 長 0..=12 の全振る舞いを覆う Input Domain 分割である。MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。

実装中に cost 予測を修正した。当初設計（len 0..=12 を `% 13`、unwind 26）は diagnostic lane で peak RSS 4,509,728 KiB（約 4.3 GiB）と 4 GiB 予算を超過し、timeout 600 秒 lane は solver 途中で kill された。len6/len8/len12-tail の log 比較（VCC 3910→4976→7076、symex steps 117737→154965→204991）から、cost は symbolic entry 数ではなく scan iteration 数 × symbolic len case 数の loop state merging と dead unroll に支配されると分類した。oracle・契約を弱めず、len を 9..=12（`9 + u8 % 4` の exact reparameterization、4 case）へ絞る入力域の再分割と unwind 15 への引き締めで予算内に収めた。coverage union は不変である。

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
| `mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs` | 0 | Pass。canonical 130 / local 111 / legacy 19 / spike 12 / proptest 14 を生成 |
| `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass。canonical=130 local=111 legacy=19 spike_excluded=12 proptest=14 deterministic=23 properties=30 |
| `mise run measure-formal-cost-smoke` | 0 | Pass。`errors: []` |
| `mise exec -- prek run --all-files` | 0 | Pass。biome formatting 後の最終 lane |
| `git diff --check` | 0 | Pass |

本 slice は新規 deterministic parser oracle を追加しない。既存 len2/len3 parser oracle が実 `decode_mp4` の固定長接続を所有し、本 proof はその接続条件を弱めない。

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更していない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag はなく、新規 proof には `kani::assume`、fmt/alloc/IO stub、proof-only production 置換がない。`#[kani::unwind(15)]` は scan（高々 12 iteration）・独立 oracle の prefix 照合 loop（高々 12 iteration）・fixed 4-byte fourcc 比較を覆う structural bound である。既存 bounded proof の `2 * len_max + 2` 規則（len8 では unwind 18）より厳しいが、dead unroll が symex steps と memory を増やす実測に基づき実 iteration 上限に近い bound へ絞った。unwinding assertion は有効のままであり、canonical/mutation 両 lane で SUCCESS を確認した。

post-revert canonical command:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len12 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len12/kani-post-revert mise run test-formal-kani
```

exit 0、lane verdict `pass`。raw log に `VERIFICATION:- SUCCESSFUL` がある。

| harness | verdict | elapsed | max RSS |
| --- | --- | ---: | ---: |
| `mp4_first_pcm_selection_bounded_len12_tail_exact` | SUCCESSFUL | 208.814 s | 2839156 KiB |

設計予算の 1 proof 600 秒以内・peak RSS 4 GiB 未満を満たす。timeout は Pass として扱っていない。pre-mutation canonical lane も 412.422 s / 2838480 KiB で Pass したが、canonical evidence は byte-for-byte revert 後の lane とする。なお同一 proof（同一 VCC 数）が machine contention 下の初期 lane では 600 秒 timeout、無競合に近い diagnostic lane では 194.635 s で Pass しており、solver time は環境負荷で 3 倍以上変動する。elapsed は参考値であり、RSS と verdict を budget 判定の主根拠とする。

## Mutation detection と byte-for-byte revert

semantic mutation は production `first_pcm_declaration` の scan を先頭 8 entry へ制限する変更（`.take(8)`）である。patch は [mutation-take8.diff](mutation-take8.diff) に記録した。diagnostic-only mutation ではない。`.take(8)` は scan 対象を positions 0..=7 に限るため、prefix 長 0..=8・positions 0..=7 のみを覆う bounded-length-8 proof では検出できない。本 proof の len 9..=12 prefix で positions 8..=11 のいずれかが唯一の PCM declaration の領域だけが新たに検出対象になる。

mutation lane:

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len12 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len12/kani-mutation-take8 mise run test-formal-kani
```

exit 1、lane verdict `fail`。`mp4_first_pcm_selection_bounded_len12_tail_exact` は `VERIFICATION:- FAILED` で、positions 8..=11 が唯一の PCM declaration の領域が no-match exact-complement assertion `expected[j].is_none()`（mp4.rs line 3562）の FAILURE になった。他の assertion と unwinding assertion は SUCCESS のままであり、unwinding assertion や runner error を検出証拠には使っていない。mutation lane cost は 114.083 s / 1107808 KiB。

復元は `mp4.rs.before-mutation` の byte-for-byte copy で行った。`cmp` は exit 0、復元後 SHA-256 は `71b34226bd1d162cf849892db019a3614d7faba6a73b17dd31366ac7e8ce99ff` で一致した。記録は [revert-check.txt](revert-check.txt)。post-revert lane は上記のとおり exit 0 / verdict `pass` で、これを canonical evidence とする。

## Production connection と保証範囲

proof harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回していない。独立 oracle は specification-level `expected_pcm_layout` を使い、first-match 条件を「最初の `Some` 位置」という位置条件として記述し、production の `find_map` を再実装していない。production `pcm_tracks` と extraction selection が同じ `first_pcm_declaration` を共有する構造は維持した。production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更していない。

証明範囲は固定 12 entry declaration domain（positions 0..=7 concrete 非 PCM filler、positions 8..=11 full symbolic）の prefix 長 9..=12 の scan order と stop rule、no-match exact complement に限る。長さは `9 + u8 % 4` の exact reparameterization であり、input narrowing `kani::assume` は置いていない。len ≤ 8 の全振る舞いと first-match position 0..=7 は bounded-length-8 proof が所有し、union で prefix 長 0..=12 を覆う。長さ 13 以降、任意長 Vec、動的 Vec 表現、whole parser symbolic proof は未証明である。

## Cost matrix

matrix build/validate は Pass し、新規 harness は現行 registry の 111 canonical local member に含まれる。一方、controlled assurance-pack measurement は当時の member 集合の実測であり、本 slice の harness は `current_registry_extension` の `NotRun` controlled-pack extension として示され、selective lane evidence だけを参照する。選択 lane の cost を controlled pack wall time へ合算・補間していない。validator は measurement evidence と現行 registry の差分で unmeasured extension を判定する。

## NotRun / Unsupported / NotApplicable

- MP4-PCM-EXTRACT-007 Property 全体: NotRun。C1/C2/C5 arbitrary-length production connection、caller-loop composition、allocation/Vec growth、長さ 13 以降の scan、whole parser symbolic proof などが残る。
- 長さ 13 以降の sample description scan、任意長 Vec、動的 entry count、動的 `Vec<SoundEntry>` 表現上の scan、multi-chunk、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic: この slice では NotRun。
- f32 NaN sign/payload/quiet bit exactness: Accepted residual。NaN 分類は維持する。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign: NotRun。この slice の対象外。
- 未選択 Kani group、legacy timeout proof を含む全件 lane: NotRun。この slice の必須検証ではない。
- 統合 CI: NotRun。merge 後の main SHA に対する CI 証拠は Coordinator が確認する。
- GUI/hardware/audio-device gate: NotApplicable。
- Ruviform 還元: NotApplicable。新規の上流契約は確定しなかった。
