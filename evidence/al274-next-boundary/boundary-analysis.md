# Issue #274 次 slice boundary analysis（analysis-only）

PR #442（`wav-decode-shape-enum-wide`、WAV `decode_samples` の
channels×frames product≤6 grid 完結）後の残件について、次に着手する
最小 coherent な slice を 1 本選び、その保証・境界・harness 分割・
cost/RSS feasibility・除外根拠を固定する analysis-only slice である。
本 slice では proof harness・runner・mise task・matrix generator・
production code を一切変更しない。`Cargo.lock`・ruviform rev・既存
matrix count も変更しない。

## 1. 対象候補と選定結果

| 候補 | 判定 | 概要 |
| --- | --- | --- |
| channels×frames>6 shapes | **採用** | product 7..=8 band の 6 shape を layout-major で追加（§4） |
| symbolic fmt fields | 除外 | slice19 が 5 構成+2 solver で 600s timeout を実測（§3.2） |
| unsupported fmt decode_samples 統合拒否 | 除外 | `into_media_error` の format! reason が budget 超過を 2 構成で実測（§3.3） |
| arbitrary-length / symbolic data length | 保留（次点候補） | fmt symbolic との複合でのみ timeout 実績。concrete fmt + symbolic length 単独は未実測・新規 pattern（§3.4） |
| full byte domain | 除外 | scalar proof が全 bit pattern を既カバー。shape 層への適用は限界効用が薄い（§3.5） |
| parser whole-call integration | 除外 | legacy whole-call timeout 実績。bounded whole-call は新規大 harness で非最小（§3.6） |
| writer/round-trip 残件 | 除外 | 別 Property・measured-infeasible 項目・product gap 混在（§3.7） |

## 2. 残件スキャンの根拠

coverage matrix（`evidence/al274-kani-coverage-matrix/
coverage-matrix.json`、canonical=240 / local=221）の Required/
NotRun を再走査した。WAV 系で残るのは WAV-PCM-CONV-007・
WAV-ROUNDTRIP-010 であり、MP4-PCM-EXTRACT-007・AVI-*
4 property も Required/NotRun だが本 task の候補 pool は WAV
`decode_samples`/writer/round-trip 系の残件に限定される。

WAV-PCM-CONV-007 の `unproven_scope` が明示する decode shape 関連
残件:

- 「fmt declaration の decode_samples 統合の全 bit pattern 化」—
  shape enum は channels×frames≤6 の 14 shape × 全 6 layout +
  fault で Pass。**channels×frames>6・product>6 内部形状・
  symbolic fmt field・symbolic data length は未証明**
- 「frame interleaving/sample loop ordering の任意 channel/frame
  数・任意長 stream・alphabet 外 byte domain への一般化」
- 「data length/frame alignment の任意長・任意 shape への一般化」
- dynamic Vec decode/任意長 stream、chunk scan/parser
  integration、diagnostics、I/O、allocation、公開 API 全体
  no-panic

