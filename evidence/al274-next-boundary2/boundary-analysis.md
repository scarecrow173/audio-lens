# Issue #274 次 slice boundary analysis（analysis-only・第 2 回）

PR #446（`wav-decode-shape-enum-wider`、WAV `decode_samples` の
channels×frames product 7..=8 band 完結。channels×frames≤8 の
全 20 (channels,frames) 組をカバー）後の残件について、次に
着手する最小 coherent な slice を 1 本選び、その保証・境界・
harness 分割・cost/RSS feasibility・除外根拠を固定する
analysis-only slice である。本 slice では proof harness・
runner・mise task・matrix generator・production code を一切
変更しない。`Cargo.lock`・ruviform rev・既存 matrix count も
変更しない。

## 1. 対象候補と選定結果

| 候補 | 判定 | 概要 |
| --- | --- | --- |
| product>8 shapes（band 継続） | 保留（fallback） | product 9..=10 band は実測外挿で budget 内だが、漸近 grid・限界効用逓減・RSS 天井目前のため次点に回す（§3.1） |
| symbolic fmt fields | 除外 | slice19 の 5 構成+2 solver で 600s timeout を実測済み。新証拠なし（§3.2） |
| unsupported fmt decode_samples 統合拒否 | 除外 | `into_media_error` の format! reason が budget 超過を実測済み（§3.3） |
| arbitrary-length / symbolic data length | **採用** | concrete fmt + bounded symbolic length の新 pattern。PR #444 の次点候補を昇格（§3.4・§4） |
| full byte domain | 除外 | scalar proof が全 bit pattern を既カバー。shape/length 層への適用は限界効用が薄い（§3.5） |
| parser whole-call integration | 除外 | legacy whole-call timeout 実績。bounded whole-call は新規大 harness で非最小（§3.6） |
| writer/round-trip 残件 | 除外 | 別 Property・measured-infeasible 項目・product gap 混在（§3.7） |

## 2. 残件スキャンの根拠

coverage matrix（`evidence/al274-kani-coverage-matrix/
coverage-matrix.json`、canonical=246 / local=227、
properties=30）は PR #446 merge 後の値である。Required/NotRun
は WAV-PCM-CONV-007・WAV-ROUNDTRIP-010・MP4-PCM-EXTRACT-007
（local proof Pass / Property overall NotRun）・AVI-* 4
property（同）で、本 task の候補 pool は WAV
`decode_samples`/writer/round-trip 系の残件に限定される
（前回 analysis と同じ scoping）。

WAV-PCM-CONV-007 の `unproven_scope` が明示する decode
関連残件（PR #446 反映後）:

- 「channels×frames>8 の shape・channels≥9・frames≥9・
  product>8 内部形状（(3,3)(2,5)(5,2)(2,6)(6,2)(3,4)(4,3)
  等）への一般化」— shape enum は channels×frames≤8 で完結、
  超過分が残る
- 「frame interleaving/sample loop ordering の任意
  channel/frame 数・任意長 stream・alphabet 外 byte domain
  への一般化」
- 「data length/frame alignment の任意長・任意 shape への
  一般化」
- dynamic Vec decode/任意長 stream、chunk scan/parser
  integration、diagnostics、I/O、allocation、公開 API 全体
  no-panic
- 「wider shape における mid-frame/truncate 拒否の個別網羅
  （fault proof は 3ch frames1 奇数 block_align の 1 byte
  truncate のみを所有）」

