# MP4 PCM first selection bounded-length-20 tail-window proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 C6/parser integration のうち、production `first_pcm_declaration` が所有する sample-description scan の frontier 拡張である。bounded-length-16 tail-window proof（positions 12..=15 symbolic、prefix 長 13..=16、post-revert 246.519 秒・peak RSS 3944700 KiB）は 1 proof あたり 4 GiB 予算の約 94% を消費しており、固定配列の機械的な len17 拡張（positions 16..=19 symbolic・prefix 長 17..=20・len case 4）は scan 高々 20 iteration × len case 4 で 4 GiB 予算を超過する見込みである。本 slice は scan を first-match position と prefix 長で Input Domain 分割し、len domain を 3 proof へ再分割する。`mp4_first_pcm_selection_bounded_len18_tail_exact` は固定 18 entry 配列（positions 0..=15 concrete 非 PCM filler、positions 16..=17 symbolic）で prefix 長 17..=18 を、`mp4_first_pcm_selection_bounded_len19_tail_exact` は固定 19 entry 配列（positions 0..=17 concrete 非 PCM filler、position 18 symbolic）で prefix 長 19 を、`mp4_first_pcm_selection_bounded_len20_tail_exact` は固定 20 entry 配列（positions 0..=18 concrete 非 PCM filler、position 19 symbolic）で prefix 長 20 を所有する。既存 bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window proof との union により固定 20 entry 配列の任意 prefix（長さ 0..=20）の frontier を覆う。MP4-PCM-EXTRACT-007 全体、長さ 21 以上の scan、動的 Vec、whole parser symbolic proof の Pass 化ではない。PR では `Refs #274` を使い、Issue を close しない。

base は作業開始時の `origin/main`（PR #410 merge 済み、`69ead2ea`）である。既存の len2/len3/bounded-len/bounded-len6/bounded-len8/bounded-len12-tail/bounded-len16-tail proof、parser integration oracle、controlled assurance-pack cost matrix を変更で壊さないことを前提とする。

設計上の経緯として、初回は len18（len 17..=18 × positions 16..=17 symbolic）と len19..=20 統合 1 proof（len 19..=20 × positions 18..=19 symbolic、`19 + u8 % 2`）の 2 proof 構成を試行した。len18 は post-revert 相当 lane で 199.658 秒・peak RSS 3598288 KiB で Pass したが、統合 len20 proof は検証自体は SUCCESSFUL（187.679 秒）であったものの peak RSS 4436856 KiB で 4 GiB 予算（4194304 KiB）を超過した。budget 超過を Pass にしない契約に従い、len19..=20 を singleton len × symbolic position 1 の 2 proof（len19: len 19 × position 18、len20: len 20 × position 19）へ再分割した。超過した初回 lane の生ログと verdict は `kani-canonical/` に budget 判断の証拠として保存する。

## 1. Property と製品リスク

MP4 の PCM extraction は `soun` track の sample description を declaration order に調べ、最初に PCM layout として認識できる entry を選び、その 1-based description index を sample table へ渡す。bounded-length-16 tail-window proof は固定 16 entry 配列の任意 prefix（長さ 0..=16）を検証したが、scan の出力は first PCM position `p` が決まれば `entries[0..=p]` だけで確定し、`p` より後ろの entry と prefix 長には依存しない。したがって coverage の frontier は「first-match position」と「scan iteration 数」の 2 軸であり、配列全体を symbolic に保つ必要はない。

この slice が所有する Property は次の 1 つである。

1. **MP4-PCM-EXTRACT-007 C6-bounded-length-20 tail-window first PCM selection。** production `first_pcm_declaration` が、(a) 固定 18 entry 配列（positions 0..=15 は concrete な非 PCM entry、positions 16..=17 は full symbolic entry）の prefix 長 17..=18、(b) 固定 19 entry 配列（positions 0..=17 は concrete な非 PCM entry、position 18 は full symbolic entry）の prefix 長 19、および (c) 固定 20 entry 配列（positions 0..=18 は concrete な非 PCM entry、position 19 は full symbolic entry）の prefix 長 20 について、declaration order の最初の PCM declaration を index・entry・layout ごと返すこと、prefix 内に PCM declaration がないとき `None` を返すことを、独立 oracle と照合して検査する。prefix 長 0..=16 と first-match position 0..=15 は既存 proof の所有領域であり、union で prefix 長 0..=20 を覆う（§2）。

