# Issue #274 closeout evidence reassessment

Issue #274 の close 可否を、現行 main の evidence に対して再評価した記録である。この slice では Kani、proptest、Runtime Verification を再実行していない。再評価は最新の判断材料を置くものであり、過去の evidence を書き換えるものではない。

## 1. 再評価の基点

- リポジトリ: `scarecrow173/audio-lens`
- この slice のブランチ: `docs/274-closeout-reassessment`
- 参照した `origin/main`: `971acfc59532e653787f8e620a1186edc33451f7`（PR #346 の docs index merge）
- coverage matrix: [`al274-kani-coverage-matrix/coverage-matrix.json`](./al274-kani-coverage-matrix/coverage-matrix.json)、2026-12-03 生成、baseline `6ca980710fa7b34a3c29182f0c597ed8098711eb`
- matrix の現在値: canonical 104、local 85、legacy 19、spike excluded 12、proptest 13、deterministic regression 15、Property 30
- cost measurement: [`al274-cost-matrix-completion/cost-measurement.json`](./al274-cost-matrix-completion/cost-measurement.json) と [`cost-measurement.md`](./al274-cost-matrix-completion/cost-measurement.md)
- MP4-TABLE-005: [`al274-mp4-table-overall/verification.md`](./al274-mp4-table-overall/verification.md) と `al274-mp4-table-overall` docs chain
- matrix の構造検証: `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` は exit 0 を確認済み

旧 closeout evaluation は歴史的 evidence として残るが、その validator は当時の固定値 — canonical 90/71、30 cost groups、71 verified、elapsed 1595.759 s、RSS 3526920 KiB — を持つ。現行 main で失敗しても製品 regression ではなく、旧 evaluation が基点時点の記録であることを示す。

## 2. close 判定

**現時点では close できない。**

前回 evaluation からの改善はある。MP4-TABLE-005 は bounded connection assembly の範囲で Property overall **Pass** になり、cost matrix には controlled assurance-pack lane の実測が入った。それでも WAV、MP4、AVI に Required assurance gap が残る。

最小単位の blocking row は次の通りである。

| blocking row | 現在の verdict | close を止める理由 |
| --- | --- | --- |
| WAV-FMT-005 | `NotRun` | fmt/data presence、duplicate、order の selective local proof が未実装 |
| WAV-WRITER-009 | `Property Tested Pass / selective formal NotRun` | proptest は Pass だが、parameter/header/backpatch/padding の Required selective Bounded Exhaustive が未実装 |
| WAV-PCM-CONV-007 | `local proof Pass / Property overall NotRun` | scalar decode/encode は Pass。Property overall には NaN exactness の分類、writer integration、frame interleaving/sample loop、round-trip 全体の境界判断が残る |
| MP4-PCM-EXTRACT-007 | `local proof Pass / Property overall NotRun` | C1–C6 は宣言した assurance kind で接続済み。ただし任意長合成は machine-checked theorem ではなく documented induction なので、Pass への flip は保証範囲の判断が必要 |
| AVI-STREAM-002 | `local proof Pass / Property overall NotRun` | declaration correspondence 全体、任意長 nested walker、複数 `strl`、packet body boundary、timing/PCM/video integration が不足 |
| AVI-MOVI-003 | `local proof Pass / Property overall NotRun` | body boundary/lifetime composition、4+ entries、実 Vec accumulation、無制限 iteration、tag+body の完全合成が不足 |
| AVI-TIME-004 | `local proof Pass / Property overall NotRun` | 1 packet state composition は Pass。複数 packet accumulation invariant、stream separation/interleaving、parser integration が不足 |
| AVI-PCM-005 | `local proof Pass / Property overall NotRun` | PCM conversion semantics、任意長 copy/dynamic Vec、missing-vs-empty behavior、error precedence、parser integration が不足 |
| AC14 の文書同期 | partial | matrix validator は Pass。一方、boundary spec の一部に MP4-TABLE-005 を NotRun とする古い記述と古い deterministic count が残り、旧 evaluation validator は point-in-time の固定値で現行 main に合わない |

