# MP4 PCM track-inclusion predicate selective exact proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 C6 のうち、`decode_mp4` が構築する `pcm_tracks`
filter の per-track predicate である。本書は実装前に確定した境界である。track 列挙そのもの、
handler 判定、sample table、PCM byte extraction、payload decode semantics、parser
integration 全体、AVI、WAV conversion/writer はこの slice の保証に含めない。

## 0. slice 選定の経緯

当初候補は C6 first PCM selection の bounded tail-window frontier 延伸
（len 65..=72、singleton-len × symbolic position 1 分割、8 proofs）だった。canary
（len 72）と diagnostic lane の実測で、この延伸は 4 GiB RSS 予算を満たさないことが
判明した。

- len 64（前 slice の post-revert 実測）: peak RSS 2914364 KiB（約 2.78 GiB）
- len 65（diagnostic）: verification SUCCESSFUL、peak RSS 5043516 KiB（約 4.81 GiB）、約 203 s
- len 66（diagnostic）: peak RSS 5161788 KiB（約 4.92 GiB）、約 205 s
- len 72（canary）: verification SUCCESSFUL、peak RSS 5800380 KiB（約 5.53 GiB）、257.6 s

len 64→65 の 1 entry 増で約 2.1 GB の段差があり、singleton-len × symbolic position 1
分割（symbolic entry instance 数 = 1 一定）でも solver の探索状態が phase transition を
起こす。len 範囲を len 65 単体へ狭めても 5043516 KiB で予算超過のため、tail-window 系の
frontier 延伸は現行 proof 形状では実質的に閉じていると判断した。oracle を弱めて Pass に
見せかけることは行わず、len 65..=72 は引き続き NotRun のまま正直に記録する。

代替として、C6 の残件で coverage を前進させる最小 slice として、first-match scan では
なく `pcm_tracks` filter が各 track の sound entry 列へ適用する per-track predicate
（`first_pcm_declaration` の結果に `pcm_supported_width` の capability gate を合成する
`is_some_and` 条件）を選んだ。first-match（index/entry/layout）と capability width は
それぞれ既存 proof が個別に証明済みだが、両者の合成 predicate 自体には proof がなく、
unsupported-width の first PCM declaration が後続 supported declaration を妨げずに
track を除外するという C6 の中核 semantics は未検査だった。

## 1. Property と製品リスク

MP4 の `soun` sample entry 列は、`pcm_tracks` metadata と最初に復号する track の選択を
決める。filter predicate を誤ると、PCM declaration を持つ track を capability 未対応と
誤認して metadata から落とす、あるいは unsupported-width の first PCM declaration を
持つ track を含めて decode 対象に選んでしまい、後続の supported PCM declaration が
存在しても救済されない（first-match 規則により scan は最初の PCM declaration で止まる）。
結果として partial ingest の `pcm_tracks` observation と extraction selection が変わる。

この slice が所有する Property は次の 1 つである。

**MP4-PCM-EXTRACT-007 C6 track-inclusion predicate。** 固定 4 entry の sound entry
配列の任意 prefix（長さ 0..=4）について、production の filter 条件式
`first_pcm_declaration(&entries[..len]).is_some_and(|(_, _, layout)|
pcm_supported_width(&layout).is_some())` が、独立 oracle（prefix 内で最初に
`expected_pcm_layout` が `Some` となる entry の `expected_capability_width` が
`Some` かどうか）と一致する。

具体的には次を証明する。

- prefix 内に PCM declaration がなければ track は含まれない（`None` → `false`）。
- 最初の PCM declaration の layout が capability supported なら track は含まれる。
  後続 entry の内容には依らない。
- 最初の PCM declaration の layout が capability unsupported（zero channels、
  zero sample_rate、または unsupported width）なら track は含まれない。後続に
  supported PCM declaration があっても first-match 規則により救済されない。
- prefix 長 0（空 slice）では含まれない。

proptest は引き続き executable production oracle/regression lane であり、local proof の
代替にも local proof の重複証明にもしない。proof は track 列挙（`traks.iter()
.enumerate().filter().map()`）、handler 判定、sample table、extraction、conversion、
diagnostics、I/O、allocation、payload semantics を証明済みとみなさない。

