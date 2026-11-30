# consumer-verify lane outcome summary

generated_at: 2026-11-30T18:00:44.735Z
run: 46477000731 https://github.com/scarecrow173/ruviform/actions/runs/46477000731
run result: completed/success head=6d1a121acfcd788dd323719f7ad5d4765c64a14e branch=main

## audiolens

- status: pass
- accessMode: anonymous
- tuple: ruviform=f4d1334ef22af7b9781b27166c763512e8b1f44c, requested=365053ba2f44b655e7a1b19572635ac5951a1ab6, expected=365053ba2f44b655e7a1b19572635ac5951a1ab6, resolved=365053ba2f44b655e7a1b19572635ac5951a1ab6, shaMatch=true
- coverage: pass=18 fail=0 notRun=1 unsupported=2 skipped=1
- artifact: artifacts/consumer-evidence-audiolens-attempt-1/consumer-evidence-audiolens.json json_sha256=4c1279d482002a68e4cc158d81d0ae093c6595b7eb89d8d89bea817ed533bfd6 github_artifact_digest=sha256:37ac930abeb60aeed5458eae7f5c72398baa07e6127858605198f32f4582c04b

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
- tuple: ruviform=f4d1334ef22af7b9781b27166c763512e8b1f44c, requested=e4296c688270daf0e0189c671bd1c1931618cbf6, expected=e4296c688270daf0e0189c671bd1c1931618cbf6, resolved=e4296c688270daf0e0189c671bd1c1931618cbf6, shaMatch=true
- coverage: pass=19 fail=0 notRun=2 unsupported=3 skipped=1
- artifact: artifacts/consumer-evidence-synvelis-attempt-1/consumer-evidence-synvelis.json json_sha256=e0460b19b243dda563a0dab77c90200ab7400bb1d4f1b0b35655b1080673db46 github_artifact_digest=sha256:6d6376b277d2e8667e478be01ac146439042df510440c9ba42fb8746f7e43b4e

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
