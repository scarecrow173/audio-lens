# Issue #274 次 slice boundary analysis（analysis-only・第 3 回）

PR #449（`wav-decode-bounded-length`、WAV `decode_samples` の
concrete 代表長による mid-frame reject proof）後の残件について、
次に着手する最小 coherent な slice を 1 本選び、その保証・境界・
harness 分割・cost/RSS feasibility・除外根拠を固定する
analysis-only slice である。本 slice では proof harness・runner・
mise task・matrix generator・production code を一切変更しない。
`Cargo.lock`・ruviform rev・既存 matrix count も変更しない。

## 1. 結論

**推奨する次 slice は新しい Kani proof ではない。** 仮称
`wav-pcm-conv-assurance-boundary-closeout` とする、
WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 の assurance boundary を
正確化する docs/matrix closeout slice を推奨する。

理由は 3 点ある。

1. decode shape band 継続は product 9..=10 までなら budget 内に
   収まる見込みだが、production `decode_samples` は channel 数と
   frame 数を decode 順へ反映しない。追加 proof は新しい分岐を
   検査せず、整列除数が違う同じ逐次 decode を再実行する。
2. symbolic length / symbolic sample count を伴う受理側 decode は
   PR #449 で 600 秒・4 GiB を大きく超える実測になった。同じ
   cost driver は writer、round-trip、parser integration、dynamic
   Vec を伴う候補にも存在する。
3. coverage matrix と両 spec は現在の proof 群を一部反映して
   いない。古い band 残件が deferred scope に残り、新しい proof
   群が boundary spec の WAV 表に出ていない。closeout に必要な
   「何が Required か、何が Deferred/Accepted/product gap か」を
   固定しないまま proof を追加しても、Property overall は進まない。

product 9..=10 shape band は、coordinator が proof harness の追加を
必須と判断した場合だけ使える fallback として仕様を残す。推奨は
しない。

## 2. 現在地

coverage matrix は PR #449 反映後に `canonical=247`、`local=228`、
`legacy=19`、`spike_excluded=12`、`proptest=14`、
`deterministic=23`、`properties=30` である。本 slice の
`validate-matrix.log` はこの値で Pass した。
`measure-formal-cost-smoke` は 111 groups・228 members・errors 0
で Pass した。print-plan のみで、Kani は実行していない
（`cost-smoke.log`）。

WAV-PCM-CONV-007 が現在所有する主な local proof は次の通り。

- decode/encode scalar helper の全 bit pattern
- 固定 stereo 2 frame の decode stream-order
- channels×frames≤8 の bounded shape enum
- channels{1,2,3}×6 layout、len=frame_bytes+1 の mid-frame reject
- writer scalar encode、固定 stereo 2 frame の writer stream-order

WAV-ROUNDTRIP-010 は固定 stereo round-trip 5 proof を持つ。
f64 は 2 frame ではなく 1 frame に縮小済みである。両 Property の
overall verdict は Required/NotRun のままである。

## 3. production seam の構造

`decode_samples`（`crates/al-media/src/wav.rs`）の処理順は次の
通りである。

1. `sample_layout(fmt)` と `validate_wav_sample_layout` が format
   tag、bits、channels、sample_rate、block_align、byte_rate を
   検査する。
2. `data.len().is_multiple_of(block_align)` が frame 整列を検査する。
3. `data.chunks_exact(bytes_per_sample)` が先頭から逐次 sample を
   decode し、`Vec<f64>` へ push する。

decode loop は channels と frames を読まない。channels は
`block_align` の整列除数にだけ効く。`channels=2, frames=2` と
`channels=1, frames=4` は byte 列が同じなら同じ sample 列を
decode する。frame/channel への再解釈は caller 側の意味付けで、
`decode_samples` の制御フローには存在しない。

この構造から次が言える。

- shape enum の追加は decode loop の新しい分岐を検査しない。
- layout validation は full scalar domain を既に proof 済みなので、
  concrete channels/block_align の組合せを増やしても検査する
  production 知識は薄い。
