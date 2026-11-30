# consumer-verify lane outcome summary

generated_at: 2026-11-30T08:58:06.288Z
run: 46384534996 https://github.com/scarecrow173/ruviform/actions/runs/46384534996
run result: completed/success head=c6cee58f516e285abdc043413eb0516a6132c3eb branch=main

## audiolens

- status: pass
- accessMode: anonymous
- tuple: ruviform=36867defc8db395768ddf397bfe746466dcb8542, requested=19cde3dac6468dd189fe242d533edddfc7dae9e8, expected=19cde3dac6468dd189fe242d533edddfc7dae9e8, resolved=19cde3dac6468dd189fe242d533edddfc7dae9e8, shaMatch=true
- coverage: pass=18 fail=0 notRun=1 unsupported=2 skipped=1
- artifact: artifacts/consumer-evidence-audiolens-attempt-1/consumer-evidence-audiolens.json json_sha256=73d87b56f482bfa0830027cabc0ff601a4e36818e92352cd582442a0b78c4bba github_artifact_digest=sha256:0d0b08eacf7fa56b910d07fa8c39baf0a599f22dd97e0c02208ebfe87c774c53

| case_id | outcome | requirement | level | env | oracle | reason |
|---|---|---|---|---|---|---|
| audiolens-dep-access | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-manifest-pin | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-manifest-fetch | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-lock-check | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-check-full | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-cli-smoke-build | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-cli-headless | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-test-full | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-rf628-oracle | pass | Required | OS-L1 | deterministic-backend | rf628_oracle | - |
| audiolens-obs-logging-oracle | pass | Required | OS-L1 | deterministic-backend | observability | - |
| audiolens-obs-noninterference-oracle | pass | Required | OS-L1 | deterministic-backend | obs_noninterference | - |
| audiolens-ui-vendor-sync | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-rev-vendor | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-ui-setup | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-ui-check | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-ui-test | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-extra-aggregate | skipped | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-gui-boundary | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-gui-semantic | pass | Required | OS-L1 | deterministic-backend | - | - |
| audiolens-gui-consumer-side | not_run | Required | OS-L1 | deterministic-backend | - | AL #127 が Owner — Consumer 通常 View/Domain headless fixture 未実装。実装後に extra_tasks/専用 lane で再実行 |
| audiolens-gui-real-window | unsupported | Required | GUI-L2 | real-window | - | RF #631 + AL #127 — ubuntu headless では capability 不足・実機/別 OS Gate で実施 |
| audiolens-macos-os | unsupported | Required | OS-L1 | physical-device | - | 正式受入は対象 revision の macOS 実測が別途必須 — 本 run は ubuntu のみ |

## synvelis

- status: pass
- accessMode: anonymous
- tuple: ruviform=36867defc8db395768ddf397bfe746466dcb8542, requested=4d0ce65ecb9efef5ea58b7d73df207cacf598461, expected=4d0ce65ecb9efef5ea58b7d73df207cacf598461, resolved=4d0ce65ecb9efef5ea58b7d73df207cacf598461, shaMatch=true
- coverage: pass=19 fail=0 notRun=2 unsupported=3 skipped=1
- artifact: artifacts/consumer-evidence-synvelis-attempt-1/consumer-evidence-synvelis.json json_sha256=01683ce83abcd47c1db74a07682bb52c83f35df8846253b6979d0d7c7ed651bf github_artifact_digest=sha256:4a8479b80f12dbe4539046967f1e782bda3a7026804ce1dd54f4c43464d554df

| case_id | outcome | requirement | level | env | oracle | reason |
|---|---|---|---|---|---|---|
| synvelis-dep-access | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-manifest-pin | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-manifest-fetch | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-rev-check | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-check-full | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-test-full | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-test-rt | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-headless-deps | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-rf628-oracle | pass | Required | OS-L1 | deterministic-backend | rf628_oracle | - |
| synvelis-rf628-oracle-rt-alloc | pass | Required | OS-L1 | deterministic-backend | rf628_oracle_rt_alloc | - |
| synvelis-obs-logging-oracle | pass | Required | OS-L1 | deterministic-backend | logging | - |
| synvelis-obs-noninterference-oracle | not_run | Required | OS-L1 | deterministic-backend | obs_noninterference | canonical test file/command 未定義（scarecrow173/synvelis#28 Owner — Synvelis 側で canonical oracle を実装し、file/command を含む consumer ref で再実行。rf628_oracle/rf628_oracle_rt_alloc/test-rt/test-full 代用の偽 pass 禁止） |
| synvelis-ui-vendor-sync | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-ui-setup | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-ui-check | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-ui-test | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-ui-build | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-rev-full | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-extra-aggregate | skipped | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-gui-boundary | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-gui-semantic | pass | Required | OS-L1 | deterministic-backend | - | - |
| synvelis-gui-consumer-side | not_run | Required | OS-L1 | deterministic-backend | - | SV #176/#177 が Owner — Consumer 通常 View/Domain headless fixture 未実装。実装後に extra_tasks/専用 lane で再実行 |
| synvelis-gui-real-window | unsupported | Required | GUI-L2 | real-window | - | RF #631 + SV #176/#177 — ubuntu headless では capability 不足・実機/別 OS Gate で実施 |
| synvelis-plugin-native-dock | unsupported | Required | EXT-L3 | test-plugin | - | RF #388/#389 + RF #630 + SV #176 — Floating/Generic fallback のみの成功は採用 Pass にしない |
| synvelis-macos-os | unsupported | Required | OS-L1 | physical-device | - | 正式受入は対象 revision の macOS 実測が別途必須 — 本 run は ubuntu のみ |

## selected step outcomes

| job | step | status | conclusion |
|---|---|---|---|
| verify-synvelis | Record evidence + status | completed | success |
| verify-synvelis | Upload evidence artifact | completed | success |
| verify-synvelis | Cleanup credential | completed | skipped |
| verify-audiolens | Record evidence + status | completed | success |
| verify-audiolens | Upload evidence artifact | completed | success |
| verify-audiolens | Cleanup credential | completed | skipped |
| summary | Aggregate evidence table | completed | success |
| summary | Enforce not-run-is-not-pass | completed | success |
