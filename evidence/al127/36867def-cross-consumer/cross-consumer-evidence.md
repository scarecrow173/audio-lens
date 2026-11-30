# AL#127 fixed tuple cross-consumer evidence（ruviform `36867def`）

## 対象 tuple と境界

| element | SHA |
| --- | --- |
| ruviform candidate | `36867defc8db395768ddf397bfe746466dcb8542` |
| audio-lens | `19cde3dac6468dd189fe242d533edddfc7dae9e8` |
| synvelis | `4d0ce65ecb9efef5ea58b7d73df207cacf598461` |

この slice は cross-consumer evidence の記録に限定する。production code、`Cargo.toml`、`Cargo.lock`、`mise.toml`、CI workflow、ruviform/synvelis リポジトリは変更していない。ruviform upstream main は dispatch 時点で `c6cee58f516e285abdc043413eb0516a6132c3eb` へ進んでいたが、これは residual work の pin bump 候補であり、本 slice では採用しない。

workflow_dispatch の ref は `main`（head `c6cee58f…`）だった。workflow は dispatch ref 側を証拠器の供給元として使い、検証対象 tuple は input と artifact の `shaMatch` で固定する。`36867def…` から `c6cee58f…` まで `.github/workflows/consumer-verify.yml` と `ci/consumer-verify/` に差分がないことを read-only clone で確認した。記録は [lane-output/workflow-provenance.txt](lane-output/workflow-provenance.txt)。

## workflow_dispatch と foreground watch

| 項目 | 値 |
| --- | --- |
| dispatch 時刻 | 2026-11-30T08:46:09Z |
| workflow | `consumer-verify.yml`（scarecrow173/ruviform） |
| run | 46384534996 |
| run URL | <https://github.com/scarecrow173/ruviform/actions/runs/46384534996> |
| inputs | `ruviform_rev=36867defc8db395768ddf397bfe746466dcb8542`、`audiolens_ref/audiolens_expected_sha=19cde3dac6468dd189fe242d533edddfc7dae9e8`、`synvelis_ref/synvelis_expected_sha=4d0ce65ecb9efef5ea58b7d73df207cacf598461` |
| extra tasks | 両 consumer とも省略（既定空）。`extra-aggregate` lane が `skipped` なのはこの入力を表す |
| foreground watch | `gh run watch 46384534996 -R scarecrow173/ruviform --exit-status`、exit 0 |
| run 結果 | completed / success、8m56s。preflight 25s、verify-synvelis 7m33s、verify-audiolens 8m20s、summary 3s |

watch の terminal capture は [lane-output/gh-run-watch.log.txt](lane-output/gh-run-watch.log.txt)、run/job metadata は [lane-output/workflow-run.json](lane-output/workflow-run.json) と [lane-output/workflow-jobs.json](lane-output/workflow-jobs.json) に保存した。

## artifact と summary provenance

| artifact | GitHub artifact digest | 保存 JSON の SHA-256 | upload step |
| --- | --- | --- | --- |
| `consumer-evidence-audiolens-attempt-1` | `sha256:0d0b08eacf7fa56b910d07fa8c39baf0a599f22dd97e0c02208ebfe87c774c53` | `73d87b56f482bfa0830027cabc0ff601a4e36818e92352cd582442a0b78c4bba` | success |
| `consumer-evidence-synvelis-attempt-1` | `sha256:4a8479b80f12dbe4539046967f1e782bda3a7026804ce1dd54f4c43464d554df` | `01683ce83abcd47c1db74a07682bb52c83f35df8846253b6979d0d7c7ed651bf` | success |

両 artifact は expired=false で、保存先は [artifacts/](artifacts/)。artifact API の raw response は [lane-output/workflow-artifacts.json](lane-output/workflow-artifacts.json)。`Record evidence + status` と `Upload evidence artifact` は両 consumer job で success、`Aggregate evidence table` と `Enforce not-run-is-not-pass` は summary job で success だった。`Cleanup credential` は両 job で skipped だが、これは preflight が anonymous access mode を選び SSH credential を install しなかったためであり、cleanup の欠落ではない。