さらに、最終 close には merge 後 main SHA に対する必須 CI/Daily の確認が必要である。これは Coordinator が行う統合検証であり、この文書 slice では取得できない。

## 3. 受入条件マトリクス

| AC | 受入条件 | 再評価 | evidence と解釈 |
| --- | --- | --- | --- |
| AC1 | 旧 21 proof と対応 Property Test、保証範囲、残留リスクの対応表 | **充足** | inventory/classification が歴史台帳として存在し、現行 matrix は legacy 19、spike 12 を分離する |
| AC2 | WAV Property の assurance、粒度、境界、手法、予算の定義 | **充足** | boundary spec/design が Required assurance と budget を定義する。実行欠測は AC13 で扱う |
| AC3 | chunk boundary、scan progress、range の局所形式検証が実用予算内で完了 | **充足** | WAV-CHUNK-003、WAV-SCAN-004、WAV-RANGE-008 は Pass |
| AC4 | local proof を公開 API 全体 no-panic へ転用しない | **充足** | matrix と boundary docs が unproven scope を明示し、この再評価も同じ規則を使う |
| AC5 | fmt stub の等価性と条件付き保証の再評価 | **充足** | spike/formal docs が採用条件、除外範囲、実効限界を記録する |
| AC6 | input domain、assume、bound、mutation/truncation 分割の監査 | **充足** | matrix が domain/bound/assume/mutation evidence を保持する |
| AC7 | MP4/AVI も Property 起点で構成し Required verification を実行 | **一部充足** | MP4-TABLE-005 は Pass に改善。ただし MP4-PCM-EXTRACT-007 と AVI 4 rows は Property overall NotRun |
| AC8 | mutation 等による検出能力 | **充足** | canonical rows に mutation evidence がある |
| AC9 | 旧新検証の保証範囲・実行時間・ピークメモリ・再実行コストの比較 | **充足（比較不能性を含む）** | controlled assurance-pack lane が新検証を実測。legacy は多くが timeout で完了していないため `not-comparable` と分類し、timeout を完了時間にしない |
| AC10 | spike harness と正式 proof の分離 | **充足** | `spike_excluded=12` で、matrix validator Pass |
| AC11 | 既存製品契約・精度・正常/異常系の維持 | **充足（この slice の範囲）** | production/test code は未変更。最終的な統合確認は merge 後 CI/Daily |
| AC12 | 正規 Property Test と対象 crate regression | **充足** | matrix は proptest 13、deterministic regression 15 を記録。この slice では再実行しない |
| AC13 | Required な形式的保証が Pass し、未証明領域を管理 | **未充足** | unproven scope は管理されているが、Required selective/local/connection assurance に NotRun が残る |
| AC14 | 仕様・検証スキル・mise・証跡・Sync Commit の整合 | **一部充足** | coverage matrix validator は現行 matrix と整合。一方、boundary spec の古い記述と旧 evaluation validator の固定値に同期欠測がある |
| AC15 | Ruviform へ還元する課題の分離 | **充足** | この再評価で新たな Ruviform 側課題は見つからなかった |

集計: 充足 12、一部充足 2、未充足 1。AC7 と AC14 が一部充足、AC13 が中心 blocker である。

## 4. Property verdict matrix

30 Property はすべて `Required` である。「close 影響」の意味は次の通りである。**ok** は close を止めない、**deferred ok** は proptest primary Pass + formal Deferred が設計どおり、**blocker** は Required assurance が不足する。

