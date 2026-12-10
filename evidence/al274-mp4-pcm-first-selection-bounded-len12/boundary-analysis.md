# MP4 PCM first selection bounded-length-12 tail-window proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 C6/parser integration のうち、production `first_pcm_declaration` が所有する sample-description scan の frontier 拡張である。bounded-length-8 proof（prefix 長 0..=8）は 1 proof あたり 410.693 s / peak RSS 約 2.9 GiB で、fixed-array の機械的な len9 拡張は 4 GiB 予算を超過する見込みと報告された。本 slice は scan を first-match position と prefix 長で Input Domain 分割し、positions 8..=11 のみを symbolic entry・prefix 長 9..=12 を所有する 1 proof で、既存 bounded-length-8 proof との union により prefix 長 0..=12 の frontier を覆う。MP4-PCM-EXTRACT-007 全体、長さ 13 以上の scan、動的 Vec、whole parser symbolic proof の Pass 化ではない。PR では `Refs #274` を使い、Issue を close しない。

base は作業開始時の `origin/main`（PR #407 merge 済み、`7453e9c0`）である。既存の len2/len3/bounded-len/bounded-len6/bounded-len8 proof、parser integration oracle、controlled assurance-pack cost matrix を変更で壊さないことを前提とする。

## 1. Property と製品リスク

MP4 の PCM extraction は `soun` track の sample description を declaration order に調べ、最初に PCM layout として認識できる entry を選び、その 1-based description index を sample table へ渡す。bounded-length-8 proof は固定 8 entry 配列の任意 prefix（長さ 0..=8）を検証したが、scan の出力は first PCM position `p` が決まれば `entries[0..=p]` だけで確定し、`p` より後ろの entry と prefix 長には依存しない。したがって coverage の frontier は「first-match position」と「scan iteration 数」の 2 軸であり、配列全体を symbolic に保つ必要はない。

この slice が所有する Property は次の 1 つである。

1. **MP4-PCM-EXTRACT-007 C6-bounded-length-12 tail-window first PCM selection。** production `first_pcm_declaration` が、固定 12 entry 配列（positions 0..=7 は concrete な非 PCM entry、positions 8..=11 は full symbolic entry）の prefix 長 9..=12 について、declaration order の最初の PCM declaration を index・entry・layout ごと返すこと、prefix 内に PCM declaration がないとき `None` を返すことを、独立 oracle と照合して検査する。prefix 長 0..=8 は既存 bounded-length-8 proof の所有領域であり、union で 0..=12 を覆う（§2）。

`pcm_layout` 自体の全 declaration exactness は既存 `mp4_pcm_declaration_classification_exact`、capability matrix は既存 `mp4_pcm_capability_width_exact`、prefix 長 0..=8 の scan は既存 bounded-len8 proof が所有する。本 slice はそれらを置き換えず、first-match position 8..=11 と scan iteration 9..=12 の frontier を追加する。

## 2. Input Domain 分割と coverage union の根拠

本 proof は POLICIES §6.2 の Input Domain 分割である。分割の覆盖根拠は次の通り。

scan の出力は `entries[0..min(len, p+1))` のみの関数である（`p` は first PCM position、`find_map` は short-circuit する）。12 entry 配列・prefix 長 0..=12 の任意入力 `X` の振る舞いは次のいずれかに写像できる。