`pcm_layout` 自体の全 declaration exactness は既存 `mp4_pcm_declaration_classification_exact`、capability matrix は既存 `mp4_pcm_capability_width_exact`、prefix 長 0..=8 の scan は既存 bounded-length-8 proof、prefix 長 9..=12 の tail window は既存 bounded-length-12 tail-window proof、prefix 長 13..=16 の tail window は既存 bounded-length-16 tail-window proof が所有する。本 slice はそれらを置き換えず、first-match position 16..=19 と scan iteration 17..=20 の frontier を追加する。

## 2. Input Domain 分割と coverage union の根拠

本 slice は POLICIES §6.2 の Input Domain 分割である。len16-tail の実測（post-revert 246.519 s / peak RSS 3944700 KiB、scan 高々 16 iteration × len case 4 × symbolic entry 4）に対し、len17..=20 を 1 proof（scan 高々 20 iteration × len case 4 × symbolic entry 4）で行うと iteration × len case が 64→80 へ増え、4 GiB 予算超過が見込まれる。実際に len19..=20 統合 1 proof（len case 2 × symbolic entry 2、scan 高々 20 iteration、unwind 23）は SUCCESSFUL であったが peak RSS 4436856 KiB と予算超過が実測された。そこで len domain を 17..=18（len case 2 × symbolic entry 2）、19（singleton len × symbolic entry 1）、20（singleton len × symbolic entry 1）の 3 proof へ分割し、各 proof の symbolic entry をその len domain が実際に scan し得る tail window（16..=17 / 18 / 19）へ限定する。

scan の出力は `entries[0..min(len, p+1))` のみの関数である（`p` は first PCM position、`find_map` は short-circuit する）。20 entry 配列・prefix 長 0..=20 の任意入力 `X` の振る舞いは次のいずれかに写像できる。

