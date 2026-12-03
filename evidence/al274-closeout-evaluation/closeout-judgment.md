# Issue #274 closeout judgment

## 判定

**現行 evidence では Issue #274 を close できない。** この slice は判定材料を残すだけであり、Issue close は行わない。

close 不可の直接理由は次の 3 件である。

1. **AC7: MP4/AVI Required 検証が完了していない。** MP4-TABLE-005、MP4-PCM-EXTRACT-007、AVI-STREAM-002、AVI-MOVI-003、AVI-TIME-004、AVI-PCM-005 は local proof Pass でも Property overall NotRun である。
2. **AC9: cost comparison が一部欠測である。** 保証範囲と group 再実行 cost の比較はあるが、Property/assurance-pack の実測がなく、旧 whole-call proof との実行時間・ピークメモリ比較は完了値ではなく比較不能条件の明示に留まる。
3. **AC13: Required な形式的保証の NotRun が残る。** WAV-FMT-005、WAV-WRITER-009、WAV-PCM-CONV-007 に加え、MP4/AVI core Property の Required 接続証拠が残る。formal Deferred は失敗ではないが、Required selective/local/connection proof の NotRun を Deferred と読み替えない。

## close 判定に使う分類

| 分類 | 現行判定 | close への影響 |
| --- | --- | --- |
| Required / Pass | 11 Property が clean Pass。71 canonical local proof はすべて Pass | 宣言した boundary 内では有効。Property overall へ自動転用しない |
| Required / NotRun | WAV-FMT-005、WAV-WRITER-009 selective formal、MP4/AVI core Property の overall/connection evidence | close blocker |
| formal Deferred | roundtrip、corruption、partial ingest、structural facts 等の whole-call/end-to-end symbolic proof | 主保証が Property Tested Pass なら close blocker ではない。Required selective formal の欠測と混同しない |
| Unsupported | 現行 canonical local proof に Unsupported verdict はない | close blocker ではない。Lean candidate の表記は evaluation not run として整理する |
| Accepted residual | MP4 f32 NaN sign/payload/quiet bit の 1 件 | 契約上保証しない残留。close blocker ではないが、未証明領域台帳から外さない |

## 残件 owner

owner は役割ベースである。人や Issue の割り当てをここで確定しない。

| 残件 | owner role | 必要な成果 | close との関係 |
| --- | --- | --- | --- |
| MP4-TABLE-005 residual | al-media proof implementation owner | stts/ctts time accumulation、大きな有限 table shape、parser integration、mutation/cost evidence | AC7/AC13 を解除する前提 |
| MP4-PCM-EXTRACT-007 C1–C6 | al-media proof implementation owner | table→map、copy、validation、scalar、interleaving、first PCM selection の接続証拠。Accepted residual は維持 | AC7/AC13 を解除する前提 |
| AVI-TIME-004 residual | al-media proof implementation owner | 複数 packet accumulation、stream separation/interleaving、parser integration。必要なら Lean candidate の採否 | AC7/AC13 を解除する前提 |
| AVI-MOVI/STREAM/PCM residual | al-media proof implementation owner | walker/body boundary/lifetime、declaration correspondence、PCM conversion semantics、parser integration | AC7/AC13 を解除する前提 |
| WAV selective formal residual | al-media proof implementation owner | WAV-FMT-005、WAV-WRITER-009、WAV-PCM-CONV-007 の Required selective/local/connection proof | AC13 を解除する前提 |
| cost matrix completion | verification infrastructure owner | controlled assurance-pack lane、Property aggregate、必要なら representative legacy measurement | AC9 の欠測を埋める |
| vocabulary/ledger cleanup | verification ledger owner | Lean candidate の `Unsupported / evaluation not run` 表記、Accepted residual の機械可読分類 | 混同防止。単独では close を unblock しない |
| merge 後統合 CI/Daily | Coordinator | 対象 main SHA の必須 CI/Daily evidence | Issue close 前の統合検証 |

## 優先順位付き後続 slice 案

1. **MP4-TABLE-005 residual closure。** MP4 PCM C1 の前提となる table arithmetic を閉じる。stts/ctts time accumulation、spc 3/4、sizes 3..4、複数 sample/chunk/stsc entry、parser integration を対象にする。直接拡張で cost cliff に入る場合は seam 分割から始める。
2. **MP4-PCM-EXTRACT-007 C1–C6 closure。** table、copy、validation、scalar、interleaving、parser first PCM selection を接続する。C1/C2/C5 は任意長または有限 prefix の方針を先に確定し、C6 は実 parser integration oracle を使う。f32 NaN bits は Accepted residual のまま扱う。
3. **AVI-TIME-004 multi-packet closure。** 初期化と 1 packet composition proof を土台に、複数 packet accumulation invariant、stream separation/interleaving、termination/overflow invariant を検証する。任意長 invariant は Lean candidate の採否を先に判定する。
4. **AVI-MOVI/STREAM/PCM closure。** body boundary/lifetime composition、複数 strl と nested walker、PCM conversion semantics、parser integration をまとめてではなく、invariant ごとに分けて閉じる。
5. **WAV selective formal closure。** WAV-FMT-005、WAV-WRITER-009、WAV-PCM-CONV-007 の残りを閉じる。MP4/AVI 以外だが、AC13 が残る限り Issue close はできない。
6. **cost matrix completion。** canonical local assurance pack を controlled lane で 1 回測り、Property aggregate と rerun scenario を matrix へ追加する。厳密な旧新定量比較が必要な場合だけ representative legacy 3 件を instrumented measurement する。
7. **vocabulary/ledger cleanup。** Lean evaluation not run と Unsupported の表記、Accepted residual の機械可読分類を整理する。coverage matrix の成果を弱めない範囲で行う。

## close 可能になる条件

- AC7 の MP4/AVI core Property が Required evidence Pass または明示的に承認された Deferred/Accepted residual のみになる。
- AC13 の Required selective/local/connection proof NotRun が解消される。
- AC9 の controlled assurance-pack measurement と Property aggregate が evidence 化される。または Coordinator が「比較不能条件の明示」を AC9 充足と承認したことが記録される。
- 対象 main SHA の統合 CI/Daily evidence が Coordinator により確認される。

## 判断メモ

- `Property Tested Pass / formal Deferred` は Required verification の未実施ではない。proptest primary の設計に従う Pass であり、whole-call formal を Deferred へ置いた状態である。
- `local proof Pass / Property overall NotRun` は半分の成功ではなく、局部証拠はあるが Required 接続が未完了の状態である。
- f32 NaN sign/payload/quiet bit は Accepted residual であり、MP4-PCM-EXTRACT-007 の C1–C6 NotRun と同じ残件ではない。
- Lean candidate は現行 Required assurance ではない。`Unsupported / evaluation not run` の表記を、そのまま環境非対応の Unsupported verdict として数えない。
