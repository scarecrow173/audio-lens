# MP4 PCM first selection bounded-length-48 tail-window proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 C6/parser integration のうち、production `first_pcm_declaration` が所有する sample-description scan の frontier 拡張である。bounded-length-40 tail-window proof 群（len33..=40: 各 len は singleton prefix 長・position len-1 が唯一の symbolic entry、post-revert 1260220..1588156 KiB、scan 高々 33..=40 iteration × symbolic entry instance 1）は 4 GiB 予算内に収まった。本 slice は同じ分割則を維持したまま frontier を len 48 まで延伸し、8 proof（len41: prefix 長 41・position 40 symbolic、len42: prefix 長 42・position 41 symbolic、len43: prefix 長 43・position 42 symbolic、len44: prefix 長 44・position 43 symbolic、len45: prefix 長 45・position 44 symbolic、len46: prefix 長 46・position 45 symbolic、len47: prefix 長 47・position 46 symbolic、len48: prefix 長 48・position 47 symbolic）で固定 48 entry 配列の任意 prefix（長さ 0..=48）を覆う。scan iteration は 41..=48 へ増えるが symbolic entry instance は 1 のままであり、精緻化された cost model（memory/solver cost は symbolic entry instance 数 = symbolic len case 数 × symbolic position 数に強く支配される）では iteration 増分より symbolic entry 削減が支配的だった実測に基づき、4 GiB 予算内に収まる設計とする。実測で予算超過または timeout となった場合は oracle・契約を弱めずさらなる len/position 分割で対応する。MP4-PCM-EXTRACT-007 全体、長さ 49 以上の scan、動的 Vec、whole parser symbolic proof の Pass 化ではない。PR では `Refs #274` を使い、Issue を close しない。

base は `origin/main`（PR #417 merge 済み、`a6cc40f6`）である。既存の len2/len3/bounded-len/bounded-len6/bounded-len8/bounded-len12-tail/bounded-len16-tail/bounded-len18/19/20-tail/bounded-len21..=40-tail proof、parser integration oracle、controlled assurance-pack cost matrix を変更で壊さないことを前提とする。

## 1. Property と製品リスク

MP4 の PCM extraction は `soun` track の sample description を declaration order に調べ、最初に PCM layout として認識できる entry を選び、その 1-based description index を sample table へ渡す。bounded-length-40 tail-window proof 群は固定 40 entry 配列の任意 prefix（長さ 0..=40）を検証したが、scan の出力は first PCM position `p` が決まれば `entries[0..=p]` だけで確定し、`p` より後ろの entry と prefix 長には依存しない。したがって coverage の frontier は「first-match position」と「scan iteration 数」の 2 軸であり、配列全体を symbolic に保つ必要はない。

この slice が所有する Property は次の 1 つである。

1. **MP4-PCM-EXTRACT-007 C6-bounded-length-48 tail-window first PCM selection。** production `first_pcm_declaration` が、(a) 固定 41 entry 配列（positions 0..=39 は concrete な非 PCM entry、position 40 は full symbolic entry）の prefix 長 41、(b) 固定 42 entry 配列（positions 0..=40 は concrete な非 PCM entry、position 41 は full symbolic entry）の prefix 長 42、(c) 固定 43 entry 配列（positions 0..=41 は concrete な非 PCM entry、position 42 は full symbolic entry）の prefix 長 43、(d) 固定 44 entry 配列（positions 0..=42 は concrete な非 PCM entry、position 43 は full symbolic entry）の prefix 長 44、(e) 固定 45 entry 配列（positions 0..=43 は concrete な非 PCM entry、position 44 は full symbolic entry）の prefix 長 45、(f) 固定 46 entry 配列（positions 0..=44 は concrete な非 PCM entry、position 45 は full symbolic entry）の prefix 長 46、(g) 固定 47 entry 配列（positions 0..=45 は concrete な非 PCM entry、position 46 は full symbolic entry）の prefix 長 47、および (h) 固定 48 entry 配列（positions 0..=46 は concrete な非 PCM entry、position 47 は full symbolic entry）の prefix 長 48 について、declaration order の最初の PCM declaration を index・entry・layout ごと返すこと、prefix 内に PCM declaration がないとき `None` を返すことを、独立 oracle と照合して検査する。prefix 長 0..=40 と first-match position 0..=39 は既存 proof の所有領域であり、union で prefix 長 0..=48 を覆う（§2）。

