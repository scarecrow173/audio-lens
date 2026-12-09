# AL#274 Kani coverage/assurance-cost matrix verification

対象 Issue: `audio-lens#274`（`Refs #274`。Issue close ではない）。

baseline `origin/main`: `fadd09be1631114f476208099d7e1f2b6dd9990d`。
branch: `feature/274-kani-coverage-matrix`。
実施日: 2026-11-30（JST）。環境は `environment.txt`。

本書に記録するのはローカル検証であり、変更範囲の検証である。統合検証は merge 後の対象 SHA に対する CI/Daily 証拠として Coordinator が確認する。branch push や workflow_dispatch の green を proof pass とみなさない。

## pstack Verification

pstack Verification は Coordinator directive に従い、pstack subagent verification を新たに spawn せず direct-session で記録した。元の dispatch でも Worker は subagents/swarm/poteto-agent を使わず親セッションで作業する指定だった。

- Runtime Verification: NotApplicable。本 slice は production/runtime executable path、GUI/CLI 動作、製品契約を変更しない docs/evidence/mise comment consolidation であり、`verify-audio-lens` による runtime user-path 検証は変更範囲比例上 NotApplicable。runtime check を未実施のまま Pass とは書かない。
- Formal Verification: `mise run test-formal` は Pass（13 正規 proptest + 1 deterministic regression）。これは formal property lane の Pass であり、Kani proof の新規実走ではない。`validate-matrix.mjs` は runner registry・matrix・spike/proptest inventory の consistency check として Pass。`mise run test-formal-kani` は NotRun で、理由は後述する。既存 Kani verdict/cost evidence を転記しただけで、新しい proof pass を主張しない。

## Canonical verification

| 検証 | コマンド | exit code | verdict | 証跡 |
| --- | --- | ---: | --- | --- |
| fmt | `mise run fmt` | 0 | Pass | `fmt.txt`, `fmt.exitcode` |
| formal property lane | `mise run test-formal` | 0 | Pass | `test-formal.txt`, `test-formal.exitcode` |
| matrix validation | `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` | 0 | Pass | `validate-matrix.txt`, `validate-matrix.exitcode` |
| pre-commit hygiene | `mise exec -- prek run --all-files` | 0 | Pass（再実行） | `prek.txt`, `prek.exitcode` |
| lease diff（補助証拠。canonical = mise/prek） | `git diff --name-only origin/main...HEAD` | 0 | Pass | `lease-diff.txt` |

### fmt

`cargo fmt --all -- --check` が exit 0。変更は Rust code を持たないが、正規コマンドとして実施した。

### formal property lane

`cargo test --locked -p al-media --test formal_wav --test formal_containers` が exit 0。

- `formal_containers`: 7 passed / 0 failed。
- `formal_wav`: 7 passed / 0 failed。
- 内訳は 13 正規 proptest + 1 deterministic regression。deterministic regression `terminal_chunk_boundaries_follow_pad_and_exact_end_contract` は proptest 件数に含めない。
- 出力中の `mbx[warning]` は managed target/cache の観測警告であり、test failure ではない。警告を抑制していない。

### matrix validation

最終出力:

```text
validate-matrix: PASS canonical=63 local=44 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30
```

script は `tools/run-formal-kani.mjs`、formal test file、matrix、evidence path を read-only で照合し、runner registry・group membership・Property ID・canonical 63 harness・spike exclusion・proptest inventory・evidence path existence・unknown harness・matrix 漏れ・重複を fail-closed に検査した。

### prek

初回実行では、新規 evidence 内の trailing whitespace と biome formatting が検出され exit 1 だった。Completion Gate 対応後の再検証では、capture した `test-formal.txt` の end-of-file newline 不足が検出され exit 1 だった。いずれも本 slice の evidence/script 内の問題だったため修正し、最終再実行で全 hook Pass・exit 0 を確認した。lease 外の修正は行っていない。

最終 hook 結果:

- trim trailing whitespace: Passed
- fix end of files: Passed
- mixed line ending: Passed
- fix utf-8 byte order marker: Passed
- check yaml: Passed
- check toml: Passed
- detect private key: Passed
- check illegal windows names: Skipped（対象ファイルなし）
- biome check --write: Passed
- actionlint (changed workflows): Passed
- check-ci-workflow: Passed
- check-ci-tracker-workflows: Passed

### lease diff（補助証拠）

最終 HEAD では `git diff --name-only origin/main...HEAD` の出力が lease 内 25 件だけである。`lease-diff.txt` はこの triple-dot コマンドの出力である。初回 evidence 作成中には two-dot `git diff --name-only origin/main` で 23 件と記録していたが、その後 `verification.md` と `lease-diff.txt` 自身を evidence へ追加したため、最終 commit ベースでは 25 件になった。両者は計測時点とコマンドが違うだけで、禁止 path に diff がないという判断は同じである。`crates/`、`tools/`、`.github/`、`POLICIES.md`、`AGENTS.md`、`Cargo.toml`、`Cargo.lock`、docs index（`docs/**/README.md`）に diff はない。これは補助証拠であり、canonical verification は mise/prek の結果である。