- len ≤ 8 の入力: 既存 bounded-length-8 proof の domain（scan が読む範囲と出力が一致）。
- len 9..=12 の入力: 既存 bounded-length-12 tail-window proof の domain。
- len 13..=16 の入力: 既存 bounded-length-16 tail-window proof の domain。
- len 17..=18 で first PCM position `p <= 15` の入力: scan は `p` で止まるため出力は `entries[0..=p]`（長さ p+1 ≤ 16）だけで確定する。positions 0..=11 がすべて非 PCM なら bounded-length-16 tail-window proof、positions 12..=15 に first match があるなら同 proof の positions 12..=15 symbolic 領域、first-match が 0..=11 にあるなら bounded-length-12 tail-window / bounded-length-8 proof の domain に写像でき、いずれも同じ出力を与える。
- len 17..=18 で first PCM position `p ∈ {16,17}` の入力: positions 0..=15 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（18 entry 配列、positions 16..=17 は `X` の実 entry、len' = `X` の len）は len18-tail proof の domain にある。positions `< p` は `X` と同じくすべて非 PCM、position `p` の entry は同一、positions `> p` は scan が到達しない。したがって `f(X') = f(X)` であり、oracle の first-match/no-match 条件も prefix 上で一致する。len=17 の入力は scan が positions 0..=16 に限られるため first-match position は 16 のみ到達可能であり、len=18 は 16..=17 を覆う。
- len 19 の入力で first PCM position `p <= 17` の入力: `p <= 15` なら len16-tail proof、`p ∈ {16,17}` なら len18-tail proof（len'=17..=18 で `p` より大きく、scan が `p` で止まるため出力一致）へ写像できる。
- len 19 の入力で first PCM position `p = 18` の入力: positions 0..=17 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（19 entry 配列、position 18 は `X` の実 entry、len' = 19）は len19-tail proof の domain にある。
- len 20 の入力で first PCM position `p <= 17` の入力: len16-tail / len18-tail proof へ写像できる（len18-tail は len'=17..=18 で `p` を覆う）。
- len 20 の入力で first PCM position `p = 18` の入力: scan は position 18 で止まり position 19 を読まないため、出力は len 19 の同一 entry 列の witness と一致する。positions 0..=17 はすべて非 PCM、position 18 は PCM であり、これは len19-tail proof の domain（position 18 symbolic）に写像できる。
- len 20 の入力で first PCM position `p = 19` の入力: positions 0..=18 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（20 entry 配列、position 19 は `X` の実 entry、len' = 20）は len20-tail proof の domain にある。len=20 の入力は scan が positions 0..=19 に限られるため first-match position は 19 のみ到達可能である（position 18 の first-match は上記の通り len19 witness へ写像）。
- PCM declaration を持たない `X`: len ≤ 8 なら len8 proof、len 9..=12 なら len12-tail proof、len 13..=16 なら len16-tail proof、len 17..=18 なら positions 16..=17 の symbolic entry が非 PCM を取る割り当てが len18-tail proof の domain から到達可能、len 19 なら position 18 の symbolic entry が非 PCM を取る割り当てが len19-tail proof の domain から到達可能、len 20 なら position 19 の symbolic entry が非 PCM を取る割り当てが len20-tail proof の domain から到達可能（len19/len20 proof の concrete filler はすべて非 PCM なので no-match 割り当ては到達可能）である。

したがって、既存 bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window proof と本 slice の 3 proof の union は、固定 20 entry 配列の任意 prefix（長さ 0..=20）の全振る舞いを覆う。concrete filler を使うのは coverage を狭めるためではなく、first-match position で分割した入力領域の代表を選ぶためであり、写像後の入力が production scan と独立 oracle の両方で同じ結果を与えることを上記の通り確認できる。

## 3. Kani proof の input domain と harness 数

Kani harness は 3 件、`mp4_first_pcm_selection_bounded_len18_tail_exact`、`mp4_first_pcm_selection_bounded_len19_tail_exact`、`mp4_first_pcm_selection_bounded_len20_tail_exact` とする。runner group は既存 group を変更せず、新規 `mp4-pcm-first-selection-bounded-len18`、`mp4-pcm-first-selection-bounded-len19`、`mp4-pcm-first-selection-bounded-len20` とする。測定済み group の member を未測定 extension へ混ぜないためである。

- len18-tail entries: 固定 18 件の `SoundEntry` 配列。positions 0..=15 は同一の concrete 非 PCM entry（`format` は既知の PCM fourcc に一致しない `b"zzzz"`、`channels`/`bits`/`sample_rate` は 0、`lpcm_flags`/`pcmc` は `None`）。positions 16..=17 は既存 declaration proof と同じ fixed scalar declaration domain の symbolic entry である。`format: [u8; 4]` は全 bit pattern、`channels`/`bits` は full u16、`sample_rate` は full u32、`lpcm_flags` は presence bit + full u32、`pcmc` は presence bit + full u8 flags/sample size の exact reparameterization である。
- len18-tail len: `17 + usize::from(kani::any::<u8>() % 2)` による exact reparameterization で 17..=18 の全 prefix 長を覆う。input narrowing `kani::assume` は置かない。len ≤ 16 の入力は scan が positions 0..=15 に限られ、first-match position 0..=15 / no-match の全振る舞いが既存 proof（len8・len12-tail・len16-tail）の domain に写像できるため、本 proof は len 17..=18 を所有する。coverage union は oracle・契約を弱めない入力域の分割で維持する。
- len18-tail proof は production `first_pcm_declaration(&entries[..len])` を直接呼ぶ。`entries[len..18]` は slice の外にあり、選択・assertion の対象にならない。
- len19-tail entries: 固定 19 件の `SoundEntry` 配列。positions 0..=17 は同一の concrete 非 PCM entry、position 18 は symbolic entry である。
- len19-tail len: `19` の singleton exact domain（prefix 長 19 のみ）。len ≤ 18 の入力は scan が positions 0..=17 に限られ、first-match position 0..=17 / no-match の全振る舞いが既存 proof（len8・len12-tail・len16-tail・len18-tail）の domain に写像できるため、本 proof は len 19 を所有する。len 20 で first-match position 18 の入力は scan が position 18 で止まるため本 proof の witness と同じ出力を与える（§2）。
- len20-tail entries: 固定 20 件の `SoundEntry` 配列。positions 0..=18 は同一の concrete 非 PCM entry、position 19 は symbolic entry である。
- len20-tail len: `20` の singleton exact domain（prefix 長 20 のみ）。len ≤ 19 の入力は既存 proof が所有し、len 20 で first-match position 18 の入力は scan が position 18 で止まるため len19-tail proof の witness へ写像できる（§2）。本 proof は len 20 かつ first-match position 19 / no-match を所有する。
- 3 proof とも fmt/alloc/IO stub、proof-only production 置換、`cfg(kani)` による実装置換は使わない。unwinding assertions は有効のままとし、無効化しない。unwind は scan（高々 18 / 19 / 20 iteration）・独立 oracle の prefix 照合 loop（高々 18 / 19 / 20 iteration）・fixed 4-byte fourcc 比較を覆う structural bound とし、len18-tail は `#[kani::unwind(21)]`、len19-tail は `#[kani::unwind(22)]`、len20-tail は `#[kani::unwind(23)]` とする（tail-window 系の実 iteration 上限 +3 余裕則を踏襲）。bound 不足は unwinding assertion FAILURE として検出される。

