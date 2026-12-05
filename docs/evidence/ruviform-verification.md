---
id: "EVID-tL6qRwXzPbNsYjKfVmHd"
type: "evidence"
status: "approved"
title: "検証記録: Ruviform 移行・pin 更新・契約 API・消費者 oracle"
created: "2026-11-19"
updated: "2026-12-01"
owners: []
relations:
  source: []
  changes:
    added: []
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on: []
  blocks: []
  supersedes: []
  superseded-by: []
  related: []
  refines: []
  refined-by: []
  derives-from: []
  derived-by: []
  verifies: []
  verified-by: []
  references: []
  defers: []
  deferred-by: []
---

# 検証記録: Ruviform 移行・pin 更新・契約 API・消費者 oracle

Ruviform 依存・pin 更新・契約 API 採用・consumer oracle に関する検証の事実記録。

## AL#101 f64 カーネル置換

- Golden 比較(`tools/baseline/compare.mjs`、rel 1e-9/abs 1e-12): 9 run を #98 凍結 golden と比較。差分 kind は `tolerance`/`value` のみ、missing/added/type/行数差 0。最大相対 ≈1.9e-8(`transfer_h_t` fingerprint `sum`)、`values/*` 要素は最大 ~2e-7・典型 ~1e-9、`candidates.rows` `measured` は ~1e-17 最終桁差。原因は scalar vs SIMD の累積順序差。
- baseline 差分ファイル(`issue-101-baseline/<run>-diff.txt`): canonical/aa/resume 各 45、small 1149、variant-desync 20、variant-clipping 42、variant-reverb 31、variant-filter 37、variant-clicks 51。この件数セットが後続の「#101 既知」分類列に完全一致で流用。
- 性能(small run): e2e ネット -1.7%(124612→122529ms)。microbench: analyze_pair +33%、stft +25%、corr0 sweep 4.0x、NCC plan +23%、conv +45%。e2e ネット中立だがカーネル単位退行は scalar 化の既知トレードオフ。
- 検証: fmt/`cargo test --workspace`(golden 19 件)・clippy・`cargo build --release`・`check-cli-headless`(al-math 除去)・`verify-toolchain` 全 pass。

## AL#102 責務分離

- 全 9 run の全差分が 2 クラスに機械分類され unexplained 0: (1) #101 既知クラス(surface/path/kind 完全一致)、(2) #100 decoder provenance(`*/params/decoder/*`、各 run 130-160 件)。baseline 差分ファイル `issue-102-baseline/*-diff.txt`(canonical/aa/resume 各 175=45+130、small 1309=1149+160)。
- `cargo test -p al-analysis -p al-locate` 全 pass(bit-exact 特性テスト `a7_freq_lr_coherence_is_bit_exact` 等、golden 19+16 件)。

## AL#103 回帰検証

- Live Job(`ingest,locate,cheap_analysis,reference_analysis,expensive_analysis,dataset,export` を Visualization なしで実行): 全 stage completed、`analysis/visualization/` 未生成のまま `export/analysis/`+`export_manifest.json`+`golden/snapshot.json`+`report.html`/`report.data.js` 生成。
- resume: locate 完了時点で kill → `al resume` で完走 → `resume` vs `canonical` **0 diffs**。`aa` vs `canonical` 0 diffs(実行間決定性)。
- headless reader 検証: table `events/candidates` 36 rows、`locate/summary` 2 rows、tensor `features/cheap|expensive|reference`、audio `inputs/*.wav`、json `locate/<src>/<cap>.json`。
- Provenance 確認: decoder attempts(backend=`ruviform`、version=`e467ccb…`、outcome、reason)、`settings.ruviform`{io=[ruviform-io-symphonia, ruviform-io-avi], rev, video_path=native_dib}、AAC-in-MP4→unscaled_interleaved_f64le 変換履歴。
- 検証: `mise run fmt`/`check`/`lint`/`test`/`build` 全 pass(全 41 セクション、新規契約テスト含む)。

## AL#104 最終撤去