| Property | 現在の overall verdict | close 影響 | residual の読み方 |
| --- | --- | --- | --- |
| WAV-SIG-001 | Pass | ok | 宣言した bounded local/proptest 範囲で充足 |
| WAV-RIFF-002 | Pass | ok | arithmetic helper は充足。 wider integration は範囲外 |
| WAV-CHUNK-003 | Pass | ok | boundary walker は充足。大きな chunk 数と未知 semantic は範囲外 |
| WAV-SCAN-004 | Pass | ok | small scan model は充足。無制限 termination は範囲外 |
| WAV-FMT-005 | NotRun | blocker | selective local proof 未実装 |
| WAV-PCM-LAYOUT-006 | Pass | ok | scalar validation exact/complement は充足 |
| WAV-PCM-CONV-007 | local proof Pass / Property overall NotRun | blocker | scalar conversion/writer encode は Pass。NaN 分類と overall boundary の判断が残る |
| WAV-RANGE-008 | Pass | ok | range arithmetic は充足 |
| WAV-WRITER-009 | Property Tested Pass / selective formal NotRun | blocker | selective arithmetic/header/backpatch/padding 未実装 |
| WAV-ROUNDTRIP-010 | Property Tested Pass / formal Deferred | deferred ok | end-to-end symbolic Kani は設計上 Deferred |
| WAV-CORRUPT-011 | Property Tested Pass / formal Deferred | deferred ok | whole-call Kani は設計上 Deferred |
| MP4-SIG-001 | Pass | ok | signature predicate は充足 |
| MP4-BOX-002 | Pass | ok | box header boundary は充足 |
| MP4-SCAN-003 | Pass | ok | 宣言した scan boundary は充足 |
| MP4-STRUCT-004 | Property Tested Pass / formal Deferred | deferred ok | structural formal coverage は現行設計で Required ではない |
| MP4-TABLE-005 | Pass | ok | bounded connection assembly は Pass。任意長/full integer table と parser whole-call symbolic は範囲外 |
| MP4-PCM-DECL-006 | Pass | ok | declaration boundary は充足 |
| MP4-PCM-EXTRACT-007 | local proof Pass / Property overall NotRun | blocker | C1–C6 は接続済み。任意長合成が machine-checked でないため保証範囲の判断が必要 |
| MP4-PARTIAL-008 | Property Tested Pass / formal Deferred | deferred ok | partial ingest の whole-call formal は Deferred |
| MP4-ROUNDTRIP-009 | Property Tested Pass / formal Deferred | deferred ok | symbolic end-to-end round-trip は Deferred |
| MP4-CORRUPT-010 | Property Tested Pass / formal Deferred | deferred ok | corruption whole-call symbolic proof は Deferred |
| AVI-CHUNK-001 | Pass | ok | chunk boundary は充足 |
| AVI-STREAM-002 | local proof Pass / Property overall NotRun | blocker | declaration materialize/order は Pass。correspondence と integration が不足 |
| AVI-MOVI-003 | local proof Pass / Property overall NotRun | blocker | tag/entry/scan は Pass。body lifetime/composition が不足 |
| AVI-TIME-004 | local proof Pass / Property overall NotRun | blocker | clock scalar と 1 packet composition は Pass。multi-packet accumulation/interleaving が不足 |
| AVI-PCM-005 | local proof Pass / Property overall NotRun | blocker | strf/wb concat は Pass。PCM semantics、copy、error precedence、parser integration が不足 |
| AVI-VIDEO-006 | Property Tested Pass / selective formal partial | ok（残余明示） | Required assurance は Property Tested。selective formal partial は補助であり close blocker ではない |
| AVI-PARTIAL-007 | Property Tested Pass / formal Deferred | deferred ok | formal whole-call は Deferred |
| AVI-ROUNDTRIP-008 | Property Tested Pass / formal Deferred | deferred ok | symbolic end-to-end は Deferred |
| AVI-CORRUPT-009 | Property Tested Pass / formal Deferred | deferred ok | corruption whole-call symbolic は Deferred |

## 5. residual の分類

### Accepted residual