## 実行しなかった検証と理由

| 検証 | verdict | 理由と後続 |
| --- | --- | --- |
| `mise run test-formal-kani` | selected groups Pass / full lane NotRun | 初回 consolidation slice では再実行しなかったが、後続 implementation slice で変更 group を実走した。最新 `wav-pcm-conversion` は post-revert 4/4 Pass、近傍 `wav-pcm-layout` 1/1・`wav-range` 2/2 Pass。未変更 group と全件 laneを Pass と書かない。 |
| `mise run check al-media` / `mise run lint al-media` / `mise run test al-media` | Pass for wav-pcm-conversion / NotApplicable for doc-only consolidation | 初回 consolidation は Rust code 非変更のため NotApplicable。最新 WAV PCM conversion slice は production helper extraction を含み、3 lane とも exit 0。formal property lane も exit 0。 |
| post-merge CI / Daily | NotRun | workflow_dispatch-only の CI 形態であり、branch push evidence を統合証拠としない。merge後対象 SHA の CI/Daily は Coordinator が確認する。 |
| Lean solver/proof | Unsupported / NotRun | Lean 採否は open decision。本 slice は候補範囲を記録するだけで実施しない。 |

## Coverage/cost verification summary

- canonical harness: 76。
- canonical local proof: 57。matrix に転記した既存 verdict は全件 Pass evidence。
- legacy inventory: 19。`detect_format_signature_rules` は small legacy proof として Pass、残り 18 件は timeout/NotRun inventory であり Required assurance に使わない。
- spike excluded: 12。canonical coverage に混ぜていない。
- 正規 proptest: 13。deterministic regression: 1。
- Property: 30。
- stream-copy cost cliff: `mp4_extract_sample_bytes_first_error_bounded_exact` は 3 entry/10 byte/最大 6 byte output で post-revert 259.420 s・max RSS 3526920 KiB。4+ entries・任意長 Vec・multi-chunk・parser integration へ直接拡張しない根拠として `cost-comparison.md` に記録した。
- 旧 whole-call timeout は proof 完了コストにしていない。canonical/direct/post-revert/cache 条件をまたぐ速度比・メモリ削減率は計算していない。

## Approval-required decision

既存 Required を弱める再分類は適用していない。`coverage-matrix.json` の `approval_required_decisions` は空である。dynamic arbitrary length・parser integration・公開 API 全体 no-panic・diagnostics・I/O・allocation を local proof Pass の範囲から外す記述は、既存 boundary rule に従う手法適合の明確化であり、Property requirement state の引き下げではない。

## 2026-11-30 update: MP4 PCM decode validation/order proof

`mp4-pcm-decode` group を matrix に追加した。post-revert canonical lane は 5/5 pass、89.121 s、max RSS 507660 KiB。mutation lane は validation frame stride を `width` へ縮める変更を `mp4_decode_pcm_validation_bounded_exact` が `VERIFICATION:- FAILED` で検出し、byte-for-byte revert 後に再 Pass した。当時の validator は `validate-matrix: PASS canonical=68 local=49 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30`。詳細は `../al274-mp4-pcm-decode-proof/verification.md` と `ledger.json` を参照する。Property 全体、mono/3+ channel、1/3+ frame、任意長 stream、float conversion、parser integration、公開 API 全体 no-panic は NotRun のままである。

## 2026-11-30 update: WAV PCM layout scalar validation proof

`wav-pcm-layout` group を matrix に追加した。post-revert canonical lane は 1/1 pass、12.699 s、max RSS 259864 KiB。mutation lane は production helper の byte_rate equality 判定反転を `wav_pcm_layout_validation_exact` が `VERIFICATION:- FAILED` で検出し、byte-for-byte revert 後に再 Pass した。validator は `validate-matrix: PASS canonical=70 local=51 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30`。詳細は `../al274-wav-pcm-layout-proof/verification.md` と `ledger.json` を参照する。data length/frame alignment、PCM conversion、Vec decode、chunk scan、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic は NotRun のままである。

## 2026-11-30 update: WAV PCM integer conversion proof

`wav-pcm-conversion` group を matrix に追加した。post-revert canonical lane は 4/4 pass、25.610 s、max RSS 320196 KiB。pre-mutation lane は 4/4 pass、31.093 s、max RSS 320680 KiB。mutation lane は production の 24-bit sign extension 除去を `wav_pcm_integer_sample_width24_exact` が `VERIFICATION:- FAILED` で検出し、byte-for-byte revert 後に再 Pass した。validator は `validate-matrix: PASS canonical=74 local=55 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30`。詳細は `../al274-wav-pcm-conversion-proof/verification.md` と `ledger.json` を参照する。f32 NaN payload/sign exactness、writer encode clamp/round/cast、data length/frame alignment、frame interleaving、Vec decode、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic は NotRun のままである。