- Golden 回帰(9 run): 全差分が既知 4 クラス(#101/#104 rev/#100/#106 期待)に帰属・unexplained 0。`golden/inputs/IN-#*/metadata.json` の `decoder.version`/`settings.ruviform.rev`/`attempts/N.version` が全件 Cargo.lock rev と一致。
- 性能(#98 凍結 `performance.json` 比較): e2e 8/9 run で中立〜改善(-8.2%〜+0%)、small は計測分散で +5.0%/-1.3%。locate -12.6%〜+0.7%、reference_analysis +14.6〜19.8%、expensive_analysis +33.9〜58.3%(絶対差 +1.6〜+3.4s)、export -36.1〜-38.4%(report.html 撤去由来)。
- bench: `bench_dsp` legacy_fft 4M 325.0ms→ruviform fft 184.6ms/plan 再利用 120.6ms/rfft 68.5ms。`bench_residual` sub_scaled 1src -19%・2src -53%。`bench_alloc` analyze_pair -2.7%/prepare_residual -35.8%。
- 検証: fmt/check/lint/test/build/verify-toolchain/check-cli-headless/`cargo build --release -p al-cli` 全 pass、`cargo test -p al-media -p al-locate -p al-analysis` 全 pass。

## AL#133 mixed-radix FFT pin bump

- Golden 差分(pre-pin vs post-pin): canonical/aa/resume 各 1257、small 1741、variant-desync 1050。structural・decision-path(offset/lag/time_map/accepted)は全 run 0。rev-stamp は想定内 provenance 差、tolerance は score/peak_to_background/peak_ratio_12 等(canonical `peak_to_background` 最大 ~6.4%)。
- **canonical e2e +10.2%/locate +17.1% の net 回帰を観測**(ruviform 側の変換長/mode 選択に起因、AL consumer 境界では回避策を取らず pin は Issue #133 の指示どおり採用)。変換長は narrow/widen/full で -2.3%〜-49.3% 削減するが tpl≈sig メソッドは direct→FFT 反転で悪化。
- 計測ノイズ管理: 並行負荷時は span busy/call が歴代の 3-6 倍に膨らむため初回を棄却しアイドル時再計測を採用。

## AL#117 + RF#167-170 契約 API 採用

- Golden 回帰(9 run): 全差分が機械分類に帰属・unexplained 0。分類表に `#117`=stamp `params/ruviform` key、`#170`=stable_id、`#104`=rev 一致の直接検証を追加。
- `complex_solve_matches_csolve_bit_exact`、records.rs stamp 形状・params 保持・rev 一致、cheap.rs IPD/self_sim `corr0` oracle `to_bits` 一致、normalize stable_id 改ざん検知を追加。
- `mise run fmt`/`check`/`lint`/`test`(46 suite 全 ok・0 failed)/`build`/`verify-toolchain`(1.99.0)/`check-cli-headless` 全 pass。

## AL#127 ruviform pin 87a7ba8f 追従

- candidate tuple: ruviform `87a7ba8ff3fbe6d4502bea27d152d7f74c105899` / AL pin bump commit `67cc975ec651e502ad863c24db1db104cfe025b3` / lockfile resolved `87a7ba8ff3fbe6d4502bea27d152d7f74c105899`。25 個の ruviform package が単一 SHA に解決され、manifest 非変更を維持。
- `Cargo.lock` 差分は 25 個の ruviform source fragment と `gpui` 0.2.2 の registry→`scarecrow173/gpui` tag `v0.2.2-rf2`（peeled `b3144f286b942fbb5f478da73db13a826cef054a`）source switch のみ。package 追加・削除や無関係 version bump はなし。
- 差分評価: `ruviform-audio` ProbeDeck capture push bugfix、`ruviform-plugin-core`/`plugin-host` の wire v5→v9・`Plugin::buses` Option 化、`ruviform-ui` Input/CommandParams、`ruviform-ui-gpui` IMM32/native surface 変更を分類。AL は plugin host/device boundary を消費せず、UI 新 API も未消費。詳細は `evidence/al127/87a7ba8f-verification.md`。
- 検証: pin guard、`cargo fetch --locked`、analysis/service/CLI/GUI check/test、UI typecheck/test、GPUI check/lint/test/build、real-headless blocked-probe、prek が全て exit 0。`test al-analysis` は rf628 oracle を含む 151 tests pass。`build-ui-gpui` は gpui fork 経由の `al-desktop` Native Build/Link 合格。
- upstream `87a7ba8f` 自体の covering CI run はなし。ancestor `ab6dc99f` の `ci` run 45749815004・`daily-ci` run 45749786810 は success で、`ab6dc99f..87a7ba8f` は production code 差分なし。interactive real GUI/pixel/IME、macOS/Linux、cross-consumer tuple、upstream main `0fb97d1b` は Deferred/後続。

## AL#127 ruviform pin eea9e209 追従

- candidate tuple: ruviform `eea9e2090a23e24dd5cd7a0799b25175c91cad9c` / AL pin bump commit `4c8f2b7f9702ea4bc9a6bc01b4168e34719696a2` / lockfile resolved `eea9e2090a23e24dd5cd7a0799b25175c91cad9c`。25 個の ruviform package が単一 SHA に解決され、manifest 非変更を維持。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみ。package 追加・削除や無関係 version bump はなく、`gpui` fork source は前 slice から既存で本 slice の新規差分ではない。
- 差分評価: `ruviform-media-core` の plan-owned musical transport と `SpanSink` 破壊的 signature、`ruviform-audio`/plugin bridge/core の transport handoff、`ruviform-audio-test` の test runtime 適合、`ruviform-ui` IPC decision core、`ruviform-ui-test` EOF 分類を分類。AL direct use は PCM oracle のみで、AL 側コード適合は不要だった。詳細は `evidence/al127/eea9e209-verification.md`。
- 検証: pin guard、`cargo fetch --locked`、analysis/service/CLI/GUI check/test、UI typecheck/test、GPUI check/lint/test/build、real-headless blocked-probe、prek が全て exit 0。`test al-analysis` は rf628 oracle を含む 151 tests pass、`test-ui-gpui` は 118 tests pass、`build-ui-gpui` は gpui fork 経由の `al-desktop` Native Build/Link 合格。
- upstream `eea9e209` では `ci` run 46134393707 が success。`consumer-verify` run 46144010070 は verify-audiolens success / verify-synvelis failure / summary failure で、cross-consumer tuple は未解決のまま後続。interactive real GUI/pixel/IME、macOS/Linux、外部実機は Deferred/後続。

## AL#127 ruviform pin ef848f5c 追従

- candidate tuple: ruviform `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` / AL pin bump commit `7ba93586d62f7e60a26659efb03bcc75dfdc4dea` / lockfile resolved `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11`。25 個の ruviform package が単一 SHA に解決され、manifest 非変更を維持。
- 起稿後に upstream main は `697f7377de1abdaa9e2586134d52625aaf9b70e5` まで進行したが、read-only clone で実測した `ef848f5c..697f7377` は 1 commit/4 files の docs/evidence-only drift であり、Coordinator 決定どおり target freeze `ef848f5c` を維持。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみ。package 追加・削除や無関係 version bump はなく、`gpui` fork source は前 slice から既存で本 slice の新規差分ではない。
- 差分評価: rf#1015 の `SampleFormat::ALL` additive inventory/io-wav formal 整理、rf#1070 `HostError::PermissionDenied`、rf#1071 scoped offline render attestation、rf#1072 coordinated state capture foundation（wire v11）を分類。AL direct use は `al-media` の `SampleFormat` map と rf628 oracle の `ruviform-audio-test`/`SampleRate` のみで、plugin/offline/state capture API は direct use 0 件。`ruviform-audio`/plugin chain は `al-analysis` の dev-dependency `ruviform-audio-test` 経由の transitive compile surface。詳細は `evidence/al127/ef848f5c-verification.md`。
- 検証: pin guard、`cargo fetch --locked`、analysis/service/CLI/GUI check/test、UI typecheck/test、GPUI check/lint/test/build、real-headless blocked-probe、prek が全て exit 0。`test al-analysis` は rf628 oracle を含む 151 tests pass、`test-ui` は 113 tests pass、`test-ui-gpui` は 118 tests pass、OBS noninterference oracle は 2 tests pass、`build-ui-gpui` は gpui fork 経由の `al-desktop` Native Build/Link 合格。
- target `ef848f5c` exact の upstream `ci`/`consumer-verify` run は未観測で NotRun/unknown。ancestor `0cd61a31` の upstream `ci` run 46240110193 success と `e3f65016` head の consumer-verify run 46175125070 success は参考証拠であり target exact Pass に昇格しない。interactive real GUI/pixel/IME、macOS/Linux、外部実機、cross-consumer tuple は Deferred/後続。
- PR #308 の direct consumer oracle lane（`evidence/al127/ef848f5c-headless-oracle/headless-oracle.md`）では、ruviform target `ef848f5c` に対する Windows/headless lane で `test al-media` 223 pass、`test al-locate` 95 pass + 2 ignored、`test al-job` 40 pass、`test al-dataset` 46 pass を記録した。media ingest の無音独立 fixture、device underrun、ignored test、real GUI-L2、macOS/Linux、cross-consumer exact verify は Pass へ繰り上げない。
- 同 lane の repin前 `mise run bench-frozen` は exit 1 で、kernel 4 cell pass・pipeline の lag/stage/rep divergence 0・性能閾値内だったが、pipeline 3 cell で fingerprint pin diff 各 11 のため fail だった。当時は candidate review 未実施であり、behavior diff の有無は未確定と記録した。
- 本 baseline review slice（`evidence/al127/ef848f5c-baseline-review/baseline-review.md`）では、candidate を生成して pinned baseline と file-level で比較し、11件/cell の fingerprint diff が decoder/feature provenance rev stamp に完全帰属することを artifact hash reverse-check で確認した。added/missing path 0、lag/stage/rep divergence 0、decision path/artifact 構造の未説明差 0、性能は旧 pin 閾値内だったため、runbook に従って approval 付きで repin した。
- repin後の `mise run bench-frozen` は exit 0、wall time 339,222ms で、kernel 4 cell と pipeline 3 cell の 7 cell がすべて pass、pipeline fingerprint pin diff は 0 だった。これは Windows/headless のローカル検証であり、merge 後 main SHA の CI 証拠、3OS CI、real GUI/EXT、cross-consumer exact verify、次回 pin bump は引き続き後続とする。


## AL#127 ruviform pin 36867def 追従

- candidate tuple: ruviform `36867defc8db395768ddf397bfe746466dcb8542` / lockfile resolved `36867defc8db395768ddf397bfe746466dcb8542` / branch `chore/127-ruviform-pin-36867def-new`。25 個の ruviform package が単一 SHA に解決され、manifest 非変更を維持。Worker 開始時・最終確認とも upstream main は target と一致し drift なし。
- base lockfile pin は起稿前提の `eea9e209` ではなく `ef848f5c`（rf#1072 merge commit）だったため、指定全量 `eea9e209..36867def`（25 commits/275 files）を再分類しつつ、新規 consumer 差分は `ef848f5c..36867def`（16 commits/179 files）として評価した。起稿メモの `36867def..697f7377` drift は実測では成立せず、`697f7377` は target の ancestor。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみ。package 追加・削除や無関係 version bump はない。
- 差分評価: 新規導入層で AL lock 内 production src diff を持つのは `ruviform-audio-plugin-bridge` のみで、capture provenance 付き offline render attestation（`OfflineRenderScope::capture`/`OfflineRenderEvidenceRef::capture`、positive Verified は Agreed capture/VerifiedAgreement/stable boundary/CoordinatedCapture/ExactEchoConsumed/SaveState byte oracle を要求）が入る。rf#1083 の scoped capability `Verified` は fixture-private opt-in seam の測定条件に限定。rf#1081 は upstream consumer-verify workflow の OBS oracle wiring、rf#1085 は fixed tuple ruviform `ef848f5c` の evidence で target exact ではない。AL direct use は従来どおり `SampleFormat` map と rf628 oracle のみで、plugin/offline/state capture API direct use 0 件。transitive compile surface（dev-dependency `ruviform-audio-test` 経由）として非退行を確認。詳細は `evidence/al127/36867def-verification.md`。
- 検証: pin guard、`cargo fetch --locked`、analysis/service/CLI/GUI check/test、UI typecheck/test（113 pass）、GPUI check/lint/test（118 pass）/build、real-headless blocked-probe（fail-closed 維持）、test-formal（14 pass）、prek が全て exit 0。`test al-analysis` は rf628 oracle を含む 151 tests pass、OBS noninterference oracle は 2 tests pass（candidate SHA 紐づけ）。
- target `36867def` exact の upstream `ci` run 46342654418 は success（23/23 jobs）だが upstream covering evidence であり AL 受入の代用にしない。target exact の upstream `consumer-verify` run は未観測で NotRun/unknown。interactive real GUI/pixel/IME、macOS/Linux、外部実機、cross-consumer tuple、rf#1071/rf#1072 API の AL 側消費は Deferred/後続。rollback 条件は直前 pin `ef848f5c` への lockfile-primary 復帰手順として evidence に記録。
- 本 baseline review slice（`evidence/al127/36867def-baseline-review/baseline-review.md`）では、repin前 `mise run bench-frozen --test` が exit 1、kernel 4 cell pass・pipeline lag/stage/rep divergence 0・pipeline fingerprint pin diff 各 11 を確認した。candidate 生成では初回 run の AVI cell が OS error 5 を 1 rep で観測したため採用せず、再実行 candidate（wall 323,304ms、全 cell errors=0）を review 対象にした。
- 同 review では pinned/candidate を file-level で比較し、pipeline 3 cell とも added/missing path 0・value mismatch 11 file を確認した。artifact hash reverse-check では、raw artifact 内の新旧 ruviform rev 置換だけで pinned/candidate 双方へ 0 diff で再帰でき、11件/cell の fingerprint diff は decoder/feature provenance rev stamp に完全帰属すると分類した。decision path、lag、time map、artifact 構造の未説明差は観測されなかった。e2e `work` の -3 byte は fingerprint gate 対象外の raw byte context 差と記録した。
- candidate measured は kernel ratio 66.480/12.406/58.686/11.681（full_ncc/band_ncc/gcc_phat/spectral_envelope）、pipeline norm ratio 5.897/6.073/9.052（e2e/avi/mp4）、locate norm ratio 3.312/3.378/3.599 で、いずれも旧 pinned baseline の閾値内だったため approval 付きで repin した。
- repin後の `mise run bench-frozen` は exit 0、wall time 295,026ms、7 cells pass。pipeline fingerprint pin diff は 0、lag/stage/rep divergence 0、pipeline wall median は e2e 9.171s / AVI 9.177s / MP4 14.234s。これは Windows/headless のローカル検証であり、merge 後 main SHA の CI 証拠、3OS CI、real GUI/EXT、cross-consumer exact verify、次回 pin bump は引き続き後続とする。

## AL#127 fixed tuple cross-consumer evidence（ruviform `36867def`）

- fixed tuple: ruviform `36867defc8db395768ddf397bfe746466dcb8542` / audio-lens `19cde3dac6468dd189fe242d533edddfc7dae9e8` / synvelis `4d0ce65ecb9efef5ea58b7d73df207cacf598461`。workflow inputs は consumer ref と expected SHA を同じ 40hex に固定し、extra_tasks は既定空。ruviform upstream main は `c6cee58f516e285abdc043413eb0516a6132c3eb` へ進んでいたが、本 slice では pin bump せず、workflow/evidence emitter は dispatch ref `main` から供給された（target から dispatch head まで workflow と `ci/consumer-verify` に差分なし）。
- exact upstream `consumer-verify` run 46384534996（<https://github.com/scarecrow173/ruviform/actions/runs/46384534996>、2026-11-30T08:46Z dispatch、8m56s）を foreground `gh run watch 46384534996 -R scarecrow173/ruviform --exit-status` で待ち、completed/success（exit 0）を確認した。artifact `consumer-evidence-audiolens-attempt-1` / `consumer-evidence-synvelis-attempt-1` を取得し、run/job metadata、artifact digest、lane outcome、cleanup/upload/summary step の分類を `evidence/al127/36867def-cross-consumer/` に保存した。
- AudioLens 独立 lane: artifact status **pass**（pass=18/fail=0/notRun=1/unsupported=2/skipped=1）。expected/resolved SHA は `19cde3d…` で shaMatch=true。manifest pin、single-SHA lock guard、check/test-full、rf628 oracle、OBS logging/non-interference oracle、UI headless、GUI boundary/fake semantic が pass。`audiolens-gui-consumer-side` は fixture 未実装で not_run、`audiolens-gui-real-window` と `audiolens-macos-os` は unsupported。`extra-aggregate` skipped は extra_tasks 空を表し、pass/fail ではない。
- Synvelis 独立 lane: artifact status **pass**（pass=19/fail=0/notRun=2/unsupported=3/skipped=1）だが、pass/NotRun を分離する。expected/resolved SHA は `4d0ce65…` で shaMatch=true。rf628 oracle 2 件と OBS logging oracle は pass、Synvelis canonical obs non-interference oracle は canonical test file/command 未定義のため not_run、consumer-side GUI fixture は not_run、real-window/native dock/macOS は unsupported。Synvelis lane全体の passを OBS non-interference Pass や GUI/EXT/macOS Pass に昇格しない。
- AudioLens 側再確認（Windows x86_64 headless、canonical = mise）: `mise run check-ruviform-lock` exit 0（25 packages・単一 SHA）、`mise run check-ruviform-rev` exit 0、`mise run test al-cli --test observability` exit 0（13 passed/0 failed）、`mise run test al-cli --test obs_noninterference` exit 0（2 passed/0 failed）。`mise exec -- prek run --all-files` も exit 0。詳細は `evidence/al127/36867def-cross-consumer/cross-consumer-evidence.md`。
- この cross-consumer exact evidence は ubuntu-latest 上の workflow 証拠であり、GUI-L2 real window、EXT-L3 native dock、macOS/Linux OS-L1、consumer-local Full CI、rf#281 acceptance Pass、merge 後 main SHA の CI 証拠には昇格しない。ruviform `c6cee58f` 以降への pin bump、rf#1071/#1072 API の AL 側消費、real GUI/EXT、macOS/Linux、consumer-local Full CI、rf#281 close 判定、Issue close は residual work として残る。

## AL#127 ruviform pin f4d1334e 追従

- candidate tuple: ruviform `f4d1334ef22af7b9781b27166c763512e8b1f44c` / branch `chore/127-ruviform-pin-f4d1334e` / lockfile resolved `f4d1334ef22af7b9781b27166c763512e8b1f44c`。25 個の ruviform package が単一 SHA に解決され、manifest 非変更を維持。Worker 開始時・最終確認（2026-11-30T13:27:49Z）とも upstream main は target と一致し drift なし。audio-lens `origin/main` も base `fadd09be1631114f476208099d7e1f2b6dd9990d` のまま。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみ（25 insertions/25 deletions）。package 追加・削除や無関係 version/source bump はなく、`Cargo.toml` 非変更。
- 差分評価: `36867def..f4d1334e` は 13 commits/150 files（+27,059/−1,927）。rf#1071 digest runtime/host provenance と wire v12、rf#1072 expiry/echo-mismatch negative evidence と Created boundary、rf#1009 xrun diagnostics/non-notification capture contract、rf#1089 read-only parameter fixture、rf#1090 post-attach contract/`ParameterSnapshot` vocabulary を分類。AL direct use は従来どおり `SampleFormat` map と rf628 oracle のみで、plugin/offline/state capture/parameter vocabulary direct use 0 件。`ruviform-audio`/plugin chain は dev-dependency `ruviform-audio-test` 経由の transitive compile surface。詳細は `evidence/al127/f4d1334e-verification.md`。
- 検証: pin guard、`cargo fetch --locked`、analysis/service/CLI/GUI check/test、UI typecheck/test（113 pass）、GPUI check/lint/test（118 pass）/build、real-headless blocked-probe（fail-closed 維持）、test-formal（14 pass）が exit 0。`test al-analysis` は rf628 oracle を含む 151 tests pass、OBS noninterference oracle は 2 tests pass（candidate SHA 紐づけ）。文書追加後の最終 tree では `mise run fmt` と `mise exec -- prek run --all-files` も実施し、結果を `evidence/al127/f4d1334e-verification.md` に記録する。
- target `f4d1334e` exact の upstream `ci`/`consumer-verify` run は 2026-11-30T13:26:14Z/13:27:49Z の再クエリで未観測（`[]`）で NotRun/unknown。interactive real GUI/pixel/IME、macOS/Linux、外部実機、cross-consumer tuple、rf#1071/rf#1072/rf#1090 系 API の AL 側消費は Deferred/後続。rollback 条件は直前 pin `36867def` への lockfile-primary 復帰手順として evidence に記録。

## AL#127 fixed tuple cross-consumer evidence（ruviform `f4d1334e`）

- fixed tuple: ruviform `f4d1334ef22af7b9781b27166c763512e8b1f44c` / audio-lens `365053ba2f44b655e7a1b19572635ac5951a1ab6` / synvelis `e4296c688270daf0e0189c671bd1c1931618cbf6`。workflow inputs は consumer ref と expected SHA を同じ 40hex に固定し、extra_tasks は既定空。ruviform upstream main は `6d1a121acfcd788dd323719f7ad5d4765c64a14e` へ進んでいたが、本 slice では pin bump せず、workflow/evidence emitter は dispatch ref `main` から供給された（target から dispatch head まで workflow と `ci/consumer-verify` に差分なし）。
- exact upstream `consumer-verify` run 46477000731（<https://github.com/scarecrow173/ruviform/actions/runs/46477000731>、2026-11-30T17:46Z dispatch、12m57s）を foreground `gh run watch 46477000731 -R scarecrow173/ruviform --exit-status` で待ち、completed/success（exit 0）を確認した。artifact `consumer-evidence-audiolens-attempt-1` / `consumer-evidence-synvelis-attempt-1` を取得し、run/job metadata、artifact digest、lane outcome、cleanup/upload/summary step の分類を `evidence/al127/f4d1334e-cross-consumer/` に保存した。
- AudioLens 独立 lane: artifact status **pass**（pass=18/fail=0/notRun=1/unsupported=2/skipped=1）。expected/resolved SHA は `365053b…` で shaMatch=true。manifest pin、single-SHA lock guard、check/test-full、rf628 oracle、OBS logging/non-interference oracle、UI headless、GUI boundary/fake semantic が pass。`audiolens-gui-consumer-side` は fixture 未実装で not_run、`audiolens-gui-real-window` と `audiolens-macos-os` は unsupported。`extra-aggregate` skipped は extra_tasks 空を表し、pass/fail ではない。
- Synvelis 独立 lane: artifact status **pass**（pass=19/fail=0/notRun=2/unsupported=3/skipped=1）だが、pass/NotRun を分離する。expected/resolved SHA は `e4296c6…` で shaMatch=true。rf628 oracle 2 件と OBS logging oracle は pass、Synvelis canonical obs non-interference oracle は canonical test file/command 未定義のため not_run、consumer-side GUI fixture は not_run、real-window/native dock/macOS は unsupported。Synvelis lane全体の passを OBS non-interference Pass や GUI/EXT/macOS Pass に昇格しない。
- AudioLens 側再確認（Windows x86_64 headless、canonical = mise）: `mise run check-ruviform-lock` exit 0（25 packages・単一 SHA）、`mise run check-ruviform-rev` exit 0、`mise run test al-cli --test observability` exit 0（13 passed/0 failed）、`mise run test al-cli --test obs_noninterference` exit 0（2 passed/0 failed）。`mise exec -- prek run --all-files` も exit 0。詳細は `evidence/al127/f4d1334e-cross-consumer/cross-consumer-evidence.md`。
- この cross-consumer exact evidence は ubuntu-latest 上の workflow 証拠であり、GUI-L2 real window、EXT-L3 native dock、macOS/Linux OS-L1、consumer-local Full CI、rf#281 acceptance Pass、merge 後 main SHA の CI 証拠には昇格しない。ruviform `6d1a121` 以降への pin bump、rf#1071/#1072/rf#1090 系 API の AL 側消費、real GUI/EXT、macOS/Linux、consumer-local Full CI、rf#281 close 判定、Issue close は residual work として残る。

## AL#127 Ruviform pin ffc2aecb 追従

- 固定候補 `ffc2aecb03355c5eaecc90373d5441e33a27ee17` を AL `dfa778dc22bb19900173b78df00f2a5200114441` で検証した。`Cargo.lock` の Ruviform 25 source fragment のみ更新し、manifest は未変更。vendor `REV` も一致した。上流 main は検証中に `4ad7e1e1` へ進んだため、固定候補と区別する。
- rf1072 の capture 証拠、rf1090 の host/wire・bridge・adapter、rf1009 の driver/xrun 差分を分類した。AL は Plugin/Device の新 API を利用しない。plugin-core/host/bridge は分析テストの推移依存としてコンパイルを確認した。
- Windows headless の既存 oracle、CLI 非依存性、GPUI Native Build/Link と blocked-probe、OBS 個別 lane（2 件）を確認し、この検証範囲で採用と判断した。exact upstream CI/consumer-verify は未観測。実 GUI・外部実機・他 OS・cross-consumer の受入は別 gate とする。コマンド、採否、復帰条件は[実行記録](../../evidence/al127/ffc2aecb-verification.md)を参照。

## AL#127 Ruviform pin 4ad7e1e1 追従

- 固定候補 `4ad7e1e1bbadbac4c018fdd01689bf765eb5b491` を AL `14ac8829cf5942945c5723e251a92c096e62f880` で検証した。`Cargo.lock` は Ruviform 25 source fragment のみ更新し、manifest は未変更。vendor `REV` は固定候補と一致した。
- 上流差分は RFDP の CLAP/VST3 テスト fixture と関連 lane・文書。fixture は AL lock 外、本番 adapter・wire・共有メモリと AL の直接利用 API は未変更。
- Windows headless の既存 oracle、OBS 個別 lane 2 件、CLI 非依存性、GPUI Native Build/Link と blocked-probe を確認し、本 slice の範囲で採用。exact upstream CI/consumer-verify は未観測。実 GUI・外部実機・3OS 統合 CI・cross-consumer は別の判定である。コマンド、対象 SHA、復帰条件は[実行記録](../../evidence/al127/4ad7e1e1-verification.md)を参照。

## AL#127 Ruviform pin 8c1db4a3 追従

- 候補 `8c1db4a30af5190730aa67efac5379e19ffd167b` を AudioLens base `8028f7e45fef6dbd72fe34d3408203888439e767` で検証。候補の `Cargo.lock` は Ruviform 25 source fragment のみを更新し、vendor `REV` と一致した。
- 上流 8 commits / 138 files のうち、本番変更は GPUI の Input 実装と Plugin の非活性化・実 ABI 接続である。AudioLens は Input と実 Plugin ABI を利用しないが、既存 GPUI 実装を直接利用し、Plugin core/host を分析テストの推移依存に持つ。仮想 Audio driver の診断と MIDI 比較は製品実行経路外。
- Windows headless の pin guard、fmt/check/test、UI/GPUI test と `al-desktop` の Native Build/Link、property test、OBS noninterference、prek が通過し、この slice では採用。blocked-probe の実 Window 9 件は NotRun。
- [設計](../designs/ruviform-8c1db4a3-rev-watch.md)・[仕様](../specs/ruviform-8c1db4a3-rev-watch.md)・[検証仕様](../test-specs/ruviform-8c1db4a3-rev-watch.md)・[実行記録](../../evidence/al127/8c1db4a3-verification.md)。実 GUI・外部接続・macOS/Linux・exact upstream CI/consumer-verify・cross-consumer は別判定。

## AL#127 Ruviform pin a1dec6e1 追従

- 固定候補 `a1dec6e1bcc9a30afa3c9137d803f598b9cf41db` を AudioLens 検証 merge commit `90bd08efcf5b7bb9938370399fcca4e12b08897e` で検証した。pin 更新 commit は `9aeec594381e2b285df935f226d156e5d5fbee12`、`Cargo.lock` resolved SHA は固定候補と一致し、25 個の ruviform package が単一 SHA で解決された。upstream main は検証中に `629e26a3c18491f22c73436af7cc67bf896b2c79`（1 commit / 16 files ahead）へ進行したが、Coordinator 決定どおり固定候補を維持し、drift として記録した。
- `8c1db4a3..a1dec6e1` は 10 commits / 61 files。plugin process outcome observability、real-window focus seed、device/driver/probe、test oracle、docs/evidence を分類した。AudioLens に plugin host/bridge direct use はなく、direct use は rf628 deterministic PCM fixture/oracle と既存 `ruviform-ui-gpui` 利用に限る。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみで、manifest・無関係依存の変更はない。vendor `REV` は固定候補と一致した。
- 最新 `origin/main` `80f96386a178b618afaed8038bc46f9608b94cc7` 取り込み後の Windows headless lane は全て exit 0。media 241 pass、analysis 151 pass（rf628 oracle 7 pass を含む）、service 11 pass、CLI 50 pass、GUI 100 pass、formal property 14 pass、OBS noninterference 2 pass、TypeScript UI 113 pass、GPUI 118 pass。`al-desktop` Native Build/Link と fail-closed blocked-probe（実 Window 9件 NotRun）も確認した。
- target exact `a1dec6e1` の upstream `ci` / `consumer-verify` は未観測で NotRun/unknown。観測されたのは `virtual-audio-driver-probe` run `46958106697` success のみ。interactive GUI-L2、EXT-L3、macOS/Linux、cross-consumer tuple、Kani、性能非回帰、merge後統合 CI は Pass に昇格しない。
- [設計](../designs/ruviform-a1dec6e1-rev-watch.md)・[仕様](../specs/ruviform-a1dec6e1-rev-watch.md)・[検証仕様](../test-specs/ruviform-a1dec6e1-rev-watch.md)・[実行記録](../../evidence/al127/a1dec6e1-verification.md)。rollback は `node tools/update-ruviform-rev.mjs 8c1db4a30af5190730aa67efac5379e19ffd167b` → `mise run sync-ui-deps` → pin guard 再実行。

## AL#127 Ruviform pin 00d1aa2c 追従

- 固定候補 `00d1aa2c4f2b68f545fa8e0898a51d238964b1ef` を AudioLens base `80e762724322f3d41969290650ba6df9de57830f`、pin commit `fb220710da92864a4ad005ffa7b9197389fdd5ea` で検証した。upstream main は `29ee79587b4c80327e7a6532722a7a519a976c52`（tooling/docs/evidenceのみ、1 commit/10 files）へ進行したが、固定候補を維持した。
- `a1dec6e1..00d1aa2c` は 20 commits/203 files。L1 endpoint detach receipt、delivery budget oracle、rf1118 scheduling/timestamp probes、SysVAD comparison lane、vendored CPAL を分類した。AL direct use は rf628 deterministic PCM fixture/oracle のみで、plugin host/bridge は dev-dependency 経由の transitive compile surface。`ruviform-audio-device` の timestamp 修正と vendored CPAL は AL lock 外。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみ。package 追加・削除、無関係 version/source bump、gpui source switch はなく、manifest 非変更。vendor `REV` も一致した。
- Windows headless lane は exit 0。analysis 151 pass（rf628 oracle含む）、service 11 pass、CLI 50 pass、GUI 100 pass、TypeScript UI 113 pass、GPUI 118 pass、formal property 14 pass、OBS noninterference 2 pass。CLI headless境界、`al-desktop` Native Build/Link、fail-closed blocked-probe、prek を確認した。
- target exact `00d1aa2c` の upstream `ci`/`consumer-verify` は未観測で NotRun/unknown。直近 ancestor `f9985c4c` の run successは target exact Pass に昇格しない。interactive GUI-L2、EXT-L3、macOS/Linux、cross-consumer tuple、Kani、性能非回帰、merge後統合CIは別判定。
- [設計](../designs/ruviform-00d1aa2c-rev-watch.md)・[仕様](../specs/ruviform-00d1aa2c-rev-watch.md)・[検証仕様](../test-specs/ruviform-00d1aa2c-rev-watch.md)・[実行記録](../../evidence/al127/00d1aa2c-verification.md)。rollback は `node tools/update-ruviform-rev.mjs a1dec6e1bcc9a30afa3c9137d803f598b9cf41db` → `mise run sync-ui-deps` → pin guard 再実行。

## AL#127 Ruviform pin 15a2d0ca 追従

- 固定候補 `15a2d0ca618cfb6d5f28aea81c753982590a8a1d` を AudioLens pin commit `a2378a0137eb5489953e9ef7e1c6c18f4e6b2349` で検証した。`Cargo.lock` resolved SHA は固定候補と一致し、25 個の ruviform package が単一 SHA で解決された。upstream main は作業開始時と pin 更新後の実測で候補と一致し、drift はなかった。
- `00d1aa2c..15a2d0ca` は 4 commits / 20 files。rf1118 upstream SysVAD comparison の endpoint contract 診断 lane 修正、closeout evidence 再評価、docs index 同期を分類した。crate production source、crate test、manifest、workflow、vendor の差分はなく、AL lock の 25 package に新しい挙動変更は入らない。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみで、manifest・無関係依存・gpui source の変更はない。vendor `REV` は固定候補と一致した。
- Windows headless lane は exit 0。analysis 151 pass（rf628 oracle 7 pass を含む）、service 11 pass、CLI 50 pass、GUI 100 pass、TypeScript UI 113 pass、GPUI 118 pass、formal property 14 pass、OBS noninterference 2 pass。CLI headless 境界、`al-desktop` Native Build/Link、fail-closed blocked-probe（実 Window 9件 NotRun）も確認した。
- target exact `15a2d0ca` の upstream `ci` / `daily-ci` / `consumer-verify` は未観測で NotRun/unknown。直近 ancestor `9a965005` の `upstream-sysvad-comparison` run `47139955001` success は target exact Pass に昇格しない。interactive GUI-L2、EXT-L3、macOS/Linux、cross-consumer tuple、Kani、性能非回帰、merge 後統合 CI は別判定。
- [設計](../designs/ruviform-15a2d0ca-rev-watch.md)・[仕様](../specs/ruviform-15a2d0ca-rev-watch.md)・[検証仕様](../test-specs/ruviform-15a2d0ca-rev-watch.md)・[実行記録](../../evidence/al127/15a2d0ca-verification.md)。rollback は `node tools/update-ruviform-rev.mjs 00d1aa2c4f2b68f545fa8e0898a51d238964b1ef` → `mise run sync-ui-deps` → pin guard 再実行。

## AL#127 Ruviform pin b50dd296 追従

- 固定候補 `b50dd296acee936bb218fd7c4a3e4c708f4da951` を AudioLens pin commit `f1b19fb985cc18d6ea27a2617558e62460c570e6` で検証した。`Cargo.lock` resolved SHA は固定候補と一致し、25 個の ruviform package が単一 SHA で解決された。upstream main は作業開始時と最終確認時の実測で候補と一致し、drift はなかった。
- `15a2d0ca..b50dd296` は 17 commits / 167 files。lock 内では `ruviform-audio-test` だけに additive な PCM transfer/precision oracle 追加があり、既存 rf628 API の実装差分はない。`ruviform-audio-device`、driver、tooling、workflow、docs/evidence の差分は AL 依存木外として分類した。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみで、manifest・無関係依存・gpui source の変更はない。vendor `REV` は固定候補と一致した。
- Windows headless lane は exit 0。analysis 151 pass（rf628 oracle 7 pass を含む）、service 11 pass、CLI 50 pass、GUI 100 pass、TypeScript UI 113 pass、GPUI 118 pass、formal property 22 pass、OBS noninterference 2 pass。CLI headless 境界、`al-desktop` Native Build/Link、fail-closed blocked-probe（実 Window 9件 NotRun）も確認した。
- target exact `b50dd296` の upstream `ci` / `daily-ci` / `consumer-verify` は未観測で NotRun/unknown。`ci-issue-tracker-reconcile` run `47349103142` success は製品検証の covering CI ではない。直近 ancestor `f8d6d7e5` の `ci` run `47318050683` / `daily-ci` run `47317987734` success は target exact Pass に昇格しない。interactive GUI-L2、EXT-L3、macOS/Linux、cross-consumer tuple、Kani、性能非回帰、merge 後統合 CI は別判定。
- [設計](../designs/ruviform-b50dd296-rev-watch.md)・[仕様](../specs/ruviform-b50dd296-rev-watch.md)・[検証仕様](../test-specs/ruviform-b50dd296-rev-watch.md)・[実行記録](../../evidence/al127/b50dd296-verification.md)。rollback は `node tools/update-ruviform-rev.mjs 15a2d0ca618cfb6d5f28aea81c753982590a8a1d` → `mise run sync-ui-deps` → pin guard 再実行。

## AL#127 Ruviform pin 9b9cf71e 追従

- 固定候補 `9b9cf71e6d848247399491ded86372d17445727c` を AudioLens pin commit `40fdac885587c821b01d79f8bfca9ddacda3b55d` で検証した。`Cargo.lock` resolved SHA は固定候補と一致し、25 個の ruviform package が単一 SHA で解決された。upstream main は作業開始時は候補と一致したが、最終確認時は `a7d36141f349ea7c1634c6718cf6aaef61a9dfb3` へ進んだ。drift は 1 commit / 2 files の docs/evidence で、固定候補は `9b9cf71e` に固定した。
- `b50dd296..9b9cf71e` は 1 commit / 5 files。lock 内では `ruviform-audio-test` だけに additive な endian repacking oracle 追加があり、既存 rf628 API の実装差分はない。新 API と transfer/precision oracle の AL direct use は 0 件で、既存 direct use は rf628 fixture/oracle に限られる。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみで、manifest・無関係依存・gpui source の変更はない。upstream `ui/` TypeScript source に差分はなく、vendor `REV` は固定候補と一致した。
- Windows headless lane は exit 0。media 264 pass、analysis 151 pass（rf628 oracle 7 pass を含む）、service 11 pass、CLI 50 pass、GUI 100 pass、TypeScript UI 113 pass、GPUI 118 pass、formal property 22 pass、OBS noninterference 2 pass。CLI headless 境界、`al-desktop` Native Build/Link、fail-closed blocked-probe（実 Window 9件 NotRun）も確認した。
- target exact `9b9cf71e` の upstream `ci` / `daily-ci` / `consumer-verify` は未観測で NotRun/unknown。check runs は 0 件、commit status は `pending` / 0 件だった。rf#1181 は upstream Full CI failure tracker だが target exact 証拠ではない。interactive GUI-L2、EXT-L3、macOS/Linux、cross-consumer tuple、Kani、性能非回帰、merge 後統合 CI は別判定。
- [設計](../designs/ruviform-9b9cf71e-rev-watch.md)・[仕様](../specs/ruviform-9b9cf71e-rev-watch.md)・[検証仕様](../test-specs/ruviform-9b9cf71e-rev-watch.md)・[実行記録](../../evidence/al127/9b9cf71e-verification.md)。rollback は `node tools/update-ruviform-rev.mjs b50dd296acee936bb218fd7c4a3e4c708f4da951` → `mise run sync-ui-deps` → pin guard 再実行。

## AL#127 Ruviform pin cdabcbfd 追従

- 固定候補 `cdabcbfd6316a840172f82b4421d6f1b91cea7b9` を AudioLens pin commit `8d445f016d504a7b9c20a95d3e54c3e59c51dbfc` で検証した。`Cargo.lock` resolved SHA は固定候補と一致し、25 個の ruviform package が単一 SHA で解決された。upstream main は作業開始時と最終確認時の実測で候補と一致し、drift はなかった。
- `9b9cf71e..cdabcbfd` は 5 commits / 50 files。lock 内では `ruviform-audio-test` だけに additive/test-only な float-integer PCM conversion oracle と endian witness 更新があり、既存 rf628 API の実装差分はない。新 API の AL direct use は 0 件で、既存 direct use は rf628 fixture/oracle に限られる。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみで、manifest・無関係依存・gpui source の変更はない。upstream `ui/` TypeScript source に差分はなく、vendor `REV` は固定候補と一致した。
- Windows headless lane は exit 0。media 264 pass、analysis 151 pass（rf628 oracle 7 pass を含む）、service 11 pass、CLI 50 pass、GUI 100 pass、TypeScript UI 113 pass、GPUI 118 pass、formal property 22 pass、OBS noninterference 2 pass。CLI headless 境界、`al-desktop` Native Build/Link、fail-closed blocked-probe（実 Window 9件 NotRun）も確認した。fresh worktree の npm devDependencies 不足による初回 UI lane 失敗は `mise run setup-ui` 後に同一 canonical lane で exit 0 を確認した。
- target exact `cdabcbfd` の upstream `ci` / `daily-ci` / `consumer-verify` は未観測で NotRun/unknown。`ci-issue-tracker-reconcile` run `47423835813` success は製品検証の covering CI ではない。interactive GUI-L2、EXT-L3、macOS/Linux、cross-consumer tuple、Kani、性能非回帰、merge 後統合 CI は別判定。
- [設計](../designs/ruviform-cdabcbfd-rev-watch.md)・[仕様](../specs/ruviform-cdabcbfd-rev-watch.md)・[検証仕様](../test-specs/ruviform-cdabcbfd-rev-watch.md)・[実行記録](../../evidence/al127/cdabcbfd-verification.md)。rollback は `node tools/update-ruviform-rev.mjs 9b9cf71e6d848247399491ded86372d17445727c` → `mise run sync-ui-deps` → pin guard 再実行。

## AL#127 Ruviform pin 8ed7cd7d 追従

- 固定候補 `8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677` を AudioLens pin commit `28f54bacff34df9bd99c399cedd7d9f367354e9f` で検証した。`Cargo.lock` resolved SHA は固定候補と一致し、25 個の ruviform package が単一 SHA で解決された。upstream main は作業開始時と lane 完了直後は候補と一致したが、PR 作成後の最終確認では `46d2d1a646c73548bc8d131032f49d00cabd91b7`（1 commit / 6 files の consumer-verify wiring/docs/evidence drift）へ進んだ。post-target drift として記録し、固定候補は `8ed7cd7d` に維持した。
- `cdabcbfd..8ed7cd7d` は実測で 3 commits / 14 files。lock 内では `ruviform-audio-test` だけに additive な bit witness describe helper 追加があり、既存 rf628 API の実装差分はない。rf#1171 系の io-wav round-trip oracle 接続は upstream dev-dependency/test に限られ、`ruviform-io-wav` は AudioLens lock に入らない。no-position input provenance test と rf#1186 positive xrun Unsupported 分類も AudioLens 依存木外の test/tool/docs/evidence として分類した。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみで、manifest・無関係依存・gpui source の変更はない。upstream `ui/` TypeScript source に差分はなく、vendor `REV` は固定候補と一致した。
- Windows headless lane は exit 0。media 264 pass、analysis 151 pass（rf628 oracle 7 pass を含む）、service 11 pass、CLI 50 pass、GUI 100 pass、TypeScript UI 113 pass、GPUI 118 pass、formal property 22 pass、OBS noninterference 2 pass。CLI headless 境界、`al-desktop` Native Build/Link、fail-closed blocked-probe（実 Window 9件 NotRun）も確認した。
- target exact `8ed7cd7d` の upstream `ci` run `47470270457` は success。同 SHA の `daily-ci` run `47470243703` は decision-only success、`consumer-verify` は未観測で NotRun/unknown。interactive GUI-L2、EXT-L3、macOS/Linux、cross-consumer tuple、Kani、性能非回帰、merge 後統合 CI は別判定。
- [設計](../designs/ruviform-8ed7cd7d-rev-watch.md)・[仕様](../specs/ruviform-8ed7cd7d-rev-watch.md)・[検証仕様](../test-specs/ruviform-8ed7cd7d-rev-watch.md)・[実行記録](../../evidence/al127/8ed7cd7d-verification.md)。rollback は `node tools/update-ruviform-rev.mjs cdabcbfd6316a840172f82b4421d6f1b91cea7b9` → `mise run sync-ui-deps` → pin guard 再実行。

## AL#127 Ruviform pin 3fcdc3ed 追従

- 固定候補 `3fcdc3ed2f6cc7a88cb4614ac769dac3044d4c3d` を AudioLens pin commit `4a0ec1778401ba02ff6f3014f56e2961e5077daa` で検証した。`Cargo.lock` resolved SHA は固定候補と一致し、25 個の ruviform package が単一 SHA で解決された。upstream main は作業開始時と終了時の両方で固定候補と一致し、post-target drift はなかった。AudioLens `origin/main` も dispatch base `9fcde51f98f463e61c2fc340f2ae9479aa1ce502` から進んでいなかった。
- `8ed7cd7d..3fcdc3ed` は実測で線形 8 commits / 94 files（+3978/−7992）。upstream `crates/`、upstream lock/manifest、AudioLens vendor 対象の `ui/core`/`ui/components`/`ui/binding`/`ui/viz` はすべて diff 0 files。non-crate diff は consumer-verify wiring、rf#1171 ADR、legacy `ui/browser-test`/`ui/showcase` removal、rf#1191 driver/harness、rf#251/rf#1118 closeout docs へ分類した。
- rf#1191 は pinned checkout 内の driver/harness measurement surface の変化だが、AudioLens の `mise.toml`、`tools/`、`.github/` に virtual audio driver/harness provision 経路はない。consumer provisioning benefit、device-loss recovery、EXT-L3 Pass とは記録しない。
- `Cargo.lock` 差分は 25 個の ruviform source fragment のみで、manifest・無関係依存・gpui source の変更はない。vendor `REV` は固定候補と一致した。`crates/al-analysis/tests/rf628_oracle.rs` の変更は不要だった。
- Windows headless canonical lane 29 件はすべて exit 0。media 264 pass、analysis 151 pass（rf628 oracle 7 pass）、service 11 pass、CLI 50 pass、OBS noninterference 2 pass、GUI 100 pass、TypeScript UI 113 pass、GPUI 118 pass、formal property 22 pass。CLI headless 境界、`al-desktop` Native Build/Link、fail-closed blocked-probe（run + 9 cases、実 Window 未開始）も確認した。
- target exact `3fcdc3ed` の upstream `ci`/`daily-ci`/`consumer-verify` は未観測で NotRun/unknown。interactive GUI-L2、EXT-L3、macOS/Linux、cross-consumer tuple、Kani、性能非回帰、merge 後統合 CI は別判定。
- [設計](../designs/al127-ruviform-pin-3fcdc3ed.md)・[仕様](../specs/al127-ruviform-pin-3fcdc3ed.md)・[検証仕様](../test-specs/al127-ruviform-pin-3fcdc3ed.md)・[実行記録](../../evidence/al127/3fcdc3ed-verification.md)。rollback は `node tools/update-ruviform-rev.mjs 8ed7cd7dd8e5e42eb43fe9bc280ed77f1eabd677` → `mise run sync-ui-deps` → pin guard 再実行。

## 未検証・制約

- canonical e2e +10%/locate +17% の net 回帰(#133)は未解消。ruviform 側の `prefers_direct` 係数 8.0 が pow2 radix-4 前提で誤判定すること、Full mode で tpl≈sig の smooth 化恩恵が薄いことを ruviform Issue として起票提案。
- AL#115: decoder 記録値 `e467ccb…` vs lockfile `f3f474b…` の乖離(rev が記録される契約自体は検証済み、#104 で build.rs 導出に解消)。
- 性能比較の #98 基準との定量追跡は tools/baseline 資産の対象。