- 任意長の保証が必要なら、対象は `Vec` 成長、loop trip count、
  index/window の arithmetic、caller 接続である。channels と
  frames の concrete grid を増やす方法では到達しない。

## 4. measured cost と symbolic length の境界

### 4.1 WAV の実測

PR #449 の canary ladder（`evidence/al274-wav-decode-bounded-length/
verification.md`）:

| 対象 | 実測 |
| --- | --- |
| mono Ok-path width24, K=12 | 600154 ms で SIGTERM。cbmc RSS 約 22〜29 GiB |
| mono Ok-path width24, K=10 | 600014 ms で SIGTERM |
| mono Ok-path width24, K=9 | 600016 ms で SIGTERM |
| K=9 per-width storage | width24 timeout。width8 も 556886 ms で未完了。約 4 分で RSS 約 26 GiB |
| reject-path canary | PASS、約 51 s / 941472 KiB |
| landed concrete reject proof | PASS、43934 ms / 677992 KiB |

symbolic bounded len の reject-path も、decode loop に入らないのに
symbolic slice offset が solver state を増やし、channels=3 の
6 call 構成で約 2.7〜2.8 GiB / 4 分超に達した。len≤12 へ縮めても
同じ傾向だったため、PR #449 は concrete 代表長へ縮退した。

Ok-path の cost driver は symbolic Vec capacity、symbolic trip count
の `chunks_exact`、symbolic 長 oracle 照合、allocation である。
reject-path の cost driver は decode loop ではなく symbolic slice
offset である。両方とも data byte の意味論ではなく、長さが制御
フローとメモリ表現へ入る点で爆発する。

### 4.2 他 container の参照点

- MP4 C6 first-selection len16 は Pass だが 246519 ms /
  3944700 KiB で、4 GiB budget の約 94% を使った。
  len65..=72 singleton 拡張は約 4.81〜5.53 GiB を実測して未証明の
  ままである。
- MP4 len57..=64 singleton tail-window は Pass した。ただし各 proof
  は symbolic entry instance を 1 へ削った分割であり、任意長の
  一般 proof ではない。symbolic length すべてが不可能なのではなく、
  symbolic instance 数と loop/memory 結合を削れるかが境界である。
- MP4 decode error sweep は Pass だが max RSS 4037336 KiB で、
  budget 境界に近い。
- AVI sampled 2-packet clock accumulation は複数 solver/oracle 変種で
  600 秒 timeout になり、採用されなかった。

### 4.3 境界としての意味

symbolic length が slice offset、Vec capacity、loop trip count、
oracle loop、parser state を駆動する候補は、現行 production 構造と
600 秒/4 GiB budget では拡張できない。単純な concrete grid の
追加はこの壁を越えない。越えるには次のどれかが必要である。

- production loop を検証可能な小さな step と caller 接続へ分割する
- 独立した arithmetic/model theorem を作り、production への
  refinement を機械検査する
- 任意長保証を Required から外し、proptest/deterministic oracle の
  Deferred 保証として assurance boundary を変更する

いずれも proof harness を 1 本足す作業ではない。第一の作業は
boundary decision である。

## 5. 候補別評価

| 候補 | 判定 | 根拠 |
| --- | --- | --- |
| assurance boundary closeout | **採用** | matrix/spec drift を解消し、Required/Deferred/Accepted/product gap を固定する。次の theorem/design/proof 判断の前提 |
| product 9..=10 shape band | fallback・非推奨 | 外挿では budget 内だが新規分岐なし・漸近 grid・次 band で RSS 天井 |
| concrete length/residue 拡張 | 除外 | reject guard は remainder 値を読まず payload も読まない。追加 concrete length は同一路径の反復。Ok 側は shape band と同じ |
| symbolic fmt fields | 除外 | symbolic `block_align` 除数で 5 構成+2 solver が timeout。production 構造変更なしに再試行しても同じ |
| unsupported fmt decode_samples 統合拒否 | 除外 | `into_media_error` の `format!` reason が 600 秒/約 4.6 GiB。native test が reason を所有 |
| full byte domain | 除外 | scalar proof が byte 全 bit pattern を所有。stream 層で alphabet を広げる効用が薄く selector 空間だけ増える |
| parser whole-call integration | 除外 | legacy whole-call timeout。bounded whole-call は新規大 harness で、dynamic Vec/I/O/diagnostics を含む |
| writer/round-trip Kani 拡張 | 除外 | roundtrip max RSS 3556668 KiB。f64 stereo 2 frame timeout。任意長は同じ symbolic length 壁。残りは Deferred または product gap |
| 独立 arithmetic/model theorem | 分離提案 | MP4 C5 型の model は安いが、Rust loop/Vec/caller への refinement がない限り Required を close しない。theorem/design slice が必要 |

### 5.1 採用候補: assurance boundary closeout

**必要保証**: 本 slice は runtime 保証を増やさない。保証対象は
verification contract の一致性である。coverage matrix、
`docs/specs/formal-verification.md`、
`docs/specs/formal-verification-boundary.md`、NaN processing
contract が、同じ proof 群・同じ measured-infeasible・同じ
Deferred/Accepted/product gap を指す状態にする。

**具体的な残件分類**:

- Proven bounded local: scalar conversion、固定 stereo stream-order、
  shape enum ≤8、concrete representative mid-frame reject、writer
  scalar/stream-order、bounded round-trip。
- Measured-infeasible: mono Ok symbolic count、symbolic bounded len、
  symbolic fmt、unsupported fmt integration、f64 stereo 2 frame
  round-trip。
- Deferred: 任意 channel/frame 数、任意長 stream、dynamic Vec、
  parser whole-call、diagnostics、I/O、allocation、公開 API 全体
  no-panic、stream 層の full byte domain。
- Accepted residual: precision conversion における NaN sign/payload/
  quiet bit の変化。NaN 分類は保つ。
- Product/contract gap: transparent same-format transfer API の不在、
  PcmU8/PcmS8 writer variant の不在。

**編集境界**:

1. `evidence/al274-kani-coverage-matrix/coverage-matrix.json` の
   WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 の method allocation、
   unproven scope、必要なら harness boundary 文言を現行状態へ
   正規化する。matrix count は変えない。
2. matrix generator または正本 source がある場合はそちらを直し、
   生成物を再生成する。手編集と生成の両方が混ざらないようにする。
3. `docs/specs/formal-verification.md` の WAV seam 表へ shape enum
   と bounded length reject の現行境界を反映する。
4. `docs/specs/formal-verification-boundary.md` の WAV rows を現行
   proof 群へ更新し、古い band 残件を削除する。
5. NaN processing contract と矛盾しないように、precision conversion
   residual と transparent transfer residual を分ける。
6. product/contract gap は実装せず、別 Issue 候補または coordinator
   判断が必要な分離提案として記録する。

**harness 分割**: 新規 harness はない。runner group、harness 数、
matrix count、Cargo dependency、production behavior は変更しない。

**cost/RSS feasibility**: Kani 実行を伴わない。検証は matrix
validation、cost-smoke、JSON/Markdown 整合、必要な node check、
変更クレートなしの docs/evidence-only 確認で足りる。Rust/Kani lane
は NotRun を理由付きで記録する。新規 proof を追加しないため、
この slice 自体が新しい Kani cost を生じさせない。

**選定理由**: これ以上の Kani 拡張が費用対効果を欠くという結論を、
単なる分析メモではなく machine-readable matrix と spec の正本へ
反映する必要がある。現行の matrix deferred scope には
channels×frames>4、>6、>8 が層状に残り、boundary spec の WAV 表は
shape enum wide/wider と bounded length reject を載せていない。
この drift を残すと、次の worker が同じ候補を再度評価する。

### 5.2 fallback: product 9..=10 shape band

proof 追加が必須と判断された場合の fallback は
`wav-decode-shape-enum-widest`（仮称）である。

- shapes: product 9 の `(1,9),(9,1),(3,3)`、product 10 の
  `(1,10),(10,1),(2,5),(5,2)`。計 7 shape。
- harness split: 既存と同じ layout-major。1 proof = 1 layout ×
  7 shape、全 6 supported layout で計 6 proof。
- samples: 群計 67 sample decode、最大 10 sample/decode。
- storage: layouts 0..=4 は 40 byte、f64 layout は 80 byte。
- oracle/helper: 既存 shape helper を再利用する想定。
- cost 外挿: wider の 46 sample・max RSS 1892828 KiB に対し、
  sample 比 67/46=1.4565 を使うと max RSS linear estimate は
  2756945 KiB（2.63 GiB）。10% の nonlinear margin を足した保守値は
  3032640 KiB（2.89 GiB）。total elapsed scaled estimate は
  1196742 ms（約 19.9 分）。詳細は `cost-estimate.txt`。
- elapsed の noise floor は高い。wider float32 は post-revert で
  270551 ms、canary では 91982 ms だった。外挿値を正確な所要時間
  として使わない。RSS ceiling と限界効用が判断を支配する。

この band は外挿上は feasible だが、推奨しない。次の product
11..=12 band は 8 shape・94 sample で、同じ外挿では RSS が
3.7〜4.1 GiB 近辺へ達する。enumeration は完結しない。
channels≥9 は実入力として稀で、decode 経路にも channels 固有の
分岐がない。得られるのは「同じ逐次 decode が別の整列除数でも
動く」という繰り返しだけである。

### 5.3 concrete length/residue 拡張

PR #449 の reject proof は len=frame_bytes+1 を使う。この length は
frame boundary 直後の最小非整列長である。reject guard は
`len % frame_bytes != 0` かどうかだけを見て、remainder の値と
payload byte を読まない。frame_bytes=1 には非整列長が存在しない。

len=frame_bytes+2、len=frame_bytes+3、channels=4 以上を追加しても、
production path は同じ early return である。layout validation は
channels/block_align/byte_rate の full scalar exact complement を
所有済みなので、divisor の組合せを増やす保証価値は薄い。
symbolic bounded len 全域は PR #449 で 4 GiB 超過方向を実測済み
である。Ok 側 concrete length の追加は shape band と同じ問題を持つ。

### 5.4 writer/round-trip

round-trip group は現行でも max RSS 3556668 KiB（約 3.39 GiB）
で、4 GiB budget の約 85% を使う。f64 stereo 2 frame domain は
600 秒 timeout を実測済みで、landed proof は stereo 1 frame に
縮小されている。

`write_samples` の unaligned length error、Cursor 以外の backend、
write/seek error、pad path は matrix 上で Deferred に分類済みである。
これらを selective Kani へ引き上げる判断は assurance boundary
変更であり、黙って proof を足す対象ではない。任意長 sample 列や
分割 write の合成は symbolic slice 長・Vec/write loop を伴い、
WAV decode Ok-path と同じ cost wall に入る。

PcmU8/PcmS8 writer variant は `WavEncoding` に存在しない。
transparent same-format transfer API も現行公開 API にない。
これらは proof 不足ではなく product contract gap である。

### 5.5 独立 arithmetic/model theorem

WAV decode の index/window arithmetic は MP4 C5 と同じく独立 model
で安く検査できる可能性がある。ただし、model が証明できるのは
`i=f*C+c` の座標対応、`i*w..(i+1)*w` の window 進行、整列時の
sample count である。production が任意長で同じ順序と prefix を
保持すること、Vec push と caller 接続が正しいことは別の proof
義務である。

MP4 C5 の例では model Pass があっても production correspondence は
Required/NotRun のまま残った。WAV で同じ model だけを追加しても
closeout には足りない。任意長保証を Required に残すなら、
model/theorem と production correspondence を一体で設計する別
slice が必要である。今回推奨する closeout slice は、その slice を
始める前に必要性と範囲を決める。
## 6. Issue #274 closeout residual の整理

closeout は WAV だけで決まらない。現行 matrix/spec から見える
主要 residual は次の通り。

- WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010: transparent transfer API
  の設計と接続が Required/NotRun。任意長・任意 shape・parser
  integration は measured-infeasible または Deferred の整理が必要。
- MP4-PCM-EXTRACT-007: C5 arithmetic model は Pass でも Rust caller
  への任意長接続は NotRun。C1/C2 の任意長合成も NotRun。C6 scan
  は len65 以降が budget 超過。decode error sweep は budget 境界に
  近い。
- AVI-STREAM-002 / AVI-MOVI-003 / AVI-TIME-004 / AVI-PCM-005:
  local proof はあっても arbitrary walker/body/accumulation/parser
  integration が残る。sampled 2-packet accumulation は複数変種で
  timeout した。
- Controlled assurance pack: 106 member lane の Pass はあるが、
  現行 228 member pack の controlled re-measurement は NotRun。
  selective lane の実測を合算して代替しない。
- Docs/matrix drift: `docs/specs/formal-verification.md` の WAV seam
  表と `docs/specs/formal-verification-boundary.md` の WAV rows が
  最新 proof 群を反映していない。matrix の deferred scope に古い
  shape band 残件が残っている。

この状態で product 9..=10 band を追加しても、closeout blocking
item は減らない。次に必要なのは assurance boundary の確定と、
transparent transfer / arbitrary-length theorem / controlled pack
再測定の分離である。

## 7. 分離提案（本 slice では実装しない）

1. **transparent same-format transfer API の設計**:
   WAV/MP4/AVI で sample word と順序を bit-for-bit に保つ公開転送
   contract が必要。precision conversion の NaN residual と混ぜない。
   product/API design が先行する。
2. **任意長 production correspondence**:
   任意長を Required に残すなら、独立 theorem/model と Rust loop、
   Vec/caller 接続の refinement を設計する。MP4 C1/C2/C5 と共通化
   できるかは別途評価する。Lean 導入は open decision のまま。
3. **production structure for symbolic fmt/length**:
   symbolic fmt/data length を Kani で扱うには fmt validation と
   decode の分割、検証専用 wrapper、loop step の公開が必要になり
   得る。production 契約変更を伴うため本 analysis では実装しない。
4. **PcmU8/PcmS8 writer variant**:
   writer product contract の判断が必要。proof を足しても解決しない。
5. **controlled assurance pack の現行 228 member 再測定**:
   closeout 前に実行するか、費用と再実行方針を assurance boundary
   で明示するかを決める。本 analysis では実行しない。

## 8. 本 slice の検証範囲

実行した検証の詳細は `verification.md` に記録する。

- `mise run measure-formal-cost-smoke`: Pass。111 groups・
  228 members・errors 0。print-plan のみ。
- `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`:
  Pass。canonical=247 local=228 legacy=19 spike_excluded=12
  proptest=14 deterministic=23 properties=30。
- Kani/Rust lane: NotRun。docs/evidence-only で production、test、
  runner、matrix を変更しないため。

## 9. 実装 slice への引き継ぎ

`wav-pcm-conv-assurance-boundary-closeout` を実装する worker は、
proof を追加せず、まず matrix/spec の正本関係を確認する。matrix
generated file を直接編集する場合は generator との整合を取り、
validation が生成物と source の drift を検出できるようにする。
古い残件文言を単に削除するのではなく、measured-infeasible、
Deferred、Accepted residual、product gap のどれに属するかを残す。

product 9..=10 band を fallback として実装する場合でも、本分析の
cost 外挿を Pass として扱わない。canary-first、post-revert lane、
mutation、byte-for-byte revert、matrix/spec 更新が必要である。
ただし、その実装は本分析の推奨ではなく、coordinator が proof
継続を明示的に選んだ場合の例外である。