## 2. exact input domain

入力は production `SoundEntry` の fixed scalar declaration field だけである
（`mp4_pcm_declaration_classification_exact` /
`mp4_pcm_capability_width_exact` と同一 domain）。

- `entries`: 固定 4 要素配列。各要素は `symbolic_sound_entry()` が生成する
  full scalar declaration domain（`format: [u8;4]` 全 2^32 bit pattern、
  `channels: u16` / `bits: u16` / `sample_rate: u32` 全数値領域、
  presence bit 付き `lpcm_flags: Option<u32>` / `pcmc: Option<(u8,u8)>` の
  exact reparameterization）。
- `len`: `usize::from(kani::any::<u8>() % 5)` による prefix 長 0..=4 の
  exact reparameterization。全 5 値が到達可能で、input narrowing `assume` はない。

`expected[j] = expected_pcm_layout(&entries[j])` を独立 oracle として保持し、
oracle 側の capability 判定には production と同じ規則を持つ
`expected_capability_width`（zero channels/sample_rate gate + width matrix）を使う。
`expected_pcm_layout` / `expected_capability_width` は既存 proof と共有する
proof-local oracle であり、production truth を迂回する proof-only implementation
ではない。

proof family は bounded_len_exact（prefix 0..=4、4 symbolic entries）と同じ shape を
採用する。分岐は fourcc equality、`pcmC` presence、flag bit、width matrix、
zero-value gate の finite bitvector 条件と高々 4 iteration の scan/oracle loop だけで、
`Vec`、I/O、allocation、fmt を含まない。unwind 10 は scan/oracle loop/fourcc 比較を
覆う structural bound（実 iteration 上限 4 + margin）であり、dead unroll を抑える。

## 3. 証明する性質

production 式 `first_pcm_declaration(&entries[..len]).is_some_and(|(_, _, layout)|
pcm_supported_width(&layout).is_some())`（実際の production 式は
`decode_mp4` 内の filter が使う同じ production 関数の合成）と、独立 oracle

```
oracle = false
for j in 0..len:
    if expected[j].is_some():
        oracle = expected_capability_width(expected[j]).is_some()
        break
```

の boolean 一致を `assert_eq!(included, oracle)` で証明する。

- `first_pcm_declaration` が `Some` を返すのは prefix 内に `pcm_layout(entry)` が
  `Some` となる最初の entry が存在するときだけであり、その index/entry/layout の
  正しさは bounded_len_exact 系 proof が所有する。本 proof は selection の
  index/entry/layout 同一性を再検査せず、返り値 layout への capability gate 合成
  だけを検査する。
- `pcm_supported_width` の zero channels/sample_rate gate と width matrix は
  `mp4_pcm_capability_width_exact` が単体で証明済みであり、本 proof はそれを
  first-match 結果へ適用した合成 semantics を検査する。
- oracle は prefix を先頭から走査して最初の `Some` で停止するため、production の
  `find_map` first-match 規則と同じ停止条件を持つ。後続 entry は first PCM
  declaration が見つかった時点で oracle からも除外される。

## 4. production への接続条件

1. production `first_pcm_declaration` と `pcm_supported_width` が唯一の seam であり、
   harness はこれらを直接呼ぶ。filter 条件式は `decode_mp4` 内の inline 式
   （`crates/al-media/src/mp4.rs` の `pcm_tracks` 構築部）と同じ production 関数の
   合成を harness 内で再構成したものであり、fourcc/layout/capability logic を
   proof 内だけへ複製して実物判定を迂回しない。ただし filter 式そのもの
   （`is_some_and` の適用形）は production コードの一部ではなく seam 合成の
   再構成であり、filter 式が将来変更された場合の drift は parser oracle /
   deterministic test 側の接続条件が担う（既存 C6 proof と同じ seam 証明の限界）。
2. `pcm_tracks` は handler 判定なしに全 track の `t.sound` へ filter を適用する
   現行規則を変えない。本 proof は per-track predicate のみを対象とし、track
   列挙・`handler == b"soun"` 判定・`extract_pcm` gate は対象外である。
