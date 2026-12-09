# AL#388 non-finite PCM policy seam 検証記録

## 採否

**Pass（Windows OS-L1 / headless file-based lane）**。ruviform resolved SHA `50a7ee9ba2c13e1f3a2da92a9cb29f4b4dd9eaca` に更新し、AudioLens の decode・cheap analysis・artifact・normalization 境界で non-finite PCM policy seam を consumer adoption した。Ruviform 側 oracle の Pass は consumer 証拠へ転用していない。

## 対象 tuple

| 項目 | 値 |
| --- | --- |
| AudioLens base | `0dd5d1b4b8e480d790c099fbb7c3345c8ee93d8d` |
| AudioLens branch | `scarecrow173/al388-nonfinite` |
| AudioLens code/test target SHA | `a055ae0b4c5c917bbe5dc719f57f9a37fa90737f`（この evidence 追加 commit は文書のみ） |
| implementation commit | `50c4fecc` |
| analysis oracle commit | `589a64a0` |
| media artifact oracle commit | `a055ae0b` |
| ruviform resolved SHA | `50a7ee9ba2c13e1f3a2da92a9cb29f4b4dd9eaca`（25 packages、単一 SHA） |
| `ui/vendor/ruviform/REV` | `50a7ee9ba2c13e1f3a2da92a9cb29f4b4dd9eaca` |

## 環境

Windows の Orca worker、`x86_64-pc-windows-msvc`。正規入口は mise task。直接 `cargo` は依存 lock 更新の補助にのみ使い、完了証拠には使わない。

## OS-L1 結果

| lane | 結果 |
| --- | --- |
| Windows `mise run fmt` | Pass |
| Windows `mise run check al-locate` / `lint al-locate` / `test al-locate` | Pass |
| Windows `mise run check al-analysis` / `lint al-analysis` / `test al-analysis` | Pass |
| Windows `mise run check al-media` / `lint al-media` / `test al-media` | Pass |
| Windows `mise run check al-service` / `lint al-service` / `test al-service` | Pass（al-locate/al-analysis 直接下流） |
| Windows `mise run check al-gui` / `lint al-gui` / `test al-gui` | Pass（al-locate 直接下流、headless default lane。GUI-L2 を意味しない） |
| `mise run sync-ui-deps` | Pass（`ruviform ui/* already synced @ 50a7ee9ba2`） |
| `mise run check-ruviform-lock` | Pass（25 packages、単一 resolved SHA） |
| `mise run check-ruviform-rev` | Pass（lockfile-primary、REV match） |
| macOS OS-L1 | NotRun（この worker は Windows のみで macOS 環境がない） |
| Linux OS-L1 | NotRun（この worker は Windows のみで Linux 環境がない） |
| GUI-L2 / EXT-L3 | NotApplicable（Issue #388 は追加要求しない） |

## Consumer oracle と期待/観測

| test | 期待 | 観測 |
| --- | --- | --- |
| `rf388_nan_missing_validity_provenance_and_events_match_independent_oracle` | NaN 4 samples は missing ranges `[17,20)`・`[3000,301)`、+Inf/-Inf は kind 2/3、finite valid sample count 4090、missing fraction `4/4096`、finite peak/DC/RMS が独立 oracle と一致、support count は valid samples、finite support 0 は `insufficient_support`、ruviform provenance は 40hex rev + `precision=f64` | Pass。実 `CheapAnalysisStage`・dataset tensor・manifest provenance で一致。raw `level.dc_offset` は NaN propagation により JSON null |
| `rf388_f64_artifact_bit_oracle_accepts_preservation_and_detects_mutations` | f64 WAV → `decoded_pcm` artifact が qNaN/sNaN payload、±Inf、±0、subnormal、finite の bit 列と順序を保存。NaN→finite、NaN→±Inf、quiet bit flip、payload change、sample reorder を独立 bit oracle が拒否 | Pass。実 `IngestStage` artifact で positive match、各 mutation artifact は mismatch |
| `resample_boundary_rejects_nonfinite_before_stateful_processing` | NaN を含む decoded channel は stateful resampler 前に `Reject`、finite ±0/subnormal は通る | Pass（`al-locate` unit test） |
| `rf628_gap_nan_validity` | 既存の raw NaN propagation/gap semantics を退行させない | Pass（`al-analysis` package test 内） |
| `wav_public_readers_and_writer_preserve_float32_classification` 他 `pcm_nan_classification` 3 tests | f32 widening は finite exact・NaN classification 維持の既存契約を維持 | Pass（`al-media` package test 内） |

## 採用 policy の証拠位置

- 製品意味と境界対応表: `docs/designs/issue-388-nonfinite-pcm-policy.md`
- seam scan/accounting: `crates/al-locate/src/nonfinite.rs`
- missing-aware rows/events tensor: `crates/al-analysis/src/cheap.rs`
- tensor provenance: `crates/al-analysis/src/stage.rs`
- normalization の stateful DSP 前 `Reject`: `crates/al-locate/src/normalize.rs`

## 残る制限

- macOS/Linux OS-L1 は未実行であり、本 evidence は Windows OS-L1 のみを主張する。
- f32 入力の NaN quiet bit/payload 保存は製品契約にしない。mutation detection は f64 artifact boundary の契約に対するものである。
- raw algorithm 全体を missing-aware に変更したわけではない。明示的な finite rows/events を追加し、raw propagation 代表経路は残した。