## 2026-11-30 update: WAV PCM float conversion proof

`wav-pcm-float-conversion` group を matrix に追加した。canonical final lane は 2/2 pass、14.427 s、max RSS 317700 KiB。solver-cost spike は f32 0.45607886 s solver / 6.92 s wall / 320296 KiB、f64 0.15849112 s solver / 8.93 s wall / 313784 KiBで、予算内のため canonical 採用した。mutation lane は production f32 byte order reversal を `wav_pcm_float32_sample_exact` が `VERIFICATION:- FAILED` で検出し、byte-for-byte revert 後に 2/2 pass した。validator は `validate-matrix: PASS canonical=76 local=57 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30`。詳細は `../al274-wav-float-conversion-proof/verification.md` と `ledger.json` を参照する。f32 NaN payload/sign exactness、writer encode、frame interleaving、Vec decode、parser integration、公開 API 全体 no-panic は NotRun のままである。

## 残件

- float writer encode scalar と f32 NaN payload/sign、WAV-WRITER-009。
- MP4/AVI residual と完全 cost matrix。
- runner/assurance pack/Daily 集約の tactical redesign。
- 全体 mutation matrix。
- legacy whole-call proof の retire 判定。
- Lean 採否。
- Required 検証の実走完遂と Issue close 判定。
- docs index（`docs/**/README.md`）は Worker が編集せず、Coordinator が統合時に整備する。

## 2026-12-01 update: WAV writer integer encode proof

`wav-writer-integer-encode` を追加し、79 canonical / 60 local に同期した。
post-revert canonical は 3/3 Pass、37.871 s、632612 KiB。
S24 byte window の mutation では width24 の scalar equality が
`VERIFICATION:- FAILED` となり、byte-for-byte revert 後に再 Pass した。
validator は `validate-matrix: PASS canonical=79 local=60 legacy=19 spike_excluded=12 proptest=13 deterministic=1 properties=30`。
[今回の検証](../al274-wav-writer-integer-encode-proof/verification.md) に
Windows native、WSL2 の raw proof と近傍再実行、旧 whole-call との限定的な比較を記録した。
WAV-PCM-CONV-007 Property 全体は NotRun を維持する。

## 2026-12-02 JST update: MP4 PCM fixed small float ordering

`mp4-pcm-decode` が validation 1、integer ordering 4、float ordering 2 の計 7 件になった。post-revert は 7/7 Pass、106.755 秒、517,060 KiB。float sample 順を反転すると幅別 2 件がともに値と NaN 分類の assertion で失敗した。従来の全域 float scalar proof と、有限 alphabet を使う stream proof は別の保証であり、MP4-PCM-EXTRACT-007 全体は NotRun。

Windows x86_64 で `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` は exit 0、85 canonical / 66 local / 19 legacy。[検証結果](../al274-mp4-pcm-float-order-proof/verification.md) と [validator 出力](../al274-mp4-pcm-float-order-proof/native/validate-matrix.txt) を参照。

## 2026-12-01 update: MP4 PCM float scalar decode

`mp4-pcm-float-conversion` を追加し、83 canonical / 64 local に同期した。
復元後の正規 lane は 2/2 Pass、13.687 s / 321,780 KiB。両 helper の
endian mutation を検出し、バイト単位の復元を確認した。
Windows の `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`
は exit 0（[出力](../al274-mp4-pcm-float-conversion-proof/native/validate-matrix.txt)）。
[検証結果](../al274-mp4-pcm-float-conversion-proof/verification.md) に近傍と限定比較を記録した。
MP4-PCM-EXTRACT-007 Property 全体は NotRun を維持する。
更新後の `origin/main`（`45f5c1d`）を取り込んで再実行し、復元後の
正規 lane は 2/2 Pass、17.085 s / 322,620 KiB。現在の matrix は
[再実行 verdict](../al274-mp4-pcm-float-conversion-proof/recheck-main-45f5c1d/kani-canonical/verdict.json)
を参照する。

## 2026-12-01 update: WAV writer float encode proof

`wav-writer-float-encode` を追加し、81 canonical / 62 local に同期した。
post-revert canonical は 2/2 Pass、56.483 s、317640 KiB。
両幅の byte 順反転を `VERIFICATION:- FAILED` で検出し、完全復元後に再 Pass。
Windows x86_64 で `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`
は exit 0（[出力](../al274-wav-writer-float-encode-proof/native/validate-matrix.txt)）。
[今回の検証](../al274-wav-writer-float-encode-proof/verification.md) に
WSL2 の raw proof・近傍再実行・限定的な旧新比較を記録した。
WAV-PCM-CONV-007 Property 全体は NotRun を維持する。

