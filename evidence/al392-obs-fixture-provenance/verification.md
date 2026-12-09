# AL#392 OBS case artifact provenance 検証記録

## 採否

**Pass（Windows OS-L1 / headless test lane）**。observability の 13 case と obs_noninterference の 2 caseについて、fixture provenance を実際の入力に合わせ、実用的な oracle observation は assertion 前に per-case artifact へ emit する。`emitted-fields-stay-metadata-sized` と `canonical-projection-preserves-semantic-difference` は WAV fixture version を名乗らず `fixture_version: null` になった。

## 対象 tuple

| 項目 | 値 |
| --- | --- |
| AudioLens branch | `scarecrow173/al392-obs-fixture-provenance` |
| AudioLens code/test target SHA | `07f0b54ef8f8afcd8d83d3c41e1d98e39fbf5cb6` |
| ruviform resolved SHA | `39d245889dc875c47ccc6efa29f1fe2522fdc0d9` |
| tuple contract | `consumer-verify-tuple/v2` |
| OS | Windows `x86_64-pc-windows-msvc` |

## 正規検証

| lane | 結果 |
| --- | --- |
| `mise run fmt` | Pass |
| `mise run check al-cli` | Pass |
| `mise run lint al-cli` | Pass |
| env なし `mise run test al-cli --test observability` | Pass（13 passed / 0 failed） |
| env なし `mise run test al-cli --test obs_noninterference` | Pass（2 passed / 0 failed） |
| env あり `mise run test al-cli --test observability` | Pass（13 passed / 0 failed、13 rows / 13 unique case_id / すべて `result=pass`） |
| env あり `mise run test al-cli --test obs_noninterference` | Pass（2 passed / 0 failed、2 rows / 2 unique case_id / すべて `result=pass`） |
| ruviform `ci/consumer-verify/evidence.mjs finalize` strict ingest probe | Pass（`status=pass`、case_results 13+2） |
| `mise exec -- prek run --all-files` | Pass |

env なし確認では専用 artifact directory の file count が 0 だった。env あり artifact では全 row が schemaVersion 1、object valued `expected` / `observed`、同一 consumer / lane / oracle / run / tuple identity を持つ。

## fixture provenance

| case | fixture_version |
| --- | --- |
| observability の WAV-backed 12 case | `al-cli-observability-wav-s16le-mono-48khz-960f@sha256:<wav sha256>` |
| `emitted-fields-stay-metadata-sized` | `null`（in-memory `StubStage` と synthetic capture のみ） |
| `logging-state-does-not-interfere-with-analysis-cli-or-export` | `al-cli-obs-noninterference-wav-s16le-mono-48khz-10s@sha256:dcad8817615ce1b56c67247e9dbc72fca36e8ba4f2afddaf17a1b5b3dab3eefb` |
| `canonical-projection-preserves-semantic-difference` | `null`（synthetic JSON のみ） |

## failure-row evidence

deterministic failure-injection control では、`emitted-fields-stay-metadata-sized` の expected `oversized_field_count` を一時的に `0` から `1` へ改変し、env ありで対象 test だけを実行した。test は exit 101 で失敗し、artifact には `case_id=emitted-fields-stay-metadata-sized`、`result=fail`、`fixture_version=null`、expected `oversized_field_count=1` / observed `0` の row が残った。注入差分は実行後に復元し、working tree への残存がないことを確認した。

artifact write failure negative control では、artifact parent path を regular file に固定して対象 test を実行した。test は exit 101 で失敗し、emitter panic `failed to create OBS case artifact directory` が test failure として現れた。output JSONL は作成されなかった。

## evidence files

- env あり rows: `artifacts/audiolens-obs-logging-oracle-cases.jsonl`, `artifacts/audiolens-obs-noninterference-oracle-cases.jsonl`
- strict ingest 入力/出力: `artifacts/audiolens-lanes.jsonl`, `artifacts/consumer-evidence-audiolens.json`
- failure injection row: `artifacts/failure-injection-cases.jsonl`
- control exit codes: `artifacts/failure-injection-exit-code.txt`, `artifacts/artifact-write-failure-exit-code.txt`
- 実行ログ: `logs/`

## 残る制限

- process spawn や test fixture setup 自体が失敗した場合は、complete な expected/observed object を構成できないため row を emit せず test failure になる。この境界は両 test file の comment に明示した。
- 本 evidence は Windows headless lane のみを主張する。GUI-L2 / EXT-L3 は本 Issue の対象外。
- strict ingest probe は workflow ではなく local lane rows を使った probe であり、cross-consumer acceptance を意味しない。