独立 oracle は既存 declaration proof の specification-level `expected_pcm_layout` を使う。production `pcm_layout` の分類写像を oracle へ再帰的に呼んで自己証明しない。concrete filler についても同じ oracle を全 position に適用し、filler が実際に非 PCM であることを proof 内で確認する（`Some` を返せば oracle assertion が失敗する）。selection の契約は match で場合分けせず、位置に関する条件として記述する。

- `actual` が `Some((index, entry, layout))` のとき: `index < len`、`layout` が `expected_pcm_layout(&entries[index])` の `Some` 値と一致、`entry` が `entries[index]` と全 field 一致、かつ `0 <= j < index` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（first-match/stop rule）。
- `actual` が `None` のとき: `0 <= j < len` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（no-match exact complement）。

## 4. production への接続条件

1. 全 harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回しない。oracle の first-match 条件は「最初の `Some` 位置」という仕様記述であり、production の `find_map` を再実装するものではない。
2. production `pcm_tracks` と extraction selection は同じ `first_pcm_declaration` を共有する現行構造を維持する。公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
3. 本 slice では新規 parser integration oracle を追加しない。既存 len2/len3 parser oracle は固定長の実 `decode_mp4` 接続を所有し、本 proof の接続条件はそれらを弱めない。長さ 21 以降の parser oracle は別 slice の対象である。
4. production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
5. 本 slice の bounded-length-20 tail proof 群は declaration scan の有限 bound（prefix 長 0..=20、first-match position 16..=19）であり、stsd parser の byte walking、動的 Vec、entry count の任意長性（長さ 21 以上を含む）、sample table/payload extraction の任意長接続を証明しない。

## 5. runner、registry、cost matrix