## 2026-12-04 update: MP4 C1 two-chunk append composition

`mp4-c1-chunk-loop` を追加し、114 canonical / 95 local に同期した。post-revert canonical lane は 1/1 Pass、42.596 s、max RSS 323256 KiB。mutation lane は production `append_chunk_samples` の `idx` 更新を checked add 前へ移す変更を `mp4_c1_two_chunk_append_composition_bounded_exact` が `assertion failed: idx == expected_idx` / `VERIFICATION:- FAILED` で検出し、byte-for-byte revert 後に再 Pass した。validator は `validate-matrix: PASS canonical=114 local=95 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30`。詳細は `../al274-mp4-c1-chunk-loop/verification.md` と `ledger.json` を参照する。この proof は exact sizes len=2、spc 1+1、固定 distinct sd representative の finite composition に限られる。production `build_chunk_map` loop 全体、3+ chunk、spc!=1、nonempty prefix、missing/trailing size exhaustion、full symbolic sd、arbitrary-length production connection、MP4-PCM-EXTRACT-007 Property overall は NotRun のままである。

## 2026-12-06 update: MP4 C1 symbolic index quantification

`mp4-c1-caller-adapter` の terminal proof に C1-PC-OL1b finite-shape symbolic index quantification を追加した。harness 登録数は変わらず、121 canonical / 102 local / 19 legacy / spike excluded 12 / proptest 14 / deterministic regression 22 のままである。post-revert canonical lane は 2/2 Pass、199.528 s、max RSS 5,082,488 KiB。terminal proof は 77.437 s、3,465,944 KiB。production seam の `chunk_offsets[chunk_i]` を `chunk_offsets[0]` へ変える mutation を、terminal proof の symbolic index accepted exactness assertion が `VERIFICATION:- FAILED` で検出した。byte-for-byte revert（SHA-256 `912023fcfbd07334f9bd766b32fc34968709539043bb00197506306575bcac0a`、cmp exit 0）後に canonical lane が再 Pass した。

MP4 C1 周辺 regression は `mp4-c1-arbitrary-caller` 1/1、`mp4-c1-caller-success` 1/1、`mp4-c1-caller-loop` 2/2、`mp4-c1-size-exhaustion` 1/1、`mp4-c1-chunk-loop` 1/1、`mp4-c1-production-seam` 1/1、`mp4-pcm-connection` 4/4、`mp4-table-chunk-map` 14/14 がすべて Pass。validator は `validate-matrix: PASS canonical=121 local=102 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30`。詳細は `../al274-mp4-c1-symbolic-index/verification.md` を参照する。arbitrary prefix allocation との合成、whole outer-loop arbitrary composition/induction、Vec frame/allocation、sentinel conversion、spc!=1、stsc expansion、cross-language equivalence、parser whole-call、Property overall は NotRun のままである。

## 2026-12-10 update: current controlled assurance-pack measurement

現行 125 canonical / 106 local / 19 legacy / spike excluded 12 / proptest 14 / deterministic regression 22 / Property 30 の registry に対し、legacy inventory を除く 106 canonical local Required proof を 1 回の controlled assurance-pack lane で実行した。run `controlled-assurance-pack-2026-12-09T19-34-42-250Z` は 106/106 Pass、lane wall time 3119.432 s、observed attempt elapsed 3117.062 s、max observed proof RSS 4,215,860 KiB、missing/extra/Timeout/NotRun attempt 0 だった。測定対象 SHA は `3d117bafbb2d69ddb78baa8f98c59bffa4664ed0`。詳細は [controlled measurement verification](../al274-cost-matrix-completion/verification.md) を参照する。

この slice では production code、proof harness、oracle、runner registry を変更していない。matrix generator/validator は、完全な現行測定があるのに過去の 85 member pack を示す `current_registry_extension` の NotRun placeholder を残さないように同期した。validator は controlled measurement の member 集合を現行 registry と照合し、106/106 canonical local row の Pass mutation evidence path も fail-closed で検査する。`coverage-matrix.md` に `undefined` が出力される生成漏れも検出対象へ追加した。

最終 validator 出力は `validate-matrix: PASS canonical=125 local=106 legacy=19 spike_excluded=12 proptest=14 deterministic=22 properties=30`。mutation lane 自体は製品/proof 非変更のため再実行せず、既存の mutation-fail/revert 証跡を照合した。controlled lane の member Pass を Property overall Pass へ引き上げていない。MP4-PCM-EXTRACT-007 の arbitrary-length production connection、caller-loop composition、allocation/Vec growth、parser integration、compressed codec semantics、AVI の arbitrary walker/multi-packet/interleaving/任意 format/parser integration は NotRun residual として残る。
