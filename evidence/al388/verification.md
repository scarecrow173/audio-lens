# AL#388 non-finite PCM policy seam 検証記録

## 採否

**Pass（Windows OS-L1 / headless file-based lane）**。ruviform resolved SHA `39d245889dc875c47ccc6efa29f1fe2522fdc0d9` に更新し、ruviform#1233 の detailed scan を AudioLens の decode 境界へ採用した。`al-locate` の製品コードは IEEE 分類と planar index 走査を upstream API へ委譲し、NaN missing / infinity invalid / finite valid support / Provenance への製品意味写像と artifact 用 range 圧縮だけを保持する。Ruviform 側 oracle の Pass は consumer 証拠へ転用していない。

## 対象 tuple

| 項目 | 値 |
| --- | --- |
| AudioLens base | `0dd5d1b4b8e480d790c099fbb7c3345c8ee93d8d` |
| AudioLens branch | `scarecrow173/al388-nonfinite` |
| AudioLens code/test target SHA | `bac4a2357570017151065e430432a482cae86095` |
| detailed scan adoption commit | `bac4a235` |
| 先行 implementation/test commits | `50c4fecc`, `589a64a0`, `a055ae0b` |
| ruviform resolved SHA | `39d245889dc875c47ccc6efa29f1fe2522fdc0d9`（25 packages、単一 SHA） |
| `ui/vendor/ruviform/REV` | `39d245889dc875c47ccc6efa29f1fe2522fdc0d9` |

## 環境

Windows の Orca worker、`x86_64-pc-windows-msvc`。正規入口は mise task。直接 `cargo` は依存 lock 更新の補助にのみ使い、完了証拠には使わない。

## OS-L1 結果

| lane | 結果 |
| --- | --- |
| Windows `mise run fmt` | Pass |
| Windows `mise run check al-locate` / `lint al-locate` / `test al-locate` | Pass（97 passed。既存の large fixture/bench 2 件は ignored であり証拠に使わない） |
| Windows `mise run check al-analysis` / `lint al-analysis` / `test al-analysis` | Pass（152 passed） |
| Windows `mise run check al-media` / `lint al-media` / `test al-media` | Pass（265 passed） |
| Windows `mise run check al-service` / `lint al-service` / `test al-service` | Pass（11 passed。al-locate/al-analysis 直接下流） |
| Windows `mise run check al-gui` / `lint al-gui` / `test al-gui` | Pass（100 passed。al-locate 直接下流、headless default lane。GUI-L2 を意味しない） |
| `mise run sync-ui-deps` | Pass（`ruviform ui/*` を `39d245889d` へ同期） |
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
| `nonfinite::tests::scan_compresses_kinds_and_counts_finite_support` | upstream detailed scan の kind counts と frame positions から、finite support、NaN/+Inf/-Inf counts、kind 付き half-open ranges が得られる | Pass（`al-locate` unit test） |
| `rf628_gap_nan_validity` | 既存の raw NaN propagation/gap semantics を退行させない | Pass（`al-analysis` package test 内） |
| `wav_public_readers_and_writer_preserve_float32_classification` 他 `pcm_nan_classification` 3 tests | f32 widening は finite exact・NaN classification 維持の既存契約を維持 | Pass（`al-media` package test 内） |

## detailed scan 採用境界

- ruviform が所有するもの: NaN/±Inf の IEEE 分類、planar storage の shape 検証と index 変換、frame-major ordering、kind ごとの count、全 affected frame/channel/kind。
- AudioLens が所有するもの: mono channel ごとの detailed scan 結果を missing/invalid/valid support accounting へ写像すること、artifact tensor 用に同 kind 連続位置を half-open range へ圧縮すること、policy/outcome/count/rev/precision を feature params と provenance へ記録すること。
- AudioLens が保持しないもの: NaN payload/quiet bit の解析意味、upstream scan と重複する IEEE 分類、planar index 計算、Validity/Provenance の共通基盤意味。

## 採用 policy の証拠位置

- 製品意味と境界対応表: `docs/designs/issue-388-nonfinite-pcm-policy.md`
- upstream detailed scan から製品意味への写像: `crates/al-locate/src/nonfinite.rs`
- missing-aware rows/events tensor: `crates/al-analysis/src/cheap.rs`
- tensor provenance: `crates/al-analysis/src/stage.rs`
- normalization の stateful DSP 前 `Reject`: `crates/al-locate/src/normalize.rs`

## 残る制限

- macOS/Linux OS-L1 は未実行であり、本 evidence は Windows OS-L1 のみを主張する。
- f32 入力の NaN quiet bit/payload 保存は製品契約にしない。mutation detection は f64 artifact boundary の契約に対するものである。
- raw algorithm 全体を missing-aware に変更したわけではない。明示的な finite rows/events を追加し、raw propagation 代表経路は残した。
- detailed scan は affected sample 数に比例する upstream `locations` vector を割り当てる。offline analysis では明示性を優先し、RT 境界には使わない。
