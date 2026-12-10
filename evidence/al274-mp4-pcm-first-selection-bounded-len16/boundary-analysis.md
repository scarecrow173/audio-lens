# MP4 PCM first selection bounded-length-16 tail-window proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 C6/parser integration のうち、production `first_pcm_declaration` が所有する sample-description scan の frontier 拡張である。bounded-length-12 tail-window proof（positions 8..=11 symbolic、prefix 長 9..=12）は 1 proof あたり post-revert 208.814 秒・peak RSS 2839156 KiB（約 2.7 GiB）で、固定配列の機械的な len13 拡張は symbolic entry を 5 件へ増やすため 4 GiB 予算を超過する見込みである。本 slice は scan を first-match position と prefix 長で Input Domain 分割し、positions 12..=15 のみを symbolic entry・prefix 長 13..=16 を所有する 1 proof で、既存 bounded-length-8 / bounded-length-12 tail-window proof との union により固定 16 entry 配列の任意 prefix（長さ 0..=16）の frontier を覆う。MP4-PCM-EXTRACT-007 全体、長さ 17 以上の scan、動的 Vec、whole parser symbolic proof の Pass 化ではない。PR では `Refs #274` を使い、Issue を close しない。

base は作業開始時の `origin/main`（PR #408 merge 済み、`f9a4cb1f`）である。既存の len2/len3/bounded-len/bounded-len6/bounded-len8/bounded-len12-tail proof、parser integration oracle、controlled assurance-pack cost matrix を変更で壊さないことを前提とする。

## 1. Property と製品リスク

MP4 の PCM extraction は `soun` track の sample description を declaration order に調べ、最初に PCM layout として認識できる entry を選び、その 1-based description index を sample table へ渡す。bounded-length-12 tail-window proof は固定 12 entry 配列の任意 prefix（長さ 0..=12）を検証したが、scan の出力は first PCM position `p` が決まれば `entries[0..=p]` だけで確定し、`p` より後ろの entry と prefix 長には依存しない。したがって coverage の frontier は「first-match position」と「scan iteration 数」の 2 軸であり、配列全体を symbolic に保つ必要はない。

この slice が所有する Property は次の 1 つである。

1. **MP4-PCM-EXTRACT-007 C6-bounded-length-16 tail-window first PCM selection。** production `first_pcm_declaration` が、固定 16 entry 配列（positions 0..=11 は concrete な非 PCM entry、positions 12..=15 は full symbolic entry）の prefix 長 13..=16 について、declaration order の最初の PCM declaration を index・entry・layout ごと返すこと、prefix 内に PCM declaration がないとき `None` を返すことを、独立 oracle と照合して検査する。prefix 長 0..=12 と first-match position 0..=11 は既存 proof の所有領域であり、union で 0..=16 を覆う（§2）。

`pcm_layout` 自体の全 declaration exactness は既存 `mp4_pcm_declaration_classification_exact`、capability matrix は既存 `mp4_pcm_capability_width_exact`、prefix 長 0..=8 の scan は既存 bounded-length-8 proof、prefix 長 9..=12 の tail window は既存 bounded-length-12 tail-window proof が所有する。本 slice はそれらを置き換えず、first-match position 12..=15 と scan iteration 13..=16 の frontier を追加する。

## 2. Input Domain 分割と coverage union の根拠

本 proof は POLICIES §6.2 の Input Domain 分割である。分割の覆盖根拠は次の通り。

scan の出力は `entries[0..min(len, p+1))` のみの関数である（`p` は first PCM position、`find_map` は short-circuit する）。16 entry 配列・prefix 長 0..=16 の任意入力 `X` の振る舞いは次のいずれかに写像できる。