canonical command は次とする（3 group を個別に実行する）。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len18 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len20/kani-post-revert-len18 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len19 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len20/kani-post-revert-len19 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len20 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len20/kani-post-revert-len20 mise run test-formal-kani
```

設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。Timeout/OOM は Pass にしない。cost 予測は len16-tail の実測モデル（memory/solver cost は scan iteration 数 × symbolic len case 数の loop state merging と dead unroll に支配される）に基づく。len16-tail は scan 高々 16 iteration × len case 4 で post-revert 246.519 秒・peak RSS 3944700 KiB（約 3.76 GiB）。len18..=20 統合 1 proof（len case 2 × symbolic entry 2、scan 高々 20 iteration、unwind 23）の初回試行は SUCCESSFUL であったが peak RSS 4436856 KiB で予算超過が実測されたため、len19/len20 を singleton len × symbolic entry 1 へ再分割した。本 slice の len18-tail は scan 高々 18 iteration × len case 2 × symbolic entry 2、len19-tail は scan 高々 19 iteration × len case 1 × symbolic entry 1、len20-tail は scan 高々 20 iteration × len case 1 × symbolic entry 1 であり、4 GiB 予算内に収まる設計とする。実測で予算超過または timeout となった場合は、oracle・契約を弱めず len 範囲・symbolic positions・unwind の再分割で対応し、実際の RSS/verdict/時刻を budget 証拠として記録する。

新規 harness は現行 registry にも controlled assurance-pack measurement にも含まれない。したがって現行 controlled pack の wall time へ選択 lane の cost を合算・補間しない。coverage matrix は測定済み member と、今回の未測定 extension を区別する。extension の controlled pack verdict は `NotRun`、selective group だけ実測 cost を記録する。

## 6. mutation plan

primary mutation は production `first_pcm_declaration` の scan を先頭 16 entry へ制限する変更（`sound.iter()` を `sound.iter().take(16)` にする）とする。prefix 長 0..=16 を覆う既存 proof（bounded-length-8 は positions 0..=7、bounded-length-12 tail-window は positions 8..=11、bounded-length-16 tail-window は positions 12..=15 のみを scan する）では、scan 対象が positions 0..=15 に限られるため `.take(16)` は検出できない。本 slice では、len 17..=20 の prefix で positions 16..=19 のいずれかが唯一の PCM declaration の領域が `VERIFICATION:- FAILED` になることを期待する。具体的には len18-tail では `entries[16]` または `entries[17]` のみが PCM declaration である len 17..=18 の counterexample、len19-tail では `entries[18]` のみが PCM declaration である len 19 の counterexample、len20-tail では `entries[19]` のみが PCM declaration である len 20 の counterexample で、full scan は `Some((index, ..))` を返すのに対し mutated scan は positions 0..=15 に PCM がなく `None` を返し、no-match exact complement の `expected[j].is_none()` が破れる。期待は全対象 harness の `VERIFICATION:- FAILED` である。diagnostic-only mutation、runner error、harness compile error、別 proof だけの失敗は検出証拠にしない。

確認後は保存した byte-for-byte copy で完全 revert し、`cmp` と SHA-256 を記録して post-revert canonical lane を再実行する。post-revert evidence を canonical evidence とする。

## 7. 未証明領域

この slice で証明しない residual NotRun scope は次である。

- MP4-PCM-EXTRACT-007 Property 全体の Pass。
- 長さ 21 以上の sample description scan、真の任意長 Vec、動的 entry count の無制限一般化、動的 `Vec<SoundEntry>` 表現上の scan、whole parser symbolic proof。
- C1/C2/C5 の arbitrary-length production connection、caller-loop composition、sample table/payload extraction の任意長接続、multi-chunk table、任意長/大容量 stream。
- parser byte walking、stsd parser completeness、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic。
- f32 NaN sign/payload/quiet bit exactness（Accepted residual、NaN 分類は維持）。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign、Issue close。

なお、本 slice の Input Domain 分割は frontier 拡張経路を示す。後続の cost model 精緻化（[knowledge](../../docs/knowledge/formal-verification.md)）により、scan proof の memory/solver cost は scan iteration 数だけでなく symbolic entry instance 数（symbolic len case 数 × symbolic position 数）に強く支配されることが実測で判明している。len19/len20 統合 1 proof（len case 2 × symbolic entry 2、instance 4）が peak RSS 4436856 KiB で予算超過となり、singleton len × symbolic position 1（instance 1）への再分割で len19 は post-revert 680960 KiB・len20 は 713884 KiB へ縮小した実測がその根拠である。window を positions 20..=23・len 21..=24 へ延伸する場合も同じ singleton len × symbolic position 1 分割を維持するが、scan iteration が 21..=24 へ増えるため、4 GiB 予算内に収まるかは実測が必要である。len 21 以降の延伸と、任意長そのもの（独立 SMT モデルや production seam 接続）は別 slice の対象である。

## 8. RF還元判定

first PCM selection は AudioLens の partial ingest と MP4 declaration 契約に結び付く。本 slice では Ruviform 側へ還元すべき新規の汎用契約を確定していない。Ruviform 側ファイルや Issue は変更・起票しない。候補が後続で確定した場合は既存 Issue との重複を確認して分離する。
