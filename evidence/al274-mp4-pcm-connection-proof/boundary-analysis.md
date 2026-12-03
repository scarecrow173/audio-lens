# MP4-PCM-EXTRACT-007 C1/C2/C5 connection closure boundary analysis

対象は Issue #274 の MP4-PCM-EXTRACT-007 における接続条件 C1（sample table → chunk map）、C2（chunk map → sample extraction/copy）、C5（scalar → frame alignment/interleaving）である。本 slice は Property overall Pass や Issue close を目的にしない。`Refs #274` とし、公開 API、production semantic、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。

base は作業開始時の `bb0bf2d`（PR #339 finite shape、PR #340 first PCM selection 反映済み）である。C6 は PR #340 の fixed 2-entry proof と parser oracle、MP4-TABLE-005 の finite shape は PR #339 の証拠を接続対象として使う。

## 1. 接続合成方針

任意長 invariant は次の 3 要素で閉じる。Kani の bounded proof だけを任意長定理へ読み替えない。

1. **Kani one-step/prefix-transition proof**。production seam が、既に成立している prefix を保持し、1 entry または 1 sample の遷移で必要な事後条件を満たすことを、宣言した有限 prefix shape と scalar domain で網羅する。
2. **文書化した帰納合成**。base case、one-step invariant、caller が同じ transition を順に適用することから、任意有限列に対する induction argument を接続ごとに記録する。これは Lean/Isabelle のような machine-checked theorem ではない。任意長列全体を Kani bounded exhaustive proof と同じ assurance kind に分類しない。
3. **parser oracle / generated regression**。4+ entries、複数 chunk、大きい frame 数、混合 sample-description index を実 writer 経由の production parser に入力し、最終的な byte/sample order を独立 oracle と照合する。sampled proptest は形式証明の代替にしない。

Lean/TLA+ の新規導入は不要と判断する。理由は、この slice が必要とする接続は固定幅の deterministic finite iteration であり、one-step production seam、既存 finite-shape proof、parser count 一致保証、文書化した induction、generated oracle の組合せで Required 接続の証拠を構成できるためである。machine-checked arbitrary-length theorem が今後 Required と判断された場合は、その保証強化を別途承認対象とし、この slice では導入しない。現行方針は契約弱化ではなく、Kani bounded exhaustive、documented inductive composition、Property Tested/parser oracle の assurance kind を分けて記録する。

## 2. harness 数・group・予算

新規 runner group は `mp4-pcm-connection`、4 harness とする。registry は canonical 100/local 81 から canonical 104/local 85 へ増える。legacy inventory 19、spike excluded 12、正規 proptest 13 は変更しない。deterministic regression は C1/C2/C5 connection oracle を追加した分だけ増やし、proptest 件数に混入しない。

| harness | connection | fixed shape | input domain | assume/stub |
| --- | --- | --- | --- | --- |
| `mp4_chunk_map_prefix_step_bounded_exact` | C1 | 既処理 prefix 2 sample + 1 chunk transition、chunk の `spc=2`、global `sizes.len=4`、開始 `idx=2` | prefix entry は full scalar tuple を abstract valid prefix として保持対象にし、append side は full u64 chunk offset/full u32 size/full u32 sd。overflow exact complement を独立 widened oracle で判定する | `kani::assume` なし。fmt/alloc/IO stub、proof-only production 置換なし。unwinding assertions 有効 |
| `mp4_extract_sample_bytes_prefix_step_bounded_exact` | C2 | data 8 byte、prefix 0..2 byte、1 entry transition、選択ごと最大 2 byte | byte alphabet は `{0,1,2,255}`、target/entry sd は 0..2、range class は valid zero/one/two byte・end boundary・past-end・u64 overflow の代表 class。filter/copy/error precedence はこの有限形状で網羅し、full range arithmetic は既存 `mp4_sample_byte_range_exact` が担う | 同上。byte alphabet への写像は exact reparameterization。input narrowing assume ではない |
| `mp4_decode_pcm_integer_prefix_step_width16_bounded_exact` | C5 integer | width16、3 channels × 2 frames = 6 sample、prefix length は sample index に一致 | wire byte alphabet は既存 decode proof と同じ 8 値、signed/endian は全 bool、frame/channel selector は 6 位置の exact finite decomposition、prefix f64 は区別可能な固定値列（prefix 内容値は独立変数にしない） | 同上 |
| `mp4_decode_pcm_float_prefix_step_width32_bounded_exact` | C5 float | width32、2 channels × 2 frames = 4 sample、prefix length は sample index に一致 | wire byte alphabet は同じ 8 値、endian は全 bool、frame/channel selector は 4 位置の exact finite decomposition。非 NaN は widened bits、NaN は classification のみ | 同上。f32 NaN bit exactness は Accepted residual |

設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。Timeout/OOM は Pass にしない。cost cliff に入った場合は領域を縮めず、proof を採用せず、seam 分割と実測を残す。cost cliff と判断する目安は 4 GiB 超過、600 秒到達、または 3 GiB を超えて既存 stream-copy cliff に近づく場合である。ただし 3 GiB 未満でも因果が分かる場合は seam を見直す。

## 3. production seam と接続

### C1 table → map

既存 production seam は `chunk_samples`、`append_chunk_samples`、`build_chunk_map` である。本 slice の proof は production `append_chunk_samples` を直接呼び、非空 prefix を保持したまま 1 chunk 分の sample を global `sizes`/`idx` から写すことを検査する。

接続の構成は次である。