- len ≤ 8 の入力: scan は positions 0..=len-1（高々 0..=7）だけを読む。同じ先頭 entry 列を持つ長さ len の入力は既存 bounded-length-8 proof の domain にあり、scan の読む範囲と出力は一致する。positions 8..=11 は slice の外であり出力に影響しない。
- len 9..=12 で first PCM position `p <= 7` の入力: scan は `p` で止まるため出力は `entries[0..=p]` だけで確定し、同じ先頭 8 entry を持つ len = 8 の入力が既存 bounded-length-8 proof の domain で同じ出力を与える。
- len 9..=12 で first PCM position `p ∈ {8..11}` の入力: positions 0..=7 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'` は本 proof の domain にある。positions `< p` は `X` と同じくすべて非 PCM、position `p` の entry は同一、positions `> p` は scan が到達しない。したがって `f(X') = f(X)` であり、oracle の first-match/no-match 条件も prefix 上で一致する。
- PCM declaration を持たない `X`: len ≤ 8 なら len8 proof の domain、len 9..=12 なら positions 8..=11 の symbolic entry が非 PCM を取る割り当てが本 proof の domain から到達可能であり、scan が最大 12 iteration を通ることを検査する。len 9..=12 で positions `>= len` にのみ PCM がある入力（scan が len で打ち切られ `None`）も、positions 8..=11 の symbolic 割り当てで本 proof の domain から到達可能である。

したがって、既存 bounded-length-8 proof と本 proof の union は、固定 12 entry 配列の任意 prefix（長さ 0..=12）の全振る舞いを覆う。concrete filler を使うのは coverage を狭めるためではなく、first-match position で分割した入力領域の代表を選ぶためであり、写像後の入力が production scan と独立 oracle の両方で同じ結果を与えることを上記の通り確認できる。

## 3. Kani proof の input domain と harness 数

Kani harness は 1 件、`mp4_first_pcm_selection_bounded_len12_tail_exact` とする。runner group は既存 group を変更せず、新規 `mp4-pcm-first-selection-bounded-len12` とする。測定済み group の member を未測定 extension へ混ぜないためである。

- entries: 固定 12 件の `SoundEntry` 配列。positions 0..=7 は同一の concrete 非 PCM entry（`format` は既知の PCM fourcc に一致しない `b"zzzz"`、`channels`/`bits`/`sample_rate` は 0、`lpcm_flags`/`pcmc` は `None`）。positions 8..=11 は既存 declaration proof と同じ fixed scalar declaration domain の symbolic entry である。`format: [u8; 4]` は全 bit pattern、`channels`/`bits` は full u16、`sample_rate` は full u32、`lpcm_flags` は presence bit + full u32、`pcmc` は presence bit + full u8 flags/sample size の exact reparameterization である。
- len: `9 + usize::from(kani::any::<u8>() % 4)` による exact reparameterization で 9..=12 の全 prefix 長を覆う。input narrowing `kani::assume` は置かない。len ≤ 8 の入力は scan が positions 0..=7 に限られ、first-match position 0..=7 / no-match の全振る舞いが既存 bounded-length-8 proof（all-symbolic entry、本 proof の concrete filler より強い入力域）に写像できるため、本 proof は len 9..=12 を所有する。両者の union が prefix 長 0..=12 の全域である。当初は `% 13` で len 0..=12 を 1 proof に入れる設計だったが、実測で memory cost が iteration 数 × len case 数の loop state merging に支配される（symbolic entry 数ではない）と判明し、len case を 13 から 4 へ絞る再分割へ修正した（§5 の cost 記録を参照）。coverage union は len8 proof との分担で不変である。
- proof は production `first_pcm_declaration(&entries[..len])` を直接呼ぶ。`entries[len..12]` は slice の外にあり、選択・assertion の対象にならない。
- fmt/alloc/IO stub、proof-only production 置換、`cfg(kani)` による実装置換は使わない。unwinding assertions は有効のままとし、無効化しない。unwind は scan（高々 12 iteration）・独立 oracle の prefix 照合 loop（高々 12 iteration）・fixed 4-byte fourcc 比較を覆う structural bound とし、`#[kani::unwind(15)]` とする。既存 bounded proof は `2 * len_max + 2` の規則で slack を取っていたが、dead unroll が symex step と memory を増やすことが実測で判明したため、本 proof は loop の実 iteration 上限（12 + exit 判定）に近い bound へ絞った。unwinding assertion は有効のままであり、bound 不足は assertion FAILURE として検出される。

独立 oracle は既存 declaration proof の specification-level `expected_pcm_layout` を使う。production `pcm_layout` の分類写像を oracle へ再帰的に呼んで自己証明しない。concrete filler についても同じ oracle を全 12 position に適用し、filler が実際に非 PCM であることを proof 内で確認する（`Some` を返せば oracle assertion が失敗する）。selection の契約は match で場合分けせず、位置に関する条件として記述する。

- `actual` が `Some((index, entry, layout))` のとき: `index < len`、`layout` が `expected_pcm_layout(&entries[index])` の `Some` 値と一致、`entry` が `entries[index]` と全 field 一致、かつ `0 <= j < index` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（first-match/stop rule）。
- `actual` が `None` のとき: `0 <= j < len` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（no-match exact complement）。
- 長さ 0 の prefix は空 slice であり、`None` と全称条件の空真で覆う。

## 4. production への接続条件

1. harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回しない。oracle の first-match 条件は「最初の `Some` 位置」という仕様記述であり、production の `find_map` を再実装するものではない。
2. production `pcm_tracks` と extraction selection は同じ `first_pcm_declaration` を共有する現行構造を維持する。公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
3. 本 slice では新規 parser integration oracle を追加しない。既存 len2/len3 parser oracle は固定長の実 `decode_mp4` 接続を所有し、本 proof の接続条件はそれらを弱めない。長さ 9 以降の parser oracle は別 slice の対象である。
4. production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
5. bounded-length-12 tail proof は declaration scan の有限 bound（prefix 長 0..=12、first-match position 8..=11）であり、stsd parser の byte walking、動的 Vec、entry count の任意長性（長さ 13 以上を含む）、sample table/payload extraction の任意長接続を証明しない。

## 5. runner、registry、cost matrix