matrix 上で Accepted residual と明示されているのは、**MP4 f32 NaN sign/payload/quiet bit** の 1 件だけである。NaN 分類は維持し、符号・payload・quiet bit の bit 同一性は製品契約として保証しない。

WAV f32 decode/writer encode にも同種の制限が見えるが、matrix では Accepted residual として確定していない。ここには boundary classification gap がある。MP4 の判断を WAV へ自動適用せず、WAV でも同じ契約にするのか、Required/unproven のままにするのかを決める必要がある。

### Deferred として妥当なもの

round-trip、corruption、partial ingest、構造全体の `Property Tested Pass / formal Deferred` は、Required selective formal の NotRun とは別である。proptest primary が Pass し、Deferred 判断が明示されている限り、現行設計では close を止めない。

### evidence construction gap

新しい proof または connection evidence が必要な残件は次の通りである。

- WAV-FMT-005 selective structural proof。
- WAV-WRITER-009 selective parameter/header arithmetic proof。
- AVI-STREAM-002 declaration correspondence、nested walker、複数 `strl` integration。
- AVI-MOVI-003 body boundary/lifetime composition、larger finite/unbounded iteration boundary。
- AVI-TIME-004 multi-packet accumulation、stream separation、interleaving。
- AVI-PCM-005 PCM conversion semantics、copy behavior、error precedence、parser integration。

### boundary decision gap

proof を追加する前に判断が必要なのは 2 件である。

1. **MP4-PCM-EXTRACT-007**: documented induction + parser oracle を現行 Required assurance として十分と認めるか、machine-checked arbitrary-length theorem を要求するか。
2. **WAV-PCM-CONV-007 / WAV NaN**: f32 NaN sign/payload/quiet bit を MP4 と同じ Accepted residual にするか、Required/unproven のままにするか。また、writer integration/frame interleaving のどこまでを Property overall に含めるか。

## 6. cost matrix の解釈

controlled assurance-pack lane `controlled-assurance-pack-2026-12-03T14-07-08-907Z` は、WSL Ubuntu 24.04、Kani 0.68.0、CBMC 6.11.0、parallelism 1 で実行された。計測コマンドは `mise run measure-formal-cost`、対象コマンドは `mise run test-formal-kani` である。

主な実測値:

- 85/85 harness Pass。
- lane wall time: 2763.734 s。
- observed attempt elapsed 合計: 2761.267 s。
- proof ごとの max observed RSS: 4,031,720 KiB。
- lane exit code 0、timeout なし。

Property aggregate の現在値は coverage matrix の `cost_matrix` を正本とする。MP4-TABLE-005 は PR #345 の反映後に 24 members、331.062 s、max RSS 3,608,528 KiB、Property overall Pass である。`cost-measurement.md` の 23 members / `local proof Pass / Property overall NotRun` の行は measurement 実行時点の歴史的 view であり、現行 verdict へ転記しない。

比較分類:

- controlled pack vs 別々の group run 合計: **partial**。proof population は同じでも、cache、実行日、process boundary、lane boundary が違う。
- controlled members vs prior group members: **partial**。同じ harness の観測値はあるが、checkout/cache/build reuse が同一ではない。
- new local pack vs legacy whole-call: **not-comparable**。legacy の多くは完了していない。timeout/abort を completion time にせず、symex 中 RSS sample を完了プロセスの max RSS と同じ指標にしない。

未計測のまま残るもの:

- lane process-tree peak RSS。
- dependency/build/solver cache reuse。
- proptest、connection conditions、Deferred、legacy whole-call の controlled Kani lane 内コスト。
- rerun scenario の lane wall time。

例: `rerun-mp4-extract-sample-bytes-v1` は `mp4-pcm-stream-copy` の 2 members を選び、expected observed attempt elapsed 791.939 s、max observed RSS 4,031,720 KiB。scenario lane wall time は未実行なので `null` であり、controlled pack lane wall を按分しない。