- PR #339 の `mp4-table-finite-shape` proof が 3 entry/4 chunk/5 sample の representative materialization と spc 3/4・sizes len 3/4 の full-scalar append arithmetic を保証する。
- parser は `stsz` count と `stts` count、`stsc` が map する sample 数の一致を `build_chunk_map` / table validation で拒否する。structural corruption は PCM extraction fallback へ変換しない。
- 本 slice の prefix-transition proof は base case（空 prefix）ではなく非空 prefix の保持と 1 chunk step を担う。empty/single/count mismatch は PR #281/#339 の既存 end-to-end proof が担う。
- induction argument: 空 prefix で invariant が成立し、各 chunk で同じ production append transition が prefix を保持して次の ordered suffix を追加し、失敗時には map を返さない。したがって任意有限 chunk 列でも、同じ事前条件（global sizes/idx と per-chunk map）が保たれる限り ordered prefix invariant が成立する。この induction は文書化された合成であり、machine-checked arbitrary-length theorem ではない。

### C2 chunk map → sample extraction/copy

production `extract_sample_bytes` から 1 entry 分の filter/range/append を behavior-preserving に private seam へ分け、loop はその seam を decode order に適用する形へ揃える。proof は seam を直接呼び、次を検査する。

- prefix bytes が変わらない。
- 選択外 entry は invalid range であっても読み取らず skip する。
- 選択内 valid entry は range 内 byte を正確に末尾へ追加する。
- 選択内 invalid entry は最初の range error を返し、step 自身は output prefix を変更しない。

full u64/u32/usize range arithmetic exactness は既存 `mp4_sample_byte_range_exact` に接続する。3 entry copy-order/first-error proof は既存 stream-copy slice の証拠、4+ entries/大容量は generated parser oracle で補完する。induction argument は C1 と同じく、同一 transition を decode order に適用すれば ordered concatenation invariant が任意有限 entry 列へ拡張されるという文書化合成である。OOM や Vec allocator 自身は保証対象外である。

### C5 scalar → frame alignment/interleaving

production `decode_pcm_bytes` の sample loop を behavior-preserving に indexed production seam へ揃え、1 sample step が `sample_index * width` の wire bytes を decode して output index `sample_index` に追加することを証明する。`sample_index = frame * channels + channel` の有限形状で、prefix length と output index 一致、prefix 保持、scalar conversion oracle との一致を検査する。

C4 は既存 scalar conversion proof（integer 全 wire bits、float32/64 の宣言済み範囲）に接続する。C5 proof は conversion semantics を再証明するのではなく、dispatch 後の正しい wire window と output position を所有する。任意長 stream、OOM、Vec allocator、3+ frame や 4+ channel の全組合せは直接証明せず、文書化した induction と generated parser oracle で補完する。

## 4. mutation plan

少なくとも次の production semantic mutation を個別に確認する。diagnostic-only mutation、runner error、harness compile error は検出証拠にしない。

1. C1: `append_chunk_samples` が 2 個目以降の sample offset に現在 cursor ではなく chunk 先頭を使う。
2. C2: sample-description filter を反転し、選択外を copy して選択内を skip する。
3. C5: wire window start を `sample_index * width` からずらす。

期待は対象 proof が `VERIFICATION:- FAILED`、lane verdict `fail`、exit 1 である。確認後は保存した byte-for-byte copy で完全 revert し、`cmp` と SHA-256 を記録する。post-revert canonical lane を再実行し、その evidence を canonical evidence とする。

## 5. parser oracle / generated regression

`crates/al-media/tests/mp4.rs` に deterministic generated oracle を追加する。少なくとも次を覆う。

- 4+ chunk / 4+ mapped sample entry、複数 chunk boundary、可変 sample size、mixed sample-description index で、選択 description の bytes だけが decode order で連結される。
- 3 channels × 4 frames 以上の integer stream で frame/channel ordering が保持される。
- float32/64 を含む既存 fixed proof 外の大容量側として、複数 frame の generated stream が独立 expected sequence と一致する。

これらは Kani proof の代替ではなく、arbitrary-length induction の reachability/production integration を確認する regression evidence である。

## 6. unproven scope

本 slice で Pass にしない領域は次である。

- MP4-PCM-EXTRACT-007 Property overall。C1–C6 assembly の verdict は接続条件と残存 scope を見て判断する。
- arbitrary-length invariant の machine-checked theorem。documented induction と Kani bounded proof を同じ assurance kind にしない。
- len3+ sample-description scan、dynamic stsd entry 数、whole parser symbolic proof。
- 4+ entries や大容量 stream の Kani bounded exhaustive proof。generated oracle の coverage であって exhaustive proof ではない。
- f32 NaN sign/payload/quiet bit exactness（Accepted residual。NaN classification は維持）。
- Vec allocation/OOM、I/O、diagnostics 文言、compressed codec semantics、公開 API 全体 no-panic。
- WAV selective formal、AVI residual、cost matrix assurance-pack 実測、runner/Daily tactical redesign、Issue close。

## 7. assembly と verdict 更新方針

実装後に C1–C6 の事前条件充足・事後条件合成の対応表を作る。Property overall verdict は、Required 接続が宣言した assurance kind で揃い、残存領域が Property の核心を構成しない場合にだけ更新を検討する。verdict flip が「任意長の machine-checked theorem がなくても Property overall Pass」と解釈されるなど保証範囲の変更解釈になる場合は flip せず、Coordinator 判断へ残す。少なくとも本 boundary では、local connection closure は保証を強めるが、whole parser/dynamic allocation/compressed codec/diagnostics を含む公開 API 全体の証明ではないことを明記する。