機械可読の lane 集約は [lane-output/cross-consumer-summary.json](lane-output/cross-consumer-summary.json)、表形式は [lane-output/cross-consumer-lane-outcomes.md](lane-output/cross-consumer-lane-outcomes.md) に保存した。

## exact SHA 照合

| consumer | requested ref | expected SHA | resolved SHA | shaMatch | access mode | evidence generatedAt |
| --- | --- | --- | --- | --- | --- | --- |
| audio-lens | `19cde3dac6468dd189fe242d533edddfc7dae9e8` | `19cde3dac6468dd189fe242d533edddfc7dae9e8` | `19cde3dac6468dd189fe242d533edddfc7dae9e8` | true | anonymous | 2026-11-30T08:54:56.813Z |
| synvelis | `4d0ce65ecb9efef5ea58b7d73df207cacf598461` | `4d0ce65ecb9efef5ea58b7d73df207cacf598461` | `4d0ce65ecb9efef5ea58b7d73df207cacf598461` | true | anonymous | 2026-11-30T08:54:10.736Z |

両 artifact とも contract は `consumer-verify-tuple/v2`、candidate ruviform rev は `36867defc8db395768ddf397bfe746466dcb8542`、run id は `46384534996`、run attempt は `1` だった。

## lane outcome の分類

### AudioLens 独立 lane

AudioLens consumer status は **pass**（pass=18、fail=0、notRun=1、unsupported=2、skipped=1）。fail はなく、manifest pin、cargo fetch/single-SHA guard、`check-ruviform-lock`、`check-full`、CLI smoke build、headless dependency guard、`test-full`、rf628 oracle、OBS logging/non-interference oracle、UI vendor/typecheck/test、GUI boundary/fake semantic が pass だった。

独立 oracle の識別子は次のとおり。

| case | outcome | oracle | fixture_version |
| --- | --- | --- | --- |
| `audiolens-rf628-oracle` | pass | `rf628_oracle` | `ruviform-audio-test-0.1.0@36867defc8db395768ddf397bfe746466dcb8542` |
| `audiolens-obs-logging-oracle` | pass | `observability` | なし（versioned fixture 利用を示さないため artifact も未記録） |
| `audiolens-obs-noninterference-oracle` | pass | `obs_noninterference` | なし（同上） |

Pass に繰り上げない行は次のとおり。

| case | outcome | 分類 |
| --- | --- | --- |
| `audiolens-gui-consumer-side` | not_run | Consumer 通常 View/Domain headless fixture 未実装。Owner は AL #127 |
| `audiolens-gui-real-window` | unsupported | GUI-L2 real-window capability は ubuntu headless にない。RF #631 + AL #127 |
| `audiolens-macos-os` | unsupported | 本 run は ubuntu のみで、macOS 実測ではない |
| `audiolens-extra-aggregate` | skipped | extra_tasks が空のため実行条件を満たさない。pass/fail ではない |

### Synvelis 独立 lane

Synvelis consumer status は **pass**（pass=19、fail=0、notRun=2、unsupported=3、skipped=1）。fail はなく、manifest pin、cargo fetch/single-SHA guard、`check-ruviform-rev`、`check-full`、`test-full`、RT no-alloc、headless dependency guard、rf628 oracle 2 件、OBS logging oracle、UI headless/build、GUI boundary/fake semantic が pass だった。

独立 oracle の識別子は次のとおり。

| case | outcome | oracle | fixture_version |
| --- | --- | --- | --- |
| `synvelis-rf628-oracle` | pass | `rf628_oracle` | `ruviform-audio-test-0.1.0@36867defc8db395768ddf397bfe746466dcb8542` |
| `synvelis-rf628-oracle-rt-alloc` | pass | `rf628_oracle_rt_alloc` | `ruviform-audio-test-0.1.0@36867defc8db395768ddf397bfe746466dcb8542` |
| `synvelis-obs-logging-oracle` | pass | `logging` | なし（versioned fixture 利用を示さないため artifact も未記録） |
| `synvelis-obs-noninterference-oracle` | not_run | `obs_noninterference` | なし。canonical test file/command 未定義、Owner は scarecrow173/synvelis#28 |