`pcm_layout` 自体の全 declaration exactness は既存 `mp4_pcm_declaration_classification_exact`、capability matrix は既存 `mp4_pcm_capability_width_exact`、prefix 長 0..=8 の scan は既存 bounded-length-8 proof、prefix 長 9..=12 の tail window は既存 bounded-length-12 tail-window proof、prefix 長 13..=16 の tail window は既存 bounded-length-16 tail-window proof、prefix 長 17..=18 は bounded-length-18 tail-window proof、prefix 長 19 は bounded-length-19 tail-window proof、prefix 長 20 は bounded-length-20 tail-window proof、prefix 長 21..=40 は bounded-length-21..=40 tail-window proof が所有する。本 slice はそれらを置き換えず、first-match position 40..=47 と scan iteration 41..=48 の frontier を追加する。

## 2. Input Domain 分割と coverage union の根拠

本 slice は POLICIES §6.2 の Input Domain 分割である。len33..=40 tail-window proof の post-revert 実測（1260220..1588156 KiB、scan 高々 33..=40 iteration × symbolic entry instance 1）に対し、len41..=48 を scan iteration 増分のみで延伸する場合、精緻化 cost model 上の支配項である symbolic entry instance 数は 1 のままであり、iteration 41..=48 への増分が RSS/solver cost へ与える影響は実測で確認する。budget 超過が判明した場合は len 範囲の再分割で対応し、実際の RSS/verdict/時刻を budget 証拠として記録する。

scan の出力は `entries[0..min(len, p+1))` のみの関数である（`p` は first PCM position、`find_map` は short-circuit する）。48 entry 配列・prefix 長 0..=48 の任意入力 `X` の振る舞いは次のいずれかに写像できる。

- len ≤ 8 の入力: 既存 bounded-length-8 proof の domain。
- len 9..=12 の入力: 既存 bounded-length-12 tail-window proof の domain。
- len 13..=16 の入力: 既存 bounded-length-16 tail-window proof の domain。
- len 17..=18 の入力: 既存 bounded-length-18 tail-window proof の domain。
- len 19 の入力: 既存 bounded-length-19 tail-window proof の domain。
- len 20 の入力: 既存 bounded-length-20 tail-window proof の domain。
- len 21..=40 の入力: 既存 bounded-length-21..=40 tail-window proof の domain。
- len 41 の入力で first PCM position `p <= 39` の入力: 既存 proof、または `p` に対応する len p+1 tail proof（len'=p+1 で `p` より大きく、scan が `p` で止まるため出力一致）へ写像できる。
- len 41 の入力で first PCM position `p = 40` の入力: positions 0..=39 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（41 entry 配列、position 40 は `X` の実 entry、len' = 41）は len41-tail proof の domain にある。
- len 42..=48 の入力で first PCM position `p <= len-2` の入力: `p` に対応する len p+1 tail proof（len'=p+1 ≤ 47）へ写像できる（`p <= 39` は既存 proof、`p >= 40` は本 slice の len p+1 proof）。
- len 42..=48 の入力で first PCM position `p = len-1` の入力: positions 0..=len-2 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（len entry 配列、position len-1 は `X` の実 entry、len' = len）は各 len-tail proof の domain にある。
- PCM declaration を持たない `X`: len ≤ 40 なら既存 proof、len 41..=48 なら position len-1 の symbolic entry が非 PCM を取る割り当てが各 proof の domain から到達可能（concrete filler はすべて非 PCM なので no-match 割り当ては到達可能）である。

したがって、既存 bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21..=40 tail-window proof と本 slice の 8 proof の union は、固定 48 entry 配列の任意 prefix（長さ 0..=48）の全振る舞いを覆う。concrete filler を使うのは coverage を狭めるためではなく、first-match position で分割した入力領域の代表を選ぶためであり、写像後の入力が production scan と独立 oracle の両方で同じ結果を与えることを上記の通り確認できる。

## 3. Kani proof の input domain と harness 数