3. extraction loop は `first_pcm_declaration` の結果から `sd_index` を作り、
   unsupported capability を別途 observation する既存 error precedence を変えない。
   本 proof はその precedence を証明しない。
4. `cfg(kani)` による製品置換、fmt/alloc/IO stub、proof専用の不自然な抽象化、
   任意の `kani::assume` input narrowing は使わない。unwinding assertions は
   有効のままとし、loop bound を外さない。

## 5. 検証しない領域

この slice の local proof は次を証明しない。

- `pcm_tracks` の track 列挙（enumerate/filter/map/collect）、handler 判定、
  `extract_pcm` gate、track index の `u32` 変換。
- prefix 長 5 以降の sample description scan（bounded-length tail-window 系の
  frontier は prefix 長 0..=64 union で、len 65 以降は §0 の RSS 実測により未証明）。
- 任意長 Vec/dynamic entry count/動的 Vec 表現上の scan。
- `first_pcm_declaration` が返す index/entry/layout の同一性（bounded_len_exact 系が所有）。
- `pcm_layout` 分類と `pcm_supported_width`/`pcm_sample_width_value` の単体 semantics
  （mp4-pcm-declaration group が所有）。
- sample table、PCM byte extraction/endian conversion/payload decode semantics、
  mid-sample/mid-frame、secondary soun track observation、integrity precedence。
- parser integration whole-call symbolic proof、compressed codec semantics、
  diagnostics、I/O、allocation、公開 API 全体 no-panic、writer round-trip。
- AVI、WAV conversion/writer、MP4-TABLE-005。

これらは residual NotRun scope として ledger と PR に残す。

## 6. runtime/proptest 接続

既存 MP4/container proptest と deterministic parser oracle test は弱めない。
multi-description/track fallback、unsupported-first-description、empty-valid-stream
pinning 等の C6 track-level semantics は `crates/al-media/tests/mp4.rs` の deterministic
test が既に production `decode_mp4` 経由で観測している。本 proof はその parser 接続を
置き換えず、per-track predicate の bounded exhaustive 層を追加する。lease 外 test
file は変更しない。

## 7. runner と予算

runner に `mp4-pcm-track-inclusion` group を追加し、
`mp4_pcm_track_inclusion_bounded_exact` を漏れなく選択する。既存 env-detect、
WSL mirror、per-harness sequential execution、timeout semantics、elapsed ms、
raw log、`/usr/bin/time -v` max RSS、verdict schema、fail-closed、group/subset 排他、
既定全件挙動は変えない。

`AL_KANI_TIMEOUT_MS=600000` を canonical budget とし、1 proof 10 分以内・ピーク RSS
4 GiB 未満を設計予算とする。実測は canary 30.293 s / 1182380 KiB、post-revert
26.892 s / 1182224 KiB で予算内に十分収まる。timeout/Fail の場合は、solver 設定
だけで帳尻を合わせず、exact decomposition または Required NotRun/Fail の事実を
記録する。legacy timeout proof を含む全件 lane はこの slice の必須検証にしない。

## 8. mutation plan

Able to Fail 証拠として、semantic mutation を 1 つ入れる。採用したのは production
`pcm_supported_width` の zero channels/sample_rate guard を `||` から `&&` へ変える
mutation である。capability gate を first-match 結果へ合成する本 proof の対象を直接
反転させ、channels=0・sample_rate≠0（またはその逆）の layout で oracle と production
の boolean が乖離する。期待は `mp4-pcm-track-inclusion` lane が exit 1 / verdict
`fail` / 対象 harness `VERIFICATION:- FAILED`（`assertion failed: included == oracle`）
になることである。診断的 mutation、runner error、harness compile error、別 proof
だけの失敗は検出証拠にしない。確認後は保存した byte-for-byte copy で復元し、hash が
一致することを確認して post-revert canonical lane を再実行する。

## 9. RF 還元判定

PCM declaration/capability contract と first-match selection は汎用化候補である。
ただし現行契約には AudioLens の partial ingest、`pcm_tracks` metadata、first PCM
declaration、capability observation precedence、pre-normalization PCM contract が
結び付く。本 slice では Ruviform 側ファイルや Issue を変更せず、候補と理由を PR 本文へ
記録する。ruviform#1015 の重複起票はしない。