PR #442 の実測（`evidence/al274-wav-decode-shape-enum-wide/
verification.md`・`kani-post-revert/verdict.json`、post-revert
canonical lane）:

- 6 proof 全件 Pass、計 **738389 ms**・max observed RSS
  **1474504 KiB**（約 1.41 GiB、4 GiB budget の約 35%）
- proof 別: width8 89695ms/795112KiB、width16 167149ms/
  1124136KiB、width24 246358ms/1381636KiB（最遅）、width32
  68030ms/1474504KiB（最大 RSS）、float32 57047ms/1086628KiB、
  float64 110110ms/760908KiB
- 対照: slice19 `wav-decode-shape-enum` post-revert 計 438642 ms・
  max 764776 KiB。MP4 同型 `mp4-pcm-decode-shape-enum-wide`
  （PR #434）は計 605869 ms・max 1609856 KiB（約 1.54 GiB、
  38%）で成立済み

## 3. 候補別評価

### 3.1 channels×frames>6 shapes — 採用

**必要保証**: WAV-PCM-CONV-007 の Ok 経路 bounded shape 列挙を
product≤6 grid（14 shape）から product≤8 grid（20 shape）へ拡張
する。対象は product ∈ {7,8} の 6 shape: (1,7) / (7,1) /
(1,8) / (8,1) / (2,4) / (4,2)。1 decode あたり最大 8 sample。

**境界**: slice19・wide と同一 — `decode_samples` の Ok 経路、
fmt は全て concrete（channels/frames は shape ごとに concrete、
整合導出の block_align/byte_rate）、symbolic は 8 値 alphabet
byte 列のみ。mid-frame 拒否・受理判定単体・symbolic fmt・
arbitrary length は境界外のまま。

**harness 分割**: layout-major 1 proof = 1 layout × 6 shape、
全 6 supported layout で計 6 proof。新規 runner group
`wav-decode-shape-enum-wider`（仮称）、harness 名
`wav_decode_samples_shape_wider_{width8,width16,width24,
width32,float32,float64}_bounded_exact`（仮称）。oracle・
`assert_decode_samples_layout_shapes_in_storage`・
`shape_layout_expectation`・`expected_shape_layout_sample_bits`・
`assert_shape_layout_decode` は既存を無変更で再利用する。

**storage**: product≤8 の最大需要は 8 sample × width。
layouts 0..=4（width≤4）は最大 32 byte、layout 5（f64, width8）
は最大 64 byte。`symbolic_wav_stream_storage_wider`（32 byte）
と `symbolic_wav_stream_storage_wider_f64`（64 byte）を新設
する想定（仮称）。block_align≤64・byte_rate≤3,072,000 で
u16/u32 に収まる。channels≤8・frames≤8 だが product≤8 のため
(3,3)=9 等の product>8 内部形状は対象外。

**cost/RSS feasibility**: §5 で見積もる。実測ベースの外挿で
per-proof ≤約 420s・max RSS ≤約 2.5 GiB の見込みで、いずれも
budget 内。ただし実測でないため canary-first 計画を必須とする。

**選定理由**: 唯一「直前 slice と同一 seam・同一 pattern・同一
oracle」で機械的に拡張でき、実測コストから feasibility を外挿
できる候補。matrix の unproven_scope がこの残件を明示しており、
Issue #274 の shape 列挙系残件の最小単位である。

### 3.2 symbolic fmt fields — 除外（measured-infeasible）

slice19（`evidence/al274-wav-decode-shape-enum-proof/
boundary-analysis.md` §2）が 4 構成 + 2 solver variant の全てで
600 秒（最後の 2 件は 300 秒 cap）budget 超過を実測した。
共通 blocker は `is_multiple_of(block_align)` の **symbolic
除数**で、`kani::assume` による整合条件付与・cadical/bitwuzla
双方でも timeout。v3 は data_len concrete でも channels/sample_
rate の symbolic だけで u8 proof が 600s/~4.4GiB を記録しており、
fmt symbolic のコストは decode loop 以前の validation 算術に
起因する。現行 budget での再挑戦は同じ壁に当たる。回避には
production 側の検証用分割（例: fmt 検証と decode を別関数化）
など契約・構造の変更が必要であり、本 task の「production 挙動
変更禁止」境界の外。必要なら別提案として記録する（§7）。

### 3.3 unsupported fmt decode_samples 統合拒否 — 除外（measured-infeasible）

slice19 §4 が 2 構成（合算 1 proof・variant 別 2 proof）で 600s
timeout・peak RSS 約 4.6 GiB を実測。`into_media_error` の
`format!` が構築する String reason が irreducible cost。
受理判定の全域は `wav_pcm_layout_validation_exact`、reason
text は native test が既に所有しており、追加 proof の限界効用も
薄い。

### 3.4 arbitrary-length / symbolic data length — 保留（次点候補）

fmt 全て concrete・data 長のみ symbolic という単独構成は
**未実測**である。slice19 v1/v2 の symbolic data_len timeout は
fmt symbolic との複合であり、v3 は data_len concrete で
fmt symbolic のみで timeout したため、data_len symbolic 単独の
feasibility は分離できていない。

仮に concrete fmt + symbolic length を試す場合の構造:
`is_multiple_of(frame_bytes)` は除数 concrete で受理/拒否を
分岐でき、mid-frame 拒否の一般化という高い保証価値を持つ。
一方で `Vec::with_capacity(data.len()/bps)` の symbolic 容量、
`chunks_exact` の symbolic 反復、oracle の symbolic 長照合 loop
が新規のコスト源であり、symbolic-capacity Vec の CBMC モデル化
は未検証領域。bounded prefix（storage 先頭 N byte の symbolic
length prefix）等の設計分岐も必要で、shape band とは別の
harness pattern・別 boundary analysis・別 canary が要る。
「1 slice 1 seam・最小 coherent」の観点では、実績 pattern の
延長である §3.1 を先に行い、本候補はその次の独立 slice として
扱うのが妥当。matrix の residual 記述とも整合する。

### 3.5 full byte domain — 除外

scalar 層の `wav_pcm_*_sample_exact` 系 proof は `kani::any()`
の全 bit pattern（256 値/byte）を既にカバーしており、shape 層で
alphabet を 8→256 値へ広げても per-byte の decode 意味論は
scalar proof が所有済み。selector 空間は alphabet^data_len で
爆発し、product≤8 band では最大 64 byte × log2(256/8)=5bit
増で symbolic 変数あたりの値域が 32 倍になる。MP4 側の先行
分析も同じ理由で deprioritize しており、限界効用に対し cost が
見合わない。

### 3.6 parser whole-call integration — 除外

`decode_wav`/`read_wav_range` の whole-call symbolic 統合は
legacy `decode_wav_never_panics_*` が 1265s/1500s timeout を
記録済み。bounded whole-call（固定 chunk template + symbolic
field）という縮退案は考えられるが、chunk scan/riff/fmt の
selective proof・roundtrip（writer 形状入力）の既存カバーと
重複が大きく、新規大 harness の設計・canary を要する非最小
候補。Deferred 相当として扱う。

### 3.7 writer/round-trip 残件 — 除外

WAV-ROUNDTRIP-010 は別 Property・別 seam であり「1 slice 1
seam」の粒度に反する。個別残件の評価:

- f64 stereo 2-frame domain 拡張: roundtrip slice で 600s
  timeout ×2 を実測済み（measured-infeasible）
- `wav-roundtrip` group の max RSS は既に約 3.39 GiB で 4 GiB
  budget の約 85%。残り headroom が薄く、shape 拡張の外挿では
  危険域
- 任意 channel/frame 数・任意長 sample 列: symbolic params/Vec
  であり legacy timeout 領域（§3.4 と同根）
- PcmU8/PcmS8 writer: `WavEncoding` に U8/S8 encode variant が
  存在せず product contract gap。proof ではなく製品判断が先
- 公開無変換転送 API: 現行 3 形式に存在せず、設計・接続検証は
  Required/NotRun の別件

## 4. 推奨 slice の仕様（実装 slice への引き継ぎ）

実装 slice が従うべき domain・命名・計測計画の固定値:

- **group**: `wav-decode-shape-enum-wider`（仮称。runner
  `HARNESS_GROUPS`・matrix `rerun_group`・`implemented_proofs`
  への登録は実装 slice で行う。本 analysis では matrix を
  変更しない — 未実装 harness を matrix に書くと
  `validate-matrix.mjs` が fail-closed で落ちる）
- **shape 群** `SHAPE_WIDER`（仮称）: `[(1,7),(7,1),(1,8),(8,1),
  (2,4),(4,2)]`、6 shape・1 decode あたり最大 8 sample・群計
  46 sample
- **proof**: `wav_decode_samples_shape_wider_{width8,width16,
  width24,width32,float32,float64}_bounded_exact` の 6 本、
  layout-major。unwind は wide と同じ 24 を初期値とする。支配的
  loop は shape 反復 6・decode 内 `chunks_exact` ≤8・assert 照合
  loop ≤8・oracle 内 bit loop（整数は position≤4×bit 8、f32 widen
  oracle は `for bit in 1..23` の 22 反復）で、wide の 24 を
  据え置いても収まる見込み。canary で unwinding assertion 非発火
  を実測し、必要なら 32 へ（fault proof の memcmp 事情は本群に
  無関係）
- **storage**: `symbolic_wav_stream_storage_wider`（32 byte、
  layouts 0..=4）と `symbolic_wav_stream_storage_wider_f64`
  （64 byte、layout 5）。8 値 alphabet selector の明示要素展開、
  初期化 loop なし。既存 storage/proof は無変更
- **oracle**: `assert_decode_samples_layout_shapes_in_storage`
  をそのまま呼ぶ。`_in_storage` variant は既に storage を
  引数に取るため helper 変更不要の見込み
- **fmt**: shape ごとに concrete。block_align=channels×width、
  byte_rate=48000×block_align の整合導出。channels=8・width=8
  の最大で block_align=64・byte_rate=3,072,000（u16/u32 内）
- **fault/mid-frame**: 新規追加しない（wide slice と同じく
  Ok 経路のみ。reject 側は既存 fault proof + residual に残す）

## 5. cost/RSS 見積もりと canary 計画

**見積もり（実測外挿、未計測）**: wide band は 1 proof あたり
34 sample decode・最大 6 sample/decode・storage 24/48 byte。
wider band は 46 sample（+35.3%）・最大 8 sample/decode
（+33%）・storage 32/64 byte（+33%）。sample 数と storage が
ほぼ同率で増えるため、per-proof elapsed は wide 実測比
約 1.3〜1.7 倍、RSS は約 1.3〜1.6 倍を見込む:

- elapsed 推定: 計 約 960〜1250 秒、最遅 proof（width24 系）
  約 320〜420 秒 — 600 秒 per-harness budget 内の見込み
- RSS 推定: max 約 1.9〜2.4 GiB — 4 GiB budget の約 48〜60%
  使用、約 40〜50% の headroom
- 保守側に 2 倍仮定しても RSS 約 2.8 GiB で budget 内

**canary 計画**（実装 slice が踏襲）: `AL_KANI_HARNESSES` で
最重量 3 proof を先行実行する。選定は cost driver の 3 系統
— width24（wide で最遅 246358ms の系統）、width32（wide で
最大 RSS 1474504KiB の系統）、float64（最大 storage 64 byte・
最大 Vec 要素幅の系統）。canary で 600s/4GiB を超えた場合は
domain 縮小（例: product 7 のみの 2 shape 群、または shape 分割
の再設計）して再 canary し、実測値を証拠化する。feasible
判明後に pre-mutation 全件・mutation・post-revert canonical
の 3 lane を実行する。wide slice と同じ mutation（s16 dispatch
の byte order 反転 `[raw[0],raw[1]]`→`[raw[1],raw[0]]`）を計画
し、検出は width16 proof のみが担う想定。

## 6. 本 slice の検証範囲（analysis-only）

実行した検証（詳細は `verification.md`）:

- `mise run setup` — Pass（fresh worktree 初期化）
- `mise run measure-formal-cost-smoke` — Pass（print-plan、
  Kani 非実行。`cost-smoke.log`）
- `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`
  — Pass（canonical=240 / local=221 / properties=30、
  既存 count 不変。`validate-matrix.log`）
- Markdown/JSON 整合・`git diff --check`・prek — Pass

NotRun（理由付き）:

- Kani 全 lane（`test-formal-kani` 含む）— 本 slice は
  docs/evidence-only で production/test/runner/matrix を
  変更しないため、verify-workspace の文書・evidence-only
  基準により Rust lane 再実行は不要
- cost-smoke の実測計画対象（新規 proof 未実装のため
  `measure-formal-cost` 相当の Kani 実行は対象外。
  `measure-formal-cost-smoke` は print-plan のみで Pass）
- matrix/registry/spec の更新 — 未実装 harness を登録すると
  validate-matrix が fail するため実装 slice に委譲

## 7. residual と分離提案

- product>8 の shape（(3,3)=9・(2,5)=10・(5,2)=10・(2,6)=12
  等）— 本 slice 適用後も残る。shape enum は漸近的で grid の
  完結は不可能（任意 (channels,frames) 一般化は symbolic
  fmt/data length の壁に阻まれる）
- symbolic fmt field・symbolic/arbitrary data length・
  unsupported fmt 統合拒否・full byte domain・parser
  whole-call・writer/round-trip の各 residual は §3 の通り
  measured-infeasible・Deferred・product gap に分類済み
- **分離提案（実装しない）**: `decode_samples` の symbolic
  fmt/data length 一般化を可能にするには、fmt 検証と sample
  decode の分割や検証専用 wrapper など production 側の構造
  変更が必要になり得る。contract 変更を伴うため本 task 範囲外
  とし、必要なら Issue #274 へ別提案として記録する
- WAV-ROUNDTRIP-010 の f64 拡張不可・PcmU8/PcmS8 writer 欠落・
  無変換転送 API 不在は product/契約判断が先行する別件

WAV-PCM-CONV-007 の overall verdict は Required/NotRun のまま
（matrix count・verdict は本 slice で変更しない）。