Kani harness は 8 件、`mp4_first_pcm_selection_bounded_len41_tail_exact`、`mp4_first_pcm_selection_bounded_len42_tail_exact`、`mp4_first_pcm_selection_bounded_len43_tail_exact`、`mp4_first_pcm_selection_bounded_len44_tail_exact`、`mp4_first_pcm_selection_bounded_len45_tail_exact`、`mp4_first_pcm_selection_bounded_len46_tail_exact`、`mp4_first_pcm_selection_bounded_len47_tail_exact`、`mp4_first_pcm_selection_bounded_len48_tail_exact` とする。runner group は既存 group を変更せず、新規 `mp4-pcm-first-selection-bounded-len41`、`mp4-pcm-first-selection-bounded-len42`、`mp4-pcm-first-selection-bounded-len43`、`mp4-pcm-first-selection-bounded-len44`、`mp4-pcm-first-selection-bounded-len45`、`mp4-pcm-first-selection-bounded-len46`、`mp4-pcm-first-selection-bounded-len47`、`mp4-pcm-first-selection-bounded-len48` とする。測定済み group の member を未測定 extension へ混ぜないためである。

- len N-tail entries: 固定 N 件の `SoundEntry` 配列。positions 0..=N-2 は同一の concrete 非 PCM entry（`format` は既知の PCM fourcc に一致しない `b"zzzz"`、`channels`/`bits`/`sample_rate` は 0、`lpcm_flags`/`pcmc` は `None`）。position N-1 は既存 declaration proof と同じ fixed scalar declaration domain の symbolic entry である。`format: [u8; 4]` は全 bit pattern、`channels`/`bits` は full u16、`sample_rate` は full u32、`lpcm_flags` は presence bit + full u32、`pcmc` は presence bit + full u8 flags/sample size の exact reparameterization である。
- len N-tail len: `N` の singleton exact domain（prefix 長 N のみ）。len ≤ N-1 の入力は scan が positions 0..=N-2 に限られ、first-match position 0..=N-2 / no-match の全振る舞いが既存 proof（len8・len12-tail・len16-tail・len18-tail・len19-tail・len20-tail・len21..=40-tail）の domain に写像できるため、本 proof は len N を所有する。coverage union は oracle・契約を弱めない入力域の分割で維持する。
- len N-tail proof は production `first_pcm_declaration(&entries[..len])` を直接呼ぶ。`entries[len..N]` は slice の外にあり、選択・assertion の対象にならない。
- 8 proof とも fmt/alloc/IO stub、proof-only production 置換、`cfg(kani)` による実装置換は使わない。unwinding assertions は有効のままとし、無効化しない。unwind は scan（高々 41 / 42 / 43 / 44 / 45 / 46 / 47 / 48 iteration）・独立 oracle の prefix 照合 loop（高々 41..=48 iteration）・fixed 4-byte fourcc 比較を覆う structural bound とし、len41-tail は `#[kani::unwind(44)]`、len42-tail は `#[kani::unwind(45)]`、len43-tail は `#[kani::unwind(46)]`、len44-tail は `#[kani::unwind(47)]`、len45-tail は `#[kani::unwind(48)]`、len46-tail は `#[kani::unwind(49)]`、len47-tail は `#[kani::unwind(50)]`、len48-tail は `#[kani::unwind(51)]` とする（tail-window 系の実 iteration 上限 +3 余裕則を踏襲）。bound 不足は unwinding assertion FAILURE として検出される。

独立 oracle は既存 declaration proof の specification-level `expected_pcm_layout` を使う。production `pcm_layout` の分類写像を oracle へ再帰的に呼んで自己証明しない。concrete filler についても同じ oracle を全 position に適用し、filler が実際に非 PCM であることを proof 内で確認する（`Some` を返せば oracle assertion が失敗する）。selection の契約は match で場合分けせず、位置に関する条件として記述する。

- `actual` が `Some((index, entry, layout))` のとき: `index < len`、`layout` が `expected_pcm_layout(&entries[index])` の `Some` 値と一致、`entry` が `entries[index]` と全 field 一致、かつ `0 <= j < index` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（first-match/stop rule）。
- `actual` が `None` のとき: `0 <= j < len` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（no-match exact complement）。

## 4. production への接続条件

1. 全 harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回しない。oracle の first-match 条件は「最初の `Some` 位置」という仕様記述であり、production の `find_map` を再実装するものではない。
2. production `pcm_tracks` と extraction selection は同じ `first_pcm_declaration` を共有する現行構造を維持する。公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
3. 本 slice では新規 parser integration oracle を追加しない。既存 len2/len3 parser oracle は固定長の実 `decode_mp4` 接続を所有し、本 proof の接続条件はそれらを弱めない。長さ 49 以降の parser oracle は別 slice の対象である。
4. production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
5. 本 slice の bounded-length-48 tail proof 群は declaration scan の有限 bound（prefix 長 0..=48、first-match position 40..=47）であり、stsd parser の byte walking、動的 Vec、entry count の任意長性（長さ 49 以上を含む）、sample table/payload extraction の任意長接続を証明しない。

