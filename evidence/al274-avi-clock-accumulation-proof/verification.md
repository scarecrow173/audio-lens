# 検証結果: AVI stream clock accumulation proofs

基点は `94b9d1b4`（作業開始時の `origin/main`、PR #423 merge 後）。検証対象 SHA は
implementation/proof commit（`test(formal)` commit）であり、evidence commit は
logs・audit metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR head は push 後に
PR 本文へ記録する（commit は自身の commit id を含められないため）。

[境界分析](boundary-analysis.md) を実装前に確定し、sampled 2 packet 合成の
実測 infeasibility を受けて確定し直した。slice 選定の経緯として、coverage
matrix 監査で C6（MP4-PCM-EXTRACT-007 bounded tail-window、len65+ は RSS
約 4.81〜5.53 GiB > 4 GiB budget で infeasible 確定済み）と直前 slice が所有した
WAV-PCM-CONV-007 `decode_samples` stream-order 以外の残 Required/NotRun から、
AVI-TIME-004 の production `avi_stream_clock_step` をまたぐ accumulation 関連の
bounded seam を選んだ。当初設計した sampled/unsampled exact complement の
2-packet 合成は sampled 側が budget を超過したため、unsampled 2-packet 合成と
sampled post-remainder domain closure の 2 proof へ確定し直した。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.1、mise 2026.11.2 で実行した。生ログは
`normal-verification.log` に集約した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass（`cargo fmt --check` clean） |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 151 件を含む全対象テスト |
| `mise run test-formal` | 0 | Pass。formal_containers 8・formal_wav 11・pcm_nan_classification 3 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass |
| `mise exec -- prek run --all-files` | 0 | Pass（初回は biome が 1 file を整形修正、修正後の再実行で Pass） |

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。runner は WSL
mirror 内で実行し、Windows repo の target-dir 設定や `CARGO_TARGET_DIR` を変更して
いない。`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する runner flag
はなく、新規 proof には loop・`kani::assume` input narrowing（内部 state 事前条件を
除く）・fmt/alloc/IO stub がない。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESS_GROUP=avi-clock-accumulation AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-avi-clock-accumulation-proof/kani-canary mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| canary（pre-mutation、fmt 後 committed bytes） | pass | 2 proofs 全件 | 計 17113 ms | max 359372 KiB |
| mutation | fail（期待どおり） | two_packet_unsampled のみ FAILED、domain は Pass | 計 16429 ms | max 359616 KiB |
| post-revert canonical | pass | 2 proofs 全件 | 計 18407 ms | max 359416 KiB |

post-revert canonical lane の verdict は `kani-post-revert/verdict.json`、
raw log は `kani-post-revert/kani-*.txt` に各 `VERIFICATION:- SUCCESSFUL` がある。
設計予算の 1 proof 600 秒以内・4 GiB 未満を満たす（最遅は remainder-domain の
10690 ms、最大 RSS は two_packet_unsampled の 359416 KiB）。

### sampled 2-packet 合成の infeasibility 実測

当初設計した `avi_stream_clock_two_packet_sampled_exact`（full u32
dwScale/dwSampleSize・2 packet 分の full u32 body_len・full i64 tick・
`remainder < sample_size` の全 remainder、独立 2-step oracle 照合）は、
次の 5 構成すべてで 600 秒 timeout となった（`timedOut: true`、
verdict `not_run`）。

1. bitwuzla + u128 oracle（`total/divisor`・`total%divisor` 閉形式照合）
2. bitwuzla + u128 oracle + 積形閉形式 `total == (advance1+advance2)*ss + remainder2`
3. bitwuzla + u64 oracle（`body_len*scale+remainder < u64::MAX` の証明済み等価縮約）
   + 閉形式なし逐次 oracle
4. cvc5 + u64 oracle + 積形閉形式
5. z3 + u64 oracle + 積形閉形式

この harness は commit されず working tree のみの abandoned proof であり、
variant ソース・残存 GOTO binary の pretty-print・計測記録は
`abandoned-sampled-two-packet/` に保存した。計測の内訳は次のとおりで、
「5 構成すべて 600 秒 timeout」のうち 3 件は 2026-12-11 試行の残存生 log、
2 件は証拠整備時の再計測である。

- 残存生 log 3 件: `kani-canary-sampled/`（bitwuzla、200 VCC/62
  remaining/6223 steps）、`kani-canary-sampled-cvc5/`（214/76/6562）、
  `kani-canary-sampled-z3/`（214/76/6562）。いずれも `timedOut: true`、
  elapsed 600012–600027 ms。
- variant 同定: bitwuzla は 3 variant を逐次試行したため variant 別の
  raw log は後続 run に上書きされて失われた。復元ソースを再 codegen
  した VCC fingerprint が残存 log と一致することで同定した
  （`abandoned-sampled-two-packet/fingerprint-v3/` = 200/62/6223 が
  bitwuzla log と一致、`fingerprint-v5/` = 214/76 が z3/cvc5 log と
  一致。v4 は v5 と goto program が同一のため cvc5 log = v4）。
- 再計測 2 件: log の残らなかった v1・v2 は、復元ソース
  （`abandoned-sampled-two-packet/variants/`）を同一条件
  （solver=bitwuzla、`AL_KANI_TIMEOUT_MS=600000`、Ubuntu/WSL2）で
  再実行し、いずれも `timedOut: true` を確認した
  （`abandoned-sampled-two-packet/remeasure-v1/`、`remeasure-v2/`）。

比較として、1 packet の既存 `avi_stream_clock_step_sampled_exact` は約 7 秒で
Pass する。2 packet は同一 `scale`/`sample_size` を共有する 2 組の
symbolic-division 合成で急激に難化する。field 幅を u16 等へ絞る bounded
variant は `body_len*scale` の積が `i64::MAX` を超えられなくなり
`ClockAdvance` 経路が到達不能となるため、error 網羅性を犠牲にする
sub-domain となり採用しなかった。ClockAdvance を保持する full u32 領域での
sampled 2-packet 合成は、現 proof shape と 600 秒/4 GiB budget では証明不能と
して正直に NotRun に留める。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `avi_stream_clock_step` の remainder
carry を断つ変更（`let mut remainder = clock.remainder;` →
`let mut remainder = 0;`、packet 間で持ち越すべき剰余を捨てる）を
`mutation-remainder-carry-drop.diff` に記録した。mutation lane では
`avi_stream_clock_two_packet_unsampled_exact` が post-state remainder の
oracle 不一致で `VERIFICATION:- FAILED` となり検出した
（`kani-mutation/kani-avi_stream_clock_two_packet_unsampled_exact.txt`）。
`avi_stream_clock_step_sampled_remainder_domain_exact` は mutation 下でも
Pass したが、これは想定どおりである。同 proof が assert するのは
`post.remainder < sample_size` の domain 不変量であり、0 はその domain 内に
あるため検出対象外となる。carry された値の正しさは unsampled 2-packet
proof と既存 sampled step proof が担う。

revert は `avi.rs.before-mutation`（= post-revert bytes）から復元し、
sha256 `688cdc8717551261555ab3d2c8a1ca04895cb79065826fb35c04bafc51254d9b`
で byte-for-byte 一致を確認した（`revert-check.txt`）。post-revert
canonical lane は上表のとおり Pass。

## Production seam と保証範囲

両 proof は production `avi_stream_clock_step`・`tick_advance`・
`AviStreamClock`・`AviStreamClockError` を直接呼ぶ scalar seam であり、
`packet_ticks`/`stream_timings` の Vec commit・stream 分離・
`avi_packet_owns_timeline_slot` 分岐・PCM/video decode・chunk/movi walk・
parser integration・diagnostics・I/O・allocation・公開 API 全体 no-panic は
証明済みとみなさない。proptest の
`avi_writer_output_round_trips_through_decode` は引き続き任意 packet 数の
`movi_order` timing を独立 model で照合する executable oracle であり、
local proof の代替にも重複証明にもしない。

`avi_stream_clock_two_packet_unsampled_exact` は `dwSampleSize == 0` の
full u32 領域で 2 packet 逐次適用を証明し、`(returned1, returned2, post2)`・
step ごとの error precedence（第 1 step の error が第 2 step を隠す）・
remainder 不変を独立 oracle と照合する。`avi_stream_clock_step_sampled_remainder_domain_exact`
は `dwSampleSize != 0` の full u32 領域で、成功時 post-remainder が
`sample_size` 未満へ正規化され次 packet の事前条件を再成立させることを
証明し、任意長 accumulation の帰納仮定を閉じる（値の正しさ
`post.remainder == numerator % sample_size` は既存
`avi_stream_clock_step_sampled_exact` が所有）。

## Cost comparison

| group | post-revert elapsed | max RSS | 備考 |
| --- | ---: | ---: | --- |
| `avi-clock-accumulation`（2 proofs） | 計 18407 ms | 359416 KiB | 1〜2 step scalar composition。既存 `avi-clock-composition`（3 proofs、約 47 秒・max 約 323 MiB）と同程度 |
| sampled 2-packet 合成（試行・未登録） | 5 構成すべて 600000 ms timeout（残存 log 3 + 再計測 2） | — | bitwuzla×3・cvc5・z3。内訳は上記「infeasibility 実測」節と `abandoned-sampled-two-packet/`。`not_run` として証拠保存、registry には含めない |

## Coverage matrix

`build-matrix.mjs` に `avi-clock-accumulation` の groupMeta・
verdictPath・AVI-TIME-004 の connection/unproven override を追加し、
`validate-matrix.mjs` の期待値を canonical=187 / local=168 / legacy=19 へ
更新した。再生成結果: harnesses=187, local=168, legacy=19, spike=12,
proptest=14, deterministic=23, properties=30。`validate-matrix` PASS、
`measure-formal-cost-smoke` PASS（errors なし）。

## NotRun / Unsupported / NotApplicable

- sampled stream の 2 packet 以上の accumulation（600 秒 budget を
  bitwuzla/cvc5/z3 の 3 solver・複数 oracle 形状で超過することを実測
  — 内訳は残存生 log 3 件 + 復元ソース再計測 2 件、
  `abandoned-sampled-two-packet/` 参照。
  ClockAdvance 経路を保持する full u32 領域では現 proof shape/budget
  では証明不能）。
- unsampled stream の 3 packet 以上の任意長 accumulation・termination・
  長期 overflow（2 packet の bounded composition のみ）。
- `packet_ticks`/`stream_timings` の Vec commit・stream separation・
  interleaving・`avi_packet_owns_timeline_slot` 分岐。
- `avi_stream_clock_initial` との 3 段合成。
- PCM decode・video frame extraction・parser integration whole-call・
  diagnostics・I/O・allocation・公開 API 全体 no-panic。

これらは residual NotRun scope として ledger と coverage matrix に残す。

## RF 還元判定

stream-clock accumulation（`len*scale + remainder` の Euclidean division
による tick 進行と剰余持ち越し、剰余の除数未満正規化）は AVI/RM 等の
chunked media timing で一般化しうる arithmetic である。ただし現行契約には
`AviStreamClock` の `i64` tick・`u128` remainder、`dwScale`/`dwSampleSize`
の `strh` 由来、`movi_order` timestamp origin、既存 malformed reason
写像が結び付く。本 slice では Ruviform 側ファイルや Issue を変更せず、
ruviform#1015 の重複起票はしない。