Pass に繰り上げない行は次のとおり。

| case | outcome | 分類 |
| --- | --- | --- |
| `synvelis-obs-noninterference-oracle` | not_run | PCM/RT/Project logging/privacy non-interference oracle の canonical test file/command 未定義 |
| `synvelis-gui-consumer-side` | not_run | Consumer 通常 View/Domain headless fixture 未実装。Owner は SV #176/#177 |
| `synvelis-gui-real-window` | unsupported | GUI-L2 real-window capability は ubuntu headless にない |
| `synvelis-plugin-native-dock` | unsupported | EXT-L3 test-plugin/native dock capability はこの run で提供されない |
| `synvelis-macos-os` | unsupported | 本 run は ubuntu のみで、macOS 実測ではない |
| `synvelis-extra-aggregate` | skipped | extra_tasks が空のため実行条件を満たさない。pass/fail ではない |

## AudioLens 側 pin guard と OBS/logging oracle の再確認

Windows x86_64 headless worker で canonical の mise task を実行した。対象 checkout は audio-lens `19cde3dac6468dd189fe242d533edddfc7dae9e8`、ruviform lockfile resolved SHA は `36867defc8db395768ddf397bfe746466dcb8542`。logs/meta は [lane-output/](lane-output/)、集約は [lane-output/local-verification-summary.json](lane-output/local-verification-summary.json)。

| コマンド | exit | wall | 結果 |
| --- | ---: | ---: | --- |
| `mise run check-ruviform-lock` | 0 | 595ms | Pass。25 packages が単一 SHA `36867def…` |
| `mise run check-ruviform-rev` | 0 | 488ms | Pass。25 lockfile sources、lockfile-primary、no vendor tree |
| `mise run test al-cli --test observability` | 0 | 27,981ms | Pass。13 passed / 0 failed |
| `mise run test al-cli --test obs_noninterference` | 0 | 22,884ms | Pass。2 passed / 0 failed |
| `mise exec -- prek run --all-files` | 0 | 6,982ms | Pass。文書作成前 tree の全 hook pass。最終 tree の再実行結果は文末に記録する |

これらは Windows local/headless OS-L1 の証拠であり、GUI-L2、EXT-L3、macOS/Linux OS-L1、merge 後 main SHA の CI 証拠ではない。

## 判定と残件

本 run は fixed tuple に対する exact consumer-verify evidence として有効である。AudioLens lane と Synvelis lane はどちらも artifact 上 `status=pass` で、tuple の expected/resolved SHA 照合も一致した。ただし、この pass は ubuntu-latest 上の cross-consumer workflow の範囲に限る。GUI-L2 real window、EXT-L3 native dock、macOS/Linux OS-L1、consumer-local Full CI、rf#281 の最終 acceptance Pass へは昇格しない。

残件は次のとおり。

- ruviform `c6cee58f…` 以降への pin bump、rf#1071/#1072 API の AudioLens 側消費。
- real GUI-L2、EXT-L3、macOS/Linux OS-L1、consumer-local Full CI。
- Synvelis canonical obs non-interference oracle（Owner: scarecrow173/synvelis#28）、Consumer 通常 View/Domain headless fixture。
- rf#281 close 判定、AL#127 tracker close。
- docs index 更新（Coordinator が統合時に整備）。

## 最終 tree 再検証

最終 staged tree に対する `mise exec -- prek run --all-files` は exit 0 で全 hook pass だった。log/meta は [lane-output/prek-run-all-files-final-staged.log.txt](lane-output/prek-run-all-files-final-staged.log.txt) と [lane-output/prek-run-all-files-final-staged.meta](lane-output/prek-run-all-files-final-staged.meta)。この最終検証は docs/evidence 追加後の tree に対する衛生チェックであり、統合 CI の代用ではない。