- len ≤ 8 の入力: scan は positions 0..=len-1（高々 0..=7）だけを読む。既存 bounded-length-8 proof の domain にあり、scan の読む範囲と出力は一致する。positions 8..=15 は slice の外であり出力に影響しない。
- len 9..=12 の入力: 既存 bounded-length-12 tail-window proof の domain にあり、first-match position 8..=11 と no-match を同じ分割規則で覆う。first-match position ≤ 7 の入力は scan が早期に止まるため、同じ先頭 entry 列を持つ短い prefix の witness が bounded-length-8 proof の domain にある。
- len 13..=16 で first PCM position `p <= 11` の入力: scan は `p` で止まるため出力は `entries[0..=p]`（長さ p+1 ≤ 12）だけで確定する。positions 0..=7 がすべて非 PCM なら bounded-length-12 tail-window proof、positions 8..=11 に first match があるなら同 proof の positions 8..=11 symbolic 領域、first-match が 0..=7 にあるなら bounded-length-8 proof の domain に写像でき、いずれも同じ出力を与える。
- len 13..=16 で first PCM position `p ∈ {12..15}` の入力: positions 0..=11 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'` は本 proof の domain にある。positions `< p` は `X` と同じくすべて非 PCM、position `p` の entry は同一、positions `> p` は scan が到達しない。したがって `f(X') = f(X)` であり、oracle の first-match/no-match 条件も prefix 上で一致する。
- PCM declaration を持たない `X`: len ≤ 8 なら len8 proof、len 9..=12 なら len12-tail proof の domain、len 13..=16 なら positions 12..=15 の symbolic entry が非 PCM を取る割り当てが本 proof の domain から到達可能であり、scan が最大 16 iteration を通ることを検査する。len 13..=16 で positions `>= len` にのみ PCM がある入力（scan が len で打ち切られ `None`）も、positions 12..=15 の symbolic 割り当てで本 proof の domain から到達可能である。

したがって、既存 bounded-length-8 proof・bounded-length-12 tail-window proof と本 proof の union は、固定 16 entry 配列の任意 prefix（長さ 0..=16）の全振る舞いを覆う。concrete filler を使うのは coverage を狭めるためではなく、first-match position で分割した入力領域の代表を選ぶためであり、写像後の入力が production scan と独立 oracle の両方で同じ結果を与えることを上記の通り確認できる。

## 3. Kani proof の input domain と harness 数

Kani harness は 1 件、`mp4_first_pcm_selection_bounded_len16_tail_exact` とする。runner group は既存 group を変更せず、新規 `mp4-pcm-first-selection-bounded-len16` とする。測定済み group の member を未測定 extension へ混ぜないためである。

- entries: 固定 16 件の `SoundEntry` 配列。positions 0..=11 は同一の concrete 非 PCM entry（`format` は既知の PCM fourcc に一致しない `b"zzzz"`、`channels`/`bits`/`sample_rate` は 0、`lpcm_flags`/`pcmc` は `None`）。positions 12..=15 は既存 declaration proof と同じ fixed scalar declaration domain の symbolic entry である。`format: [u8; 4]` は全 bit pattern、`channels`/`bits` は full u16、`sample_rate` は full u32、`lpcm_flags` は presence bit + full u32、`pcmc` は presence bit + full u8 flags/sample size の exact reparameterization である。
- len: `13 + usize::from(kani::any::<u8>() % 4)` による exact reparameterization で 13..=16 の全 prefix 長を覆う。input narrowing `kani::assume` は置かない。len ≤ 12 の入力は scan が positions 0..=11 に限られ、first-match position 0..=11 / no-match の全振る舞いが既存 proof（len8・len12-tail）の domain に写像できるため、本 proof は len 13..=16 を所有する。3 proof の union が prefix 長 0..=16 の全域である。len12-tail と同じく、memory/solver cost が scan iteration 数 × symbolic len case 数の loop state merging と dead unroll に支配される実測に基づき、len case を 4 へ絞り、concrete filler で symbolic entry 数を 4 に抑える設計とする。coverage union は oracle・契約を弱めない入力域の分割で維持する。
- proof は production `first_pcm_declaration(&entries[..len])` を直接呼ぶ。`entries[len..16]` は slice の外にあり、選択・assertion の対象にならない。
- fmt/alloc/IO stub、proof-only production 置換、`cfg(kani)` による実装置換は使わない。unwinding assertions は有効のままとし、無効化しない。unwind は scan（高々 16 iteration）・独立 oracle の prefix 照合 loop（高々 16 iteration）・fixed 4-byte fourcc 比較を覆う structural bound とし、`#[kani::unwind(19)]` とする（len12-tail の実 iteration 上限 +3 と同じ余裕則）。bound 不足は unwinding assertion FAILURE として検出される。

独立 oracle は既存 declaration proof の specification-level `expected_pcm_layout` を使う。production `pcm_layout` の分類写像を oracle へ再帰的に呼んで自己証明しない。concrete filler についても同じ oracle を全 16 position に適用し、filler が実際に非 PCM であることを proof 内で確認する（`Some` を返せば oracle assertion が失敗する）。selection の契約は match で場合分けせず、位置に関する条件として記述する。

- `actual` が `Some((index, entry, layout))` のとき: `index < len`、`layout` が `expected_pcm_layout(&entries[index])` の `Some` 値と一致、`entry` が `entries[index]` と全 field 一致、かつ `0 <= j < index` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（first-match/stop rule）。
- `actual` が `None` のとき: `0 <= j < len` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（no-match exact complement）。
- 長さ 0 の prefix は空 slice であり、`None` と全称条件の空真で覆う（本 proof の len domain は 13..=16 のため到達しないが、oracle 条件は同じ形を保つ）。

## 4. production への接続条件

1. harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回しない。oracle の first-match 条件は「最初の `Some` 位置」という仕様記述であり、production の `find_map` を再実装するものではない。
2. production `pcm_tracks` と extraction selection は同じ `first_pcm_declaration` を共有する現行構造を維持する。公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
3. 本 slice では新規 parser integration oracle を追加しない。既存 len2/len3 parser oracle は固定長の実 `decode_mp4` 接続を所有し、本 proof の接続条件はそれらを弱めない。長さ 17 以降の parser oracle は別 slice の対象である。
4. production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
5. bounded-length-16 tail proof は declaration scan の有限 bound（prefix 長 0..=16、first-match position 12..=15）であり、stsd parser の byte walking、動的 Vec、entry count の任意長性（長さ 17 以上を含む）、sample table/payload extraction の任意長接続を証明しない。

## 5. runner、registry、cost matrix

canonical command は次とする。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len16 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len16/kani-post-revert mise run test-formal-kani
```

設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。Timeout/OOM は Pass にしない。cost 予測は len12-tail の実測モデル（memory/solver cost は symbolic entry 数ではなく scan iteration 数 × symbolic len case 数の loop state merging と dead unroll に支配される）に基づく。len12-tail は scan 高々 12 iteration × len case 4 で post-revert 208.814 秒・peak RSS 2839156 KiB、本 proof は scan 高々 16 iteration × len case 4 で len8 proof（8 iteration × 9 case、peak RSS 3028448 KiB）と同程度の cost 見込みであり、4 GiB 予算内に収まる可能性が高い。実測で予算超過または timeout となった場合は、oracle・契約を弱めず len 範囲または unwind の再分割で対応し、実際の RSS/verdict/時刻を budget 証拠として記録する。window 幅の再分割（positions 12..=15 の 4 symbolic entry の削減）は予算超過時の選択肢とする。

新規 harness は現行 registry にも controlled assurance-pack measurement にも含まれない。したがって現行 controlled pack の wall time へ選択 lane の cost を合算・補間しない。coverage matrix は測定済み member と、今回の未測定 extension を区別する。extension の controlled pack verdict は `NotRun`、selective group だけ実測 cost を記録する。

## 6. mutation plan

primary mutation は production `first_pcm_declaration` の scan を先頭 12 entry へ制限する変更（`sound.iter()` を `sound.iter().take(12)` にする）とする。prefix 長 0..=12 を覆う既存 proof（bounded-length-8 は positions 0..=7、bounded-length-12 tail-window は positions 8..=11 のみを scan する）では、scan 対象が positions 0..=11 に限られるため `.take(12)` は検出できない。本 proof では、len 13..=16 の prefix で positions 12..=15 のいずれかが唯一の PCM declaration の領域が `VERIFICATION:- FAILED` になることを期待する。具体的には `entries[12]` のみが PCM declaration である len 13..=16 の counterexample で、full scan は `Some((12, ..))` を返すのに対し mutated scan は positions 0..=11 に PCM がなく `None` を返し、no-match exact complement の `expected[j].is_none()` が破れる。期待は `mp4-pcm-first-selection-bounded-len16` lane exit 1、verdict `fail`、対象 harness の `VERIFICATION:- FAILED` である。diagnostic-only mutation、runner error、harness compile error、別 proof だけの失敗は検出証拠にしない。

確認後は保存した byte-for-byte copy で完全 revert し、`cmp` と SHA-256 を記録して post-revert canonical lane を再実行する。post-revert evidence を canonical evidence とする。

## 7. 未証明領域

この slice で証明しない residual NotRun scope は次である。

- MP4-PCM-EXTRACT-007 Property 全体の Pass。
- 長さ 17 以上の sample description scan、真の任意長 Vec、動的 entry count の無制限一般化、動的 `Vec<SoundEntry>` 表現上の scan、whole parser symbolic proof。
- C1/C2/C5 の arbitrary-length production connection、caller-loop composition、sample table/payload extraction の任意長接続、multi-chunk table、任意長/大容量 stream。
- parser byte walking、stsd parser completeness、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic。
- f32 NaN sign/payload/quiet bit exactness（Accepted residual、NaN 分類は維持）。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign、Issue close。

なお、本 slice の Input Domain 分割は frontier 拡張経路を示すが、cost は symbolic entry 数ではなく scan iteration 数 × len case 数に支配されることが実測で判明している。window を positions 16..=19・len 17..=20 へ延伸する場合、iteration 20 × len case 4 は len8 proof（iteration 8 × len case 9）を超える見込みであり、4 GiB 予算内に収まるかは実測が必要である。len 17 以降の延伸と、任意長そのもの（独立 SMT モデルや production seam 接続）は別 slice の対象である。

## 8. RF還元判定

first PCM selection は AudioLens の partial ingest と MP4 declaration 契約に結び付く。本 slice では Ruviform 側へ還元すべき新規の汎用契約を確定していない。Ruviform 側ファイルや Issue は変更・起票しない。候補が後続で確定した場合は既存 Issue との重複を確認して分離する。