## 5. runner、registry、cost matrix

canonical command は次とする（8 group を個別に実行する）。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len41 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len41 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len42 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len42 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len43 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len43 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len44 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len44 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len45 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len45 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len46 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len46 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len47 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len47 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len48 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len48 mise run test-formal-kani
```

設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。Timeout/OOM は Pass にしない。cost 予測は精緻化済み cost model（memory/solver cost は symbolic entry instance 数 = symbolic len case 数 × symbolic position 数に強く支配され、scan iteration 数の寄与は相対的に小さい）に基づく。len33..=40 の post-revert 実測（1260220..1588156 KiB、いずれも symbolic entry instance 1）に対し、本 slice の 8 proof は scan 高々 41..=48 iteration × symbolic entry instance 1 であり、4 GiB 予算内に収まる設計とする。実測で予算超過または timeout となった場合は、oracle・契約を弱めず len 範囲・symbolic positions・unwind の再分割で対応し、実際の RSS/verdict/時刻を budget 証拠として記録する。

新規 harness は現行 registry にも controlled assurance-pack measurement にも含まれない。したがって現行 controlled pack の wall time へ選択 lane の cost を合算・補間しない。coverage matrix は測定済み member と、今回の未測定 extension を区別する。extension の controlled pack verdict は `NotRun`、selective group だけ実測 cost を記録する。

## 6. mutation plan

primary mutation は production `first_pcm_declaration` の scan を先頭 40 entry へ制限する変更（`sound.iter()` を `sound.iter().take(40)` にする）とする。prefix 長 0..=40 を覆う既存 proof（bounded-length-8 は positions 0..=7、bounded-length-12 tail-window は positions 8..=11、bounded-length-16 tail-window は positions 12..=15、bounded-length-18 tail-window は positions 16..=17、bounded-length-19 tail-window は position 18、bounded-length-20 tail-window は position 19、bounded-length-21..=40 tail-window は positions 20..=39 のみを scan する）では、scan 対象が positions 0..=39 に限られるため `.take(40)` は検出できない。本 slice では、len 41..=48 の prefix で positions 40..=47 のいずれかが唯一の PCM declaration の領域が `VERIFICATION:- FAILED` になることを期待する。具体的には len41-tail では `entries[40]` のみが PCM declaration である len 41 の counterexample、len42-tail では `entries[41]` のみ、len43-tail では `entries[42]` のみ、len44-tail では `entries[43]` のみ、len45-tail では `entries[44]` のみ、len46-tail では `entries[45]` のみ、len47-tail では `entries[46]` のみ、len48-tail では `entries[47]` のみが PCM declaration である各 len の counterexample で、full scan は `Some((index, ..))` を返すのに対し mutated scan は positions 0..=39 に PCM がなく `None` を返し、no-match exact complement の `expected[j].is_none()` が破れる。期待は全対象 harness の `VERIFICATION:- FAILED` である。diagnostic-only mutation、runner error、harness compile error、別 proof だけの失敗は検出証拠にしない。

確認後は保存した byte-for-byte copy で完全 revert し、`cmp` と SHA-256 を記録して post-revert canonical lane を再実行する。post-revert evidence を canonical evidence とする。

## 7. 未証明領域

この slice で証明しない residual NotRun scope は次である。

- MP4-PCM-EXTRACT-007 Property 全体の Pass。
- 長さ 49 以上の sample description scan、真の任意長 Vec、動的 entry count の無制限一般化、動的 `Vec<SoundEntry>` 表現上の scan、whole parser symbolic proof。
- C1/C2/C5 の arbitrary-length production connection、caller-loop composition、sample table/payload extraction の任意長接続、multi-chunk table、任意長/大容量 stream。
- parser byte walking、stsd parser completeness、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic。
- f32 NaN sign/payload/quiet bit exactness（Accepted residual、NaN 分類は維持）。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign、Issue close。

## 8. RF還元判定

first PCM selection は AudioLens の partial ingest と MP4 declaration 契約に結び付く。本 slice では Ruviform 側へ還元すべき新規の汎用契約を確定していない。Ruviform 側ファイルや Issue は変更・起票しない。候補が後続で確定した場合は既存 Issue との重複を確認して分離する。