AC9 の解釈: 比較不能性を含めた比較は済んでいる。legacy と新検証の speedup/memory reduction ratio は、baseline が完走せず保証範囲も違うため、意味のある数値として出せない。この比率を close 条件にすることは推奨しない。

## 7. Lean/TLA+ と追加 tooling

現時点で追加 tooling は Required ではない。

- **Lean** は、MP4-PCM-EXTRACT-007 の documented induction や AVI-TIME-004 の multi-packet accumulation/overflow invariant を machine-checked theorem にすると Coordinator が判断した場合の候補である。
- **TLA+** は、track selection、packet interleaving、walker/body ownership のような状態機械や振る舞いモデルを検査する候補である。Rust implementation の byte-level exactness を直接証明しないため、model/implementation correspondence を先に定義する必要がある。
- 既存の **Kani/proptest** は、scalar fixed-width proof、finite bounded scan、parser oracle、mutation evidence に十分使える。

したがって次の action は Lean/TLA+ 導入ではなく、2 件の boundary decision gap に対する保証範囲の判断である。tooling はその判断の結果としてだけ評価する。

## 8. 次に dispatch すべき concrete slice

推奨順序と lease 候補は次の通りである。

| 優先度 | slice | lease 候補 | 主な検証 lane |
| ---: | --- | --- | --- |
| 1 | MP4-PCM-EXTRACT-007 の assurance 判定 + WAV f32 NaN の分類 | 対象 matrix rows、`docs/specs/formal-verification-boundary.md`、decision evidence | `validate-matrix.mjs`。文書/判断のみなら Runtime/Formal は NotRun |
| 2 | WAV selective formal closure: WAV-FMT-005 と WAV-WRITER-009 | `crates/al-media/src/wav.rs` の proof seam、関連 harness/group | `mise run test al-media`、`mise run test-formal-kani` の WAV group/subset、mutation evidence |
| 3 | WAV-PCM-CONV-007 overall closure（NaN/writer boundary 判断後） | matrix row、writer/decode connection evidence、boundary docs | selective WAV proofs、proptest roundtrip、`mise run test al-media` |
| 4 | AVI-TIME-004 multi-packet accumulation/interleaving | AVI clock/packet seam、`avi-clock-*` harness | selective AVI clock group、`mise run test al-media` |
| 5 | AVI-MOVI-003 / AVI-STREAM-002 walker/body composition。必要なら分割 | AVI walker/movi/strh/strl seam と関連 harness | selective AVI groups、`mise run test al-media` |
| 6 | AVI-PCM-005 PCM semantics/copy/error precedence/parser integration | AVI PCM/wb/strf seam、shared WAV conversion boundary | selective AVI/WAV conversion groups、`mise run test al-media` |
| 7 | AC14 の文書同期修正 | `docs/specs/formal-verification-boundary.md` と関連 docs。旧 evaluation validator の扱いは別途承認 | Markdown/link check、`validate-matrix.mjs` |

同じ matrix row や boundary file を触る slice を並列 dispatch する場合は、Coordinator が lease を明示的に分ける必要がある。

## 9. この slice の検証

この slice は documentation/evidence のみを追加する。production code、test code、coverage matrix verdict、既存 evidence は変更していない。

実施した検証:

- `node evidence/al274-kani-coverage-matrix/validate-matrix.mjs` — exit 0、`PASS canonical=104 local=85 legacy=19 spike_excluded=12 proptest=13 deterministic=15 properties=30`
- ファイル存在と Markdown リンクの確認 — PASS
- `mise exec -- prek run --all-files` — exit 0。trailing whitespace、end of files、mixed line ending、YAML/TOML、private key detection、biome、workflow checks が Pass

実施しなかった検証:

- Runtime Verification: **NotRun**。runtime 変更がないため。
- Formal Verification: **NotRun**。proof を追加・変更していないため。
- Rust workspace build/test: **NotRun**。docs-only の変更のため。