PR #446 の実測（`evidence/al274-wav-decode-shape-enum-wider/
verification.md`・`kani-post-revert/verdict.json`、post-revert
canonical lane）:

- 6 proof 全件 Pass、計 **821644 ms**・max observed RSS
  **1892828 KiB**（約 1.81 GiB、4 GiB budget の約 45%）
- proof 別: width8 60601ms/961724KiB、width16 67816ms/
  1440200KiB、width24 81499ms/1811216KiB、width32
  150513ms/1892828KiB（最大 RSS）、float32 270551ms/
  1311316KiB（最長・contention 膨張あり、canary 時 91982ms）、
  float64 190664ms/938684KiB
- 対照: wide（product 5..=6、PR #442）post-revert 計
  738389 ms・max 1474504 KiB。slice19（product≤4）計
  438642 ms・max 764776 KiB。RSS は proof あたり decode
  sample 数にほぼ比例し、wide→wider で +35% sample に対し
  +28% RSS
- `measure-formal-cost-smoke` は 110 groups・227 members・
  errors:[]（本 slice で実測、`cost-smoke.log`）

## 3. 候補別評価

### 3.1 product>8 shapes（band 継続）— 保留（fallback）

**band の継続拡張の可否（明示要求への回答）**: 技術的には
あと約 1 band 分は成立するが、戦略的には推奨しない。

- product 9..=10 band の構成: product 9 の 3 shape
  ((1,9)(9,1)(3,3)) + product 10 の 4 shape
  ((1,10)(10,1)(2,5)(5,2)) = 7 shape、群計 67 sample
  decode、最大 10 sample/decode。storage は product≤10 の
  最大需要 10 sample×width で layouts 0..=4 が 40 byte・
  layout 5 が 80 byte。block_align≤80・byte_rate≤3,840,000
  で u16/u32 に収まる
- RSS 外挿: wider の 46 sample/proof・max RSS 1892828 KiB
  を基準に sample 比 67/46≈1.46・storage 比 80/64=1.25 を
  掛けると max 約 2.6〜2.9 GiB（4 GiB budget の約
  63〜71%）。per-proof elapsed も worst 系（float32/float64
  系）で約 380〜500 秒の見込みで 600 秒 budget 内に収まる
  可能性が高い。**feasible だが headroom は約 3〜4 割に
  縮小**
- しかしこの band の次（product 11..=12: 8 shape・群計
  94 sample）は RSS 約 3.7〜3.9 GiB と budget 境界に達し、
  それ以降の band は事実上 infeasible。shape enum は
  漸近的で grid の完結は不可能（任意 (channels,frames)
  一般化は symbolic fmt/data length の壁に阻まれる）。
  **band 継続はあと 1 回程度で cost 天井に達する消耗戦で
  あり、限界効用も逓減する**（channels≥9 は実コンテンツで
  稀、decode 経路は shape によらず同一）
- よって product>8 band は「feasible だが非推奨」とし、
  bounded length slice が canary で失敗した場合の fallback
  として仕様を §4.3 に残す

### 3.2 symbolic fmt fields — 除外（measured-infeasible・再確認）

slice19（`evidence/al274-wav-decode-shape-enum-proof/
boundary-analysis.md` §2）が 4 構成 + 2 solver variant の
全てで 600 秒 budget 超過を実測した。共通 blocker は
`is_multiple_of(block_align)` の **symbolic 除数**で、
cadical/bitwuzla 双方で timeout。v3 は data_len concrete
でも channels/sample_rate の symbolic だけで u8 proof が
600s/~4.4GiB を記録し、fmt symbolic のコストは decode loop
以前の validation 算術に起きる。PR #446 で新証拠はなく、
現行 budget での再挑戦は同じ壁に当たる。回避には fmt
検証と decode の分割など production 側の構造変更が必要で、
本 task の「production 挙動変更禁止」境界の外。別提案と
して §7 に記録する。

### 3.3 unsupported fmt decode_samples 統合拒否 — 除外（measured-infeasible・再確認）

slice19 §4 が 2 構成で 600s timeout・peak RSS 約 4.6 GiB
を実測。`into_media_error` の `format!` が構築する String
reason が irreducible cost。受理判定の全域は
`wav_pcm_layout_validation_exact`、reason text は native
test が既に所有しており、追加 proof の限界効用も薄い。

### 3.4 arbitrary-length / symbolic data length — 採用

**PR #444 で「次点候補（deferred-next-candidate）」と
記録された候補を昇格させる。** fmt 全て concrete・data
長のみ symbolic/bounded という単独構成は slice19 でも
未実測であり（timeout は fmt symbolic との複合か fmt
symbolic 単独で発生）、feasibility は分離できていない。
本 slice で初めて独立に評価する。

**seam の構造的理解（本分析の核心）**: `decode_samples`
（`crates/al-media/src/wav.rs:264`）は channels/frames を
直接参照しない。処理は

1. `sample_layout(fmt)` → `validate_wav_sample_layout` で
   format_tag/bits/channels/rate/block_align/byte_rate の
   受理判定（fmt は concrete なので安い）
2. `data.len().is_multiple_of(block_align)` で frame
   alignment 検査（block_align=channels×width は concrete
   除数）
3. `data.chunks_exact(bytes_per_sample)` で sample 幅
   dispatch の逐次 decode → `Vec<f64>` 組立

であり、decode 本体は **channel-agnostic な逐次 sample
列**である。channels/frames が効くのは block_align（=整列
除数）と oracle の位置対応だけで、decode 経路そのものは
shape に依らない。つまり shape enum の実質的カバーは
「concrete (data_len, block_align) 対の列挙」であり、
本候補は **data_len を symbolic/bounded 化して block_align
を固定する新しい軸**を開く。symbolic fmt（channels を
symbolic にする）は §3.2 の壁で infeasible だが、
data_len だけの symbolic 化は fmt validation を concrete
に保つため別問題である。

**必要保証**: WAV-PCM-CONV-007 の Ok 経路を「任意の
bounded sample 数で decode_samples が正しい逐次 sample
列を返す」へ一般化し、かつ「frame 非整列の任意長入力が
mid-frame で拒否される」ことを保証する。現行の fault
evidence は 3ch×1frame−1byte の 1 case のみで、任意長の
拒否は未証明である。

**設計（mono Ok-path が最小かつ最密）**: channels=1
（mono、block_align=width）を採用する。mono の受理 domain
は width の全倍数（len=k×width → k sample）で、stereo
（block_align=2×width）はその半分（偶数倍のみ受理、奇数
倍は mid-frame 拒否）に過ぎない。decode_samples の Ok
経路は channel-agnostic なので、mono の Ok-path は他の
全 (channels,frames) shape が生成する decode 実行を
sample 数の特殊ケースとして包含し、同じ cost で最も密な
length カバーを与える。block_align≥2w の Ok 経路は
is_multiple_of の除数違いのみで decode は同一であり、
§7 の residual として扱う（reject 側は §4.2 で block_align
{w,2w,3w} をカバー）。

**harness 分割**: layout-major 1 proof = 1 layout ×
mono fmt × symbolic bounded count。全 6 supported layout
で計 6 proof（Ok-path）+ reject-path 1 proof = 計 7
proof、1 group（仮称 `wav-decode-bounded-length`）。
oracle・`assert_shape_layout_decode`・
`expected_shape_layout_sample_bits`・
`shape_layout_expectation` は無変更で再利用できる
（`assert_shape_layout_decode` は channels/frames を取ら
ず expected_samples 数のみで位置→期待 bit を照合する
ため、channel-agnostic な本 seam にそのまま適合する）。

**domain**: fmt は mono concrete
（channels=1・sample_rate=48000・block_align=width・
byte_rate=48000×width・format_tag/bits は layout ごと
concrete）。symbolic は 2 系統:

- Ok-path: sample 数 `count = usize::from(kani::any::<u8>()
  % (K+1))`（exact reparameterization、MP4 C6
  bounded-length proof と同型）で count∈[0,K]。data は
  `&storage[..count*width]` で常に整列 → Ok 経路のみ。
  count=0（空 data → 空 Vec）も境界として含む
- Reject-path: `len` を symbolic に取り
  `kani::assume(len <= bound && len % frame_bytes != 0)`
  で非整列のみに制限し、`decode_samples` が
  `Malformed("data chunk ends mid-frame")` を返すことを
  照合。Vec 確保・decode loop の手前で early return する
  ため安い。channels∈{1,2,3} × 6 layout で frame_bytes
  ∈{w,2w,3w}（奇偶・3 倍の剰余構造）をカバー

**K の提案値**: K=12（sample 数 0..=12）。mono で product
≤8 まで shape enum が所有する (1,f) f≤8 を超え、(1,9)
〜(1,12)（product 9..12）を generic にカバーする最小の
有意 bound。storage は count×width の最大需要で
layouts 0..=4 が 48 byte（s32/f32: 12×4）・layout 5 が
96 byte（f64: 12×8）。wider の 2-storage pattern
（`symbolic_wav_stream_storage_len` [u8;48]・
`..._f64` [u8;96]、仮称）を踏襲する想定。u8 は実需要
12 byte に対し 48 byte storage で 36 byte の dead
selector が乗るが、wider も同じ overallocation を許容
しており、RSS が厳しければ per-width storage への縮小を
canary で判断する。

**cost/RSS feasibility**: §5 で見積もる。**正直な評価と
して、本 pattern（symbolic count → symbolic-capacity
Vec・symbolic 反復回数の chunks_exact・symbolic 長 oracle
照合 loop）は本 repo で未実測**であり、feasibility は
canary でしか確定できない。参考として MP4 C6
bounded-length first-selection proof（Vec decode を含ま
ない scan のみ）は len16 で 246519ms/3944700KiB（約
3.76 GiB、budget の約 94%）を実測しており、symbolic
length はそれ自体が高 cost であることが分かっている。
WAV decode_samples は要素あたりの処理は単純（byte→f64
decode + push）だが Vec<f64> を伴うため、K=12 での
feasibility は五分五分前後と見る。canary-first と縮小
ladder を必須とする。

### 3.5 full byte domain — 除外

scalar 層の `wav_pcm_*_sample_exact` 系 proof は `kani::
any()` の全 bit pattern（256 値/byte）を既にカバーして
おり、shape/length 層で alphabet を 8→256 値へ広げても
per-byte の decode 意味論は scalar proof が所有済み。
selector 空間は alphabet^data_len で爆発し（K=12 なら
最大 96 byte × log2(256/8)=5bit 増で値域 32 倍）、限界
効用に対し cost が見合わない。MP4 側の先行分析も同じ
理由で deprioritize している。

### 3.6 parser whole-call integration — 除外

`decode_wav`/`read_wav_range` の whole-call symbolic
統合は legacy `decode_wav_never_panics_*` が 1265s/1500s
timeout を記録済み。bounded whole-call（固定 chunk
template + symbolic field）は新規大 harness の設計・
canary を要する非最小候補。Deferred 相当として扱う。

### 3.7 writer/round-trip 残件 — 除外

WAV-ROUNDTRIP-010 は別 Property・別 seam であり「1 slice
1 seam」の粒度に反する。個別残件の評価（PR #446 後も
不変）:

- f64 stereo 2-frame domain 拡張: roundtrip slice で
  600s timeout ×2 を実測済み（measured-infeasible）
- `wav-roundtrip` group の max RSS は既に約 3.39 GiB で
  4 GiB budget の約 85%。残り headroom が薄い
- 任意 channel/frame 数・任意長 sample 列: symbolic
  params/Vec であり legacy timeout 領域（§3.4 と同根
  だが writer 側 `write_samples(&[f64])` の symbolic
  slice 長はさらに重い）
- PcmU8/PcmS8 writer: `WavEncoding` に U8/S8 encode
  variant が存在せず product contract gap。proof では
  なく製品判断が先
- 公開無変換転送 API: 現行 3 形式に存在せず、設計・
  接続検証は Required/NotRun の別件

## 4. 推奨 slice の仕様（実装 slice への引き継ぎ）

実装 slice が従うべき domain・命名・計測計画の固定値:

- **group**: `wav-decode-bounded-length`（仮称。runner
  `HARNESS_GROUPS`・matrix `rerun_group`・
  `implemented_proofs` への登録は実装 slice で行う。
  本 analysis では matrix を変更しない — 未実装 harness
  を matrix に書くと `validate-matrix.mjs` が
  fail-closed で落ちる）
- **Ok-path proof**（6 本、layout-major）:
  `wav_decode_samples_len_{width8,width16,width24,
  width32,float32,float64}_bounded_exact`（仮称）。
  各 proof は `SYMBOLIC_SUPPORTED_LAYOUTS[layout_idx]`
  の concrete (tag,bits,width) から mono fmt
  （channels=1・sample_rate=48000・block_align=width・
  byte_rate=48000×width）を構成し、`count =
  usize::from(kani::any::<u8>() % 13)`（K=12）で
  `data = &storage[..count*width]` を作り
  `decode_samples` を呼び、`assert_shape_layout_decode`
  で `expected_samples=count` の per-position bit を
  照合する。count=0 を含む。unwind は decode loop ≤12・
  oracle 照合 ≤12・f32 widen oracle `for bit in 1..23`
  の 22 反復を考慮し 24 を初期値、canary で
  unwinding assertion 非発火を実測し必要なら拡大
- **reject-path proof**（1 本、仮称
  `wav_decode_samples_len_reject_bounded_exact`）:
  channels∈{1,2,3} × `SYMBOLIC_SUPPORTED_LAYOUTS` 全 6
  layout を反復し、各組合せで独立な symbolic `len`
  （`kani::any`、`len <= storage.len()` かつ
  `len % frame_bytes != 0` を assume）について
  `decode_samples` が `MediaError::Malformed` で
  reason `"data chunk ends mid-frame"` を返すことを
  照合。frame_bytes∈{w,2w,3w} で奇偶・3 倍の剰余構造を
  カバー。reject 経路は Vec 確保・decode loop の手前で
  early return するため安いが、reason の String 比較
  （memcmp）は fault proof 同様 unwind 32+ を要する
  見込み。18 組合せを 1 proof に収めるか channels/width
  で分割するかは実装 slice が cost を見て決める
- **storage**: `symbolic_wav_stream_storage_len`（48
  byte、layouts 0..=4 用）と
  `symbolic_wav_stream_storage_len_f64`（96 byte、
  layout 5 用）を新設する想定（仮称）。8 値 alphabet
  selector の明示要素展開、初期化 loop なし。既存
  storage/proof は無変更
- **fmt**: mono concrete。channels=1・sample_rate=48000・
  block_align=width・byte_rate=48000×width（u16/u32
  内）。channels≥2 の Ok-path は §7 residual
- **fault/mid-frame**: Ok-path は整合長のみ（reject は
  別 proof が担当）。shape enum の fault proof とは
  独立

### 4.1 harness 分割の根拠

layout-major（1 proof = 1 layout）は wide/wider と同じ
構造で、oracle dispatch を layout_idx で monomorphic
に固定する。symbolic count を layout ごとに分けるのは、
width が decode dispatch・oracle・storage を決めるため
であり、shape enum と同じ分割軸である。reject-path を
別 proof にするのは、Ok-path（Vec・decode loop・oracle
照合を含む高 cost）と reject-path（early return のみの
低 cost）で cost profile が全く異なり、canary・縮小・
measured-infeasible 判定を独立に行えるようにするため
である。

### 4.2 reject-path を本 slice に含める根拠

「data length/frame alignment の任意長への一般化」は
Ok/Reject の両側を持つ。reject 側（非整列長の mid-frame
拒否）は Vec・decode loop を踏まないため feasibility
リスクがほぼなく、Ok-path が canary で失敗しても
reject-path の coverage は確実に取れる。Ok-path と
reject-path は同じ「data length を symbolic 化する」
seam・同じ group で coherent である。

### 4.3 fallback（canary 失敗時）

Ok-path が 4 GiB/600s budget を超えた場合の縮小 ladder:

1. K を 12→10→9 に縮小して再 canary（coverage は
   product≤K の mono shape に限定されるが generic 性は
   維持）
2. それでも超過する場合は per-width storage への縮小・
   channels=1 を維持したまま float32/float64 を分離
   group 化など harness 再分割を検討
3. 最終的に Ok-path が infeasible と判明した場合は
   reject-path のみを残し、Ok-path arbitrary-length を
   measured-infeasible として §7 residual に記録。次の
   fallback は §3.1 の product 9..=10 band
   （`wav-decode-shape-enum-widest` 仮称、feasible 見込
   み）に戻る

## 5. cost/RSS 見積もりと canary 計画

**見積もり（未計測・外挿+類推）**: 本 pattern の直接
実測はない。参照点:

- wider band post-revert: 計 821644 ms・max 1892828
  KiB（proof あたり ≤8 sample/decode・群計 46
  sample・storage 32/64B）
- 本 slice Ok-path: 1 decode あたり ≤12 sample・群計
  12 sample・storage 48/96B。**総 decode work は wider
  の約 1/4**（12 vs 46 sample）だが、symbolic count に
  より Vec capacity・chunks_exact 反復・oracle 照合が
  symbolic trip count になり、要素あたりの solver 負荷
  は増える
- MP4 C6 bounded-length（Vec なし scan のみ）: len16
  で 246519ms/3944700KiB — symbolic length 自体が高
  cost である傍証
- RSS 推定: 楽観的に wider 同等（約 1〜1.9 GiB）、保守
  的に MP4 len16 級（約 3 GiB 弱）まで幅がある。
  **4 GiB budget 内に収まるかは canary でしか確定
  できない**。elapsed は wider の 1 proof 相当
  （44〜271 秒）を基準に symbolic-length の solver 複雑
  性で 1.5〜3 倍を見込み、worst で 600 秒 budget に近
  づく可能性を排除できない

**canary 計画**（実装 slice が踏襲）: `AL_KANI_HARNESSES`
で最重量候補を先行実行する。選定は cost driver の 3
系統 — float64（最大 storage 96B・最大 Vec 要素幅）、
float32（widen oracle 22 反復 × 最大 12 sample で
oracle cost 最大）、width16 または width24（整数系の
中間 cost）。canary で 600s/4GiB を超えた場合は §4.3
の縮小 ladder に従い domain を縮めて再 canary し、
実測値を証拠化する。feasible 判明後に pre-mutation
全件・mutation・post-revert canonical の 3 lane を実行
する。mutation は wider と同じ s16 dispatch byte
order 反転を計画し、検出は width16 proof のみが担う
想定（reject-path は s16 dispatch を踏まないため
mutation 検出は Ok-path の width16 に依存する点に注意）。

## 6. 本 slice の検証範囲（analysis-only）

実行した検証（詳細は `verification.md`）:

- `mise run setup` — Pass（fresh worktree 初期化）
- `mise run measure-formal-cost-smoke` — Pass
  （print-plan、Kani 非実行。110 groups・227 members・
  errors:[]。`cost-smoke.log`）
- `node evidence/al274-kani-coverage-matrix/
  validate-matrix.mjs` — Pass（canonical=246 /
  local=227 / properties=30、既存 count 不変。
  `validate-matrix.log`）
- Markdown/JSON 整合・`git diff --check`・prek — Pass

NotRun（理由付き）:

- Kani 全 lane（`test-formal-kani` 含む）— 本 slice は
  docs/evidence-only で production/test/runner/matrix
  を変更しないため、verify-workspace の文書・
  evidence-only 基準により Rust lane 再実行は不要
- cost-smoke の実測計画対象（新規 proof 未実装のため
  `measure-formal-cost` 相当の Kani 実行は対象外。
  `measure-formal-cost-smoke` は print-plan のみで Pass）
- matrix/registry/spec の更新 — 未実装 harness を登録
  すると validate-matrix が fail するため実装 slice に
  委譲

## 7. residual と分離提案

- product>8 の shape（(3,3)=9・(2,5)=10・(5,2)=10・
  (2,6)=12 等）— band 継続は §3.1 の通り feasible だが
  非推奨。bounded length slice が mono のみをカバーする
  場合、channels≥2 の任意 frame 数・product>8 の
  multi-channel shape は残る
- **本 slice 適用後も残る decode 関連 residual**:
  - block_align≥2w の Ok-path（channels≥2 での
    arbitrary length）— decode は channel-agnostic
    で is_multiple_of の除数違いのみ。必要なら同 pattern
    の別 slice で対応可能
  - channels≥2 の arbitrary frame 数 — mono Ok-path は
    decode 実行を包含するが、block_align=2w,3w,... での
    受理→decode 合成は個別に未証明
  - symbolic fmt field・unsupported fmt 統合拒否・
    full byte domain・parser whole-call・writer/
    round-trip の各 residual は §3 の通り
    measured-infeasible・Deferred・product gap に分類済み
- **分離提案（実装しない）**: `decode_samples` の
  symbolic fmt/data length 一般化を可能にするには、
  fmt 検証と sample decode の分割や検証専用 wrapper
  など production 側の構造変更が必要になり得る。
  contract 変更を伴うため本 task 範囲外とし、必要なら
  Issue #274 へ別提案として記録する（PR #444 から継続）
- WAV-ROUNDTRIP-010 の f64 拡張不可・PcmU8/PcmS8 writer
  欠落・無変換転送 API 不在は product/契約判断が先行
  する別件（PR #444 から継続）

WAV-PCM-CONV-007 の overall verdict は Required/NotRun
のまま（matrix count・verdict は本 slice で変更しない）。