canonical command は次とする。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len12 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len12/kani-post-revert mise run test-formal-kani
```

設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。Timeout/OOM は Pass にしない。cost 予測は実装中に修正した。当初は symbolic entry 数（4 件）が支配すると予測し len 0..=12 / unwind 26 で実装したが、diagnostic lane（timeout 1500 秒の計測用 run）で peak RSS 4,509,728 KiB（約 4.3 GiB）と 4 GiB 予算超過、先行する timeout 600 秒 lane では solver 途中で kill された。len6/len8/len12-tail の log 比較（VCC 数 3910→4976→7076、symex steps 117737→154965→204991）から、memory/solver cost は symbolic entry 数ではなく scan iteration 数 × symbolic len case 数の loop state merging と dead unroll に支配されると分類した。そこで oracle・契約を弱めず入力域の再分割だけで cost を下げるため、len を 9..=12（4 case、`% 4` は power-of-2 で cheap）へ絞り、len ≤ 8 を len8 proof の分担領域とし、unwind を 15 へ絞る設計へ修正した。修正後の pre-mutation lane は 292.509 s / peak RSS 2,841,108 KiB（約 2.7 GiB、len8 の 2.9 GiB 以下）で Pass し、予算内に収まった。window 幅の再分割（positions 8..=11 の 4 symbolic entry の削減）は不要だった。

新規 harness は PR #396 の controlled assurance-pack measurement（当時 106 member）にも現行 registry にも含まれない。したがって現行 controlled pack の wall time へ選択 lane の cost を合算・補間しない。coverage matrix は測定済み member と、今回の未測定 extension を区別する。extension の controlled pack verdict は `NotRun`、selective group だけ実測 cost を記録する。

## 6. mutation plan

primary mutation は production `first_pcm_declaration` の scan を先頭 8 entry へ制限する変更（`sound.iter()` を `sound.iter().take(8)` にする）とする。prefix 長 0..=8 を覆う bounded-length-8 proof では、scan 対象が positions 0..=7 に限られるため `.take(8)` は検出できない。本 proof では、len 9..=12 の prefix で positions 8..=11 のいずれかが唯一の PCM declaration の領域が `VERIFICATION:- FAILED` になることを期待する。具体的には `entries[8]` のみが PCM declaration である len 9..=12 の counterexample で、full scan は `Some((8, ..))` を返すのに対し mutated scan は positions 0..=7 に PCM がなく `None` を返し、no-match exact complement の `expected[j].is_none()` が破れる。期待は `mp4-pcm-first-selection-bounded-len12` lane exit 1、verdict `fail`、対象 harness の `VERIFICATION:- FAILED` である。diagnostic-only mutation、runner error、harness compile error、別 proof だけの失敗は検出証拠にしない。当初 plan では `.take(10)` だったが、frontier 全域（positions 8..=11）を検出対象に含む `.take(8)` の方が detection 領域が広く、len8 proof が検出できない条件は同じため `.take(8)` を採用した。

確認後は保存した byte-for-byte copy で完全 revert し、`cmp` と SHA-256 を記録して post-revert canonical lane を再実行する。post-revert evidence を canonical evidence とする。

## 7. 未証明領域

この slice で証明しない residual NotRun scope は次である。

- MP4-PCM-EXTRACT-007 Property 全体の Pass。
- 長さ 13 以上の sample description scan、真の任意長 Vec、動的 entry count の無制限一般化、動的 `Vec<SoundEntry>` 表現上の scan、whole parser symbolic proof。
- C1/C2/C5 の arbitrary-length production connection、caller-loop composition、sample table/payload extraction の任意長接続、multi-chunk table、任意長/大容量 stream。
- parser byte walking、stsd parser completeness、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic。
- f32 NaN sign/payload/quiet bit exactness（Accepted residual、NaN 分類は維持）。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign、Issue close。

なお、本 slice の Input Domain 分割は frontier 拡張経路を示すが、cost は symbolic entry 数ではなく scan iteration 数 × len case 数に支配されることが実測で判明した。window を positions 12..=15・len 13..=16 へ延伸する場合、iteration 16 × len case 4 は len8 proof（iteration 8 × len case 9）と同程度の見込みで、4 GiB 予算内に収まる可能性はある。ただし dead unroll を抑える unwind 調整と len case の分割を前提とし、len 0..=16 以降の延伸と、任意長そのもの（独立 SMT モデルや production seam 接続）は別 slice の対象である。

## 8. RF還元判定

first PCM selection は AudioLens の partial ingest と MP4 declaration 契約に結び付く。本 slice では Ruviform 側へ還元すべき新規の汎用契約を確定していない。Ruviform 側ファイルや Issue は変更・起票しない。候補が後続で確定した場合は既存 Issue との重複を確認して分離する。
