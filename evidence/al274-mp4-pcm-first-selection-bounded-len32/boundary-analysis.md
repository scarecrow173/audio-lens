# MP4 PCM first selection bounded-length-32 tail-window proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 C6/parser integration のうち、production `first_pcm_declaration` が所有する sample-description scan の frontier 拡張である。bounded-length-24 tail-window proof 群（len21: prefix 長 21・position 20 symbolic、len22: prefix 長 22・position 21 symbolic、len23: prefix 長 23・position 22 symbolic、len24: prefix 長 24・position 23 symbolic、post-revert 755776 / 793472 / 827832 / 866460 KiB）は scan 高々 24 iteration・symbolic entry instance 1 の singleton len × symbolic position 1 分割で 4 GiB 予算内に収まった。本 slice は同じ分割則を維持したまま frontier を len 32 まで延伸し、8 proof（len25: prefix 長 25・position 24 symbolic、len26: prefix 長 26・position 25 symbolic、len27: prefix 長 27・position 26 symbolic、len28: prefix 長 28・position 27 symbolic、len29: prefix 長 29・position 28 symbolic、len30: prefix 長 30・position 29 symbolic、len31: prefix 長 31・position 30 symbolic、len32: prefix 長 32・position 31 symbolic）で固定 32 entry 配列の任意 prefix（長さ 0..=32）を覆う。scan iteration は 25..=32 へ増えるが symbolic entry instance は 1 のままであり、精緻化された cost model（memory/solver cost は symbolic entry instance 数 = symbolic len case 数 × symbolic position 数に強く支配される）では iteration 増分より symbolic entry 削減が支配的だった実測に基づき、4 GiB 予算内に収まる設計とする。実測で予算超過または timeout となった場合は oracle・契約を弱めずさらなる len/position 分割で対応する。MP4-PCM-EXTRACT-007 全体、長さ 33 以上の scan、動的 Vec、whole parser symbolic proof の Pass 化ではない。PR では `Refs #274` を使い、Issue を close しない。

base は `origin/main`（PR #414・#415 merge 済み、`fffb8adc`）である。既存の len2/len3/bounded-len/bounded-len6/bounded-len8/bounded-len12-tail/bounded-len16-tail/bounded-len18/19/20-tail/bounded-len21/22/23/24-tail proof、parser integration oracle、controlled assurance-pack cost matrix を変更で壊さないことを前提とする。

## 1. Property と製品リスク

MP4 の PCM extraction は `soun` track の sample description を declaration order に調べ、最初に PCM layout として認識できる entry を選び、その 1-based description index を sample table へ渡す。bounded-length-24 tail-window proof 群は固定 24 entry 配列の任意 prefix（長さ 0..=24）を検証したが、scan の出力は first PCM position `p` が決まれば `entries[0..=p]` だけで確定し、`p` より後ろの entry と prefix 長には依存しない。したがって coverage の frontier は「first-match position」と「scan iteration 数」の 2 軸であり、配列全体を symbolic に保つ必要はない。

この slice が所有する Property は次の 1 つである。

1. **MP4-PCM-EXTRACT-007 C6-bounded-length-32 tail-window first PCM selection。** production `first_pcm_declaration` が、(a) 固定 25 entry 配列（positions 0..=23 は concrete な非 PCM entry、position 24 は full symbolic entry）の prefix 長 25、(b) 固定 26 entry 配列（positions 0..=24 は concrete な非 PCM entry、position 25 は full symbolic entry）の prefix 長 26、(c) 固定 27 entry 配列（positions 0..=25 は concrete な非 PCM entry、position 26 は full symbolic entry）の prefix 長 27、(d) 固定 28 entry 配列（positions 0..=26 は concrete な非 PCM entry、position 27 は full symbolic entry）の prefix 長 28、(e) 固定 29 entry 配列（positions 0..=27 は concrete な非 PCM entry、position 28 は full symbolic entry）の prefix 長 29、(f) 固定 30 entry 配列（positions 0..=28 は concrete な非 PCM entry、position 29 は full symbolic entry）の prefix 長 30、(g) 固定 31 entry 配列（positions 0..=29 は concrete な非 PCM entry、position 30 は full symbolic entry）の prefix 長 31、および (h) 固定 32 entry 配列（positions 0..=30 は concrete な非 PCM entry、position 31 は full symbolic entry）の prefix 長 32 について、declaration order の最初の PCM declaration を index・entry・layout ごと返すこと、prefix 内に PCM declaration がないとき `None` を返すことを、独立 oracle と照合して検査する。prefix 長 0..=24 と first-match position 0..=23 は既存 proof の所有領域であり、union で prefix 長 0..=32 を覆う（§2）。

`pcm_layout` 自体の全 declaration exactness は既存 `mp4_pcm_declaration_classification_exact`、capability matrix は既存 `mp4_pcm_capability_width_exact`、prefix 長 0..=8 の scan は既存 bounded-length-8 proof、prefix 長 9..=12 の tail window は既存 bounded-length-12 tail-window proof、prefix 長 13..=16 の tail window は既存 bounded-length-16 tail-window proof、prefix 長 17..=18 は bounded-length-18 tail-window proof、prefix 長 19 は bounded-length-19 tail-window proof、prefix 長 20 は bounded-length-20 tail-window proof、prefix 長 21..=24 は bounded-length-21/22/23/24 tail-window proof が所有する。本 slice はそれらを置き換えず、first-match position 24..=31 と scan iteration 25..=32 の frontier を追加する。

## 2. Input Domain 分割と coverage union の根拠

本 slice は POLICIES §6.2 の Input Domain 分割である。len21..=24 tail-window proof の post-revert 実測（755776 / 793472 / 827832 / 866460 KiB、scan 高々 21..=24 iteration × symbolic entry instance 1）に対し、len25..=32 を scan iteration 増分のみで延伸する場合、精緻化 cost model 上の支配項である symbolic entry instance 数は 1 のままであり、iteration 25..=32 への増分が RSS/solver cost へ与える影響は実測で確認する。budget 超過が判明した場合は len 範囲の再分割で対応し、実際の RSS/verdict/時刻を budget 証拠として記録する。

scan の出力は `entries[0..min(len, p+1))` のみの関数である（`p` は first PCM position、`find_map` は short-circuit する）。32 entry 配列・prefix 長 0..=32 の任意入力 `X` の振る舞いは次のいずれかに写像できる。

- len ≤ 8 の入力: 既存 bounded-length-8 proof の domain（scan が読む範囲と出力が一致）。
- len 9..=12 の入力: 既存 bounded-length-12 tail-window proof の domain。
- len 13..=16 の入力: 既存 bounded-length-16 tail-window proof の domain。
- len 17..=18 の入力: 既存 bounded-length-18 tail-window proof の domain（first-match position 16..=17 と no-match を含む。first-match が 0..=15 の入力は scan が早期に止まるためさらに短い witness へ写像できる）。
- len 19 の入力: 既存 bounded-length-19 tail-window proof の domain。
- len 20 の入力: 既存 bounded-length-20 tail-window proof の domain。
- len 21..=24 の入力: 既存 bounded-length-21/22/23/24 tail-window proof の domain。
- len 25 の入力で first PCM position `p <= 23` の入力: `p <= 22` なら既存 proof、`p = 23` なら len24-tail proof（len'=24 で `p` より大きく、scan が `p` で止まるため出力一致）へ写像できる。
- len 25 の入力で first PCM position `p = 24` の入力: positions 0..=23 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（25 entry 配列、position 24 は `X` の実 entry、len' = 25）は len25-tail proof の domain にある。len=25 の入力は scan が positions 0..=24 に限られるため first-match position は 24 のみ到達可能である（position 23 以下の first-match は上記の通り既存 witness へ写像）。
- len 26 の入力で first PCM position `p <= 24` の入力: `p <= 23` なら既存 proof、`p = 24` なら len25-tail proof（len'=25）へ写像できる。
- len 26 の入力で first PCM position `p = 25` の入力: positions 0..=24 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（26 entry 配列、position 25 は `X` の実 entry、len' = 26）は len26-tail proof の domain にある。
- len 27 の入力で first PCM position `p <= 25` の入力: `p <= 24` なら既存 proof、`p = 25` なら len26-tail proof（len'=26）へ写像できる。
- len 27 の入力で first PCM position `p = 26` の入力: positions 0..=25 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（27 entry 配列、position 26 は `X` の実 entry、len' = 27）は len27-tail proof の domain にある。
- len 28 の入力で first PCM position `p <= 26` の入力: `p <= 25` なら既存 proof、`p = 26` なら len27-tail proof（len'=27）へ写像できる。
- len 28 の入力で first PCM position `p = 27` の入力: positions 0..=26 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（28 entry 配列、position 27 は `X` の実 entry、len' = 28）は len28-tail proof の domain にある。
- len 29 の入力で first PCM position `p <= 27` の入力: `p <= 26` なら既存 proof、`p = 27` なら len28-tail proof（len'=28）へ写像できる。
- len 29 の入力で first PCM position `p = 28` の入力: positions 0..=27 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（29 entry 配列、position 28 は `X` の実 entry、len' = 29）は len29-tail proof の domain にある。
- len 30 の入力で first PCM position `p <= 28` の入力: `p <= 27` なら既存 proof、`p = 28` なら len29-tail proof（len'=29）へ写像できる。
- len 30 の入力で first PCM position `p = 29` の入力: positions 0..=28 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（30 entry 配列、position 29 は `X` の実 entry、len' = 30）は len30-tail proof の domain にある。
- len 31 の入力で first PCM position `p <= 29` の入力: `p <= 28` なら既存 proof、`p = 29` なら len30-tail proof（len'=30）へ写像できる。
- len 31 の入力で first PCM position `p = 30` の入力: positions 0..=29 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（31 entry 配列、position 30 は `X` の実 entry、len' = 31）は len31-tail proof の domain にある。
- len 32 の入力で first PCM position `p <= 30` の入力: `p <= 29` なら既存 proof、`p = 30` なら len31-tail proof（len'=31）へ写像できる。
- len 32 の入力で first PCM position `p = 31` の入力: positions 0..=30 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（32 entry 配列、position 31 は `X` の実 entry、len' = 32）は len32-tail proof の domain にある。
- PCM declaration を持たない `X`: len ≤ 24 なら既存 proof、len 25 なら position 24 の symbolic entry が非 PCM を取る割り当てが len25-tail proof の domain から到達可能、len 26 なら position 25、len 27 なら position 26、len 28 なら position 27、len 29 なら position 28、len 30 なら position 29、len 31 なら position 30、len 32 なら position 31 の symbolic entry が非 PCM を取る割り当てが各 proof の domain から到達可能（concrete filler はすべて非 PCM なので no-match 割り当ては到達可能）である。

したがって、既存 bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window proof と本 slice の 8 proof の union は、固定 32 entry 配列の任意 prefix（長さ 0..=32）の全振る舞いを覆う。concrete filler を使うのは coverage を狭めるためではなく、first-match position で分割した入力領域の代表を選ぶためであり、写像後の入力が production scan と独立 oracle の両方で同じ結果を与えることを上記の通り確認できる。

## 3. Kani proof の input domain と harness 数

Kani harness は 8 件、`mp4_first_pcm_selection_bounded_len25_tail_exact`、`mp4_first_pcm_selection_bounded_len26_tail_exact`、`mp4_first_pcm_selection_bounded_len27_tail_exact`、`mp4_first_pcm_selection_bounded_len28_tail_exact`、`mp4_first_pcm_selection_bounded_len29_tail_exact`、`mp4_first_pcm_selection_bounded_len30_tail_exact`、`mp4_first_pcm_selection_bounded_len31_tail_exact`、`mp4_first_pcm_selection_bounded_len32_tail_exact` とする。runner group は既存 group を変更せず、新規 `mp4-pcm-first-selection-bounded-len25`、`mp4-pcm-first-selection-bounded-len26`、`mp4-pcm-first-selection-bounded-len27`、`mp4-pcm-first-selection-bounded-len28`、`mp4-pcm-first-selection-bounded-len29`、`mp4-pcm-first-selection-bounded-len30`、`mp4-pcm-first-selection-bounded-len31`、`mp4-pcm-first-selection-bounded-len32` とする。測定済み group の member を未測定 extension へ混ぜないためである。

- len25-tail entries: 固定 25 件の `SoundEntry` 配列。positions 0..=23 は同一の concrete 非 PCM entry（`format` は既知の PCM fourcc に一致しない `b"zzzz"`、`channels`/`bits`/`sample_rate` は 0、`lpcm_flags`/`pcmc` は `None`）。position 24 は既存 declaration proof と同じ fixed scalar declaration domain の symbolic entry である。`format: [u8; 4]` は全 bit pattern、`channels`/`bits` は full u16、`sample_rate` は full u32、`lpcm_flags` は presence bit + full u32、`pcmc` は presence bit + full u8 flags/sample size の exact reparameterization である。
- len25-tail len: `25` の singleton exact domain（prefix 長 25 のみ）。len ≤ 24 の入力は scan が positions 0..=23 に限られ、first-match position 0..=23 / no-match の全振る舞いが既存 proof（len8・len12-tail・len16-tail・len18-tail・len19-tail・len20-tail・len21-tail・len22-tail・len23-tail・len24-tail）の domain に写像できるため、本 proof は len 25 を所有する。coverage union は oracle・契約を弱めない入力域の分割で維持する。
- len25-tail proof は production `first_pcm_declaration(&entries[..len])` を直接呼ぶ。`entries[len..25]` は slice の外にあり、選択・assertion の対象にならない。
- len26-tail entries: 固定 26 件の `SoundEntry` 配列。positions 0..=24 は同一の concrete 非 PCM entry、position 25 は symbolic entry である。
- len26-tail len: `26` の singleton exact domain（prefix 長 26 のみ）。len ≤ 25 の入力は既存 proof が所有し、len 26 で first-match position 24 の入力は scan が position 24 で止まるため len25-tail proof の witness へ写像できる（§2）。本 proof は len 26 かつ first-match position 25 / no-match を所有する。
- len27-tail entries: 固定 27 件の `SoundEntry` 配列。positions 0..=25 は同一の concrete 非 PCM entry、position 26 は symbolic entry である。
- len27-tail len: `27` の singleton exact domain（prefix 長 27 のみ）。len ≤ 26 の入力は既存 proof が所有し、len 27 で first-match position 25 の入力は scan が position 25 で止まるため len26-tail proof の witness へ写像できる（§2）。本 proof は len 27 かつ first-match position 26 / no-match を所有する。
- len28-tail entries: 固定 28 件の `SoundEntry` 配列。positions 0..=26 は同一の concrete 非 PCM entry、position 27 は symbolic entry である。
- len28-tail len: `28` の singleton exact domain（prefix 長 28 のみ）。len ≤ 27 の入力は既存 proof が所有し、len 28 で first-match position 26 の入力は scan が position 26 で止まるため len27-tail proof の witness へ写像できる（§2）。本 proof は len 28 かつ first-match position 27 / no-match を所有する。
- len29-tail entries: 固定 29 件の `SoundEntry` 配列。positions 0..=27 は同一の concrete 非 PCM entry、position 28 は symbolic entry である。
- len29-tail len: `29` の singleton exact domain（prefix 長 29 のみ）。len ≤ 28 の入力は既存 proof が所有し、len 29 で first-match position 27 の入力は scan が position 27 で止まるため len28-tail proof の witness へ写像できる（§2）。本 proof は len 29 かつ first-match position 28 / no-match を所有する。
- len30-tail entries: 固定 30 件の `SoundEntry` 配列。positions 0..=28 は同一の concrete 非 PCM entry、position 29 は symbolic entry である。
- len30-tail len: `30` の singleton exact domain（prefix 長 30 のみ）。len ≤ 29 の入力は既存 proof が所有し、len 30 で first-match position 28 の入力は scan が position 28 で止まるため len29-tail proof の witness へ写像できる（§2）。本 proof は len 30 かつ first-match position 29 / no-match を所有する。
- len31-tail entries: 固定 31 件の `SoundEntry` 配列。positions 0..=29 は同一の concrete 非 PCM entry、position 30 は symbolic entry である。
- len31-tail len: `31` の singleton exact domain（prefix 長 31 のみ）。len ≤ 30 の入力は既存 proof が所有し、len 31 で first-match position 29 の入力は scan が position 29 で止まるため len30-tail proof の witness へ写像できる（§2）。本 proof は len 31 かつ first-match position 30 / no-match を所有する。
- len32-tail entries: 固定 32 件の `SoundEntry` 配列。positions 0..=30 は同一の concrete 非 PCM entry、position 31 は symbolic entry である。
- len32-tail len: `32` の singleton exact domain（prefix 長 32 のみ）。len ≤ 31 の入力は既存 proof が所有し、len 32 で first-match position 30 の入力は scan が position 30 で止まるため len31-tail proof の witness へ写像できる（§2）。本 proof は len 32 かつ first-match position 31 / no-match を所有する。
- 8 proof とも fmt/alloc/IO stub、proof-only production 置換、`cfg(kani)` による実装置換は使わない。unwinding assertions は有効のままとし、無効化しない。unwind は scan（高々 25 / 26 / 27 / 28 / 29 / 30 / 31 / 32 iteration）・独立 oracle の prefix 照合 loop（高々 25 / 26 / 27 / 28 / 29 / 30 / 31 / 32 iteration）・fixed 4-byte fourcc 比較を覆う structural bound とし、len25-tail は `#[kani::unwind(28)]`、len26-tail は `#[kani::unwind(29)]`、len27-tail は `#[kani::unwind(30)]`、len28-tail は `#[kani::unwind(31)]`、len29-tail は `#[kani::unwind(32)]`、len30-tail は `#[kani::unwind(33)]`、len31-tail は `#[kani::unwind(34)]`、len32-tail は `#[kani::unwind(35)]` とする（tail-window 系の実 iteration 上限 +3 余裕則を踏襲）。bound 不足は unwinding assertion FAILURE として検出される。

独立 oracle は既存 declaration proof の specification-level `expected_pcm_layout` を使う。production `pcm_layout` の分類写像を oracle へ再帰的に呼んで自己証明しない。concrete filler についても同じ oracle を全 position に適用し、filler が実際に非 PCM であることを proof 内で確認する（`Some` を返せば oracle assertion が失敗する）。selection の契約は match で場合分けせず、位置に関する条件として記述する。

- `actual` が `Some((index, entry, layout))` のとき: `index < len`、`layout` が `expected_pcm_layout(&entries[index])` の `Some` 値と一致、`entry` が `entries[index]` と全 field 一致、かつ `0 <= j < index` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（first-match/stop rule）。
- `actual` が `None` のとき: `0 <= j < len` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（no-match exact complement）。

## 4. production への接続条件

1. 全 harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回しない。oracle の first-match 条件は「最初の `Some` 位置」という仕様記述であり、production の `find_map` を再実装するものではない。
2. production `pcm_tracks` と extraction selection は同じ `first_pcm_declaration` を共有する現行構造を維持する。公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
3. 本 slice では新規 parser integration oracle を追加しない。既存 len2/len3 parser oracle は固定長の実 `decode_mp4` 接続を所有し、本 proof の接続条件はそれらを弱めない。長さ 33 以降の parser oracle は別 slice の対象である。
4. production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
5. 本 slice の bounded-length-32 tail proof 群は declaration scan の有限 bound（prefix 長 0..=32、first-match position 24..=31）であり、stsd parser の byte walking、動的 Vec、entry count の任意長性（長さ 33 以上を含む）、sample table/payload extraction の任意長接続を証明しない。

## 5. runner、registry、cost matrix

canonical command は次とする（8 group を個別に実行する）。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len25 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len25 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len26 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len26 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len27 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len27 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len28 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len28 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len29 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len29 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len30 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len30 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len31 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len31 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len32 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len32 mise run test-formal-kani
```

設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。Timeout/OOM は Pass にしない。cost 予測は精緻化済み cost model（memory/solver cost は symbolic entry instance 数 = symbolic len case 数 × symbolic position 数に強く支配され、scan iteration 数の寄与は相対的に小さい）に基づく。len21..=24 の post-revert 実測（755776 / 793472 / 827832 / 866460 KiB、いずれも symbolic entry instance 1）に対し、本 slice の 8 proof は scan 高々 25..=32 iteration × symbolic entry instance 1 であり、4 GiB 予算内に収まる設計とする。実測で予算超過または timeout となった場合は、oracle・契約を弱めず len 範囲・symbolic positions・unwind の再分割で対応し、実際の RSS/verdict/時刻を budget 証拠として記録する。

新規 harness は現行 registry にも controlled assurance-pack measurement にも含まれない。したがって現行 controlled pack の wall time へ選択 lane の cost を合算・補間しない。coverage matrix は測定済み member と、今回の未測定 extension を区別する。extension の controlled pack verdict は `NotRun`、selective group だけ実測 cost を記録する。

## 6. mutation plan

primary mutation は production `first_pcm_declaration` の scan を先頭 24 entry へ制限する変更（`sound.iter()` を `sound.iter().take(24)` にする）とする。prefix 長 0..=24 を覆う既存 proof（bounded-length-8 は positions 0..=7、bounded-length-12 tail-window は positions 8..=11、bounded-length-16 tail-window は positions 12..=15、bounded-length-18 tail-window は positions 16..=17、bounded-length-19 tail-window は position 18、bounded-length-20 tail-window は position 19、bounded-length-21 tail-window は position 20、bounded-length-22 tail-window は position 21、bounded-length-23 tail-window は position 22、bounded-length-24 tail-window は position 23 のみを scan する）では、scan 対象が positions 0..=23 に限られるため `.take(24)` は検出できない。本 slice では、len 25..=32 の prefix で positions 24..=31 のいずれかが唯一の PCM declaration の領域が `VERIFICATION:- FAILED` になることを期待する。具体的には len25-tail では `entries[24]` のみが PCM declaration である len 25 の counterexample、len26-tail では `entries[25]` のみ、len27-tail では `entries[26]` のみ、len28-tail では `entries[27]` のみ、len29-tail では `entries[28]` のみ、len30-tail では `entries[29]` のみ、len31-tail では `entries[30]` のみ、len32-tail では `entries[31]` のみが PCM declaration である各 len の counterexample で、full scan は `Some((index, ..))` を返すのに対し mutated scan は positions 0..=23 に PCM がなく `None` を返し、no-match exact complement の `expected[j].is_none()` が破れる。期待は全対象 harness の `VERIFICATION:- FAILED` である。diagnostic-only mutation、runner error、harness compile error、別 proof だけの失敗は検出証拠にしない。

確認後は保存した byte-for-byte copy で完全 revert し、`cmp` と SHA-256 を記録して post-revert canonical lane を再実行する。post-revert evidence を canonical evidence とする。

## 7. 未証明領域

この slice で証明しない residual NotRun scope は次である。

- MP4-PCM-EXTRACT-007 Property 全体の Pass。
- 長さ 33 以上の sample description scan、真の任意長 Vec、動的 entry count の無制限一般化、動的 `Vec<SoundEntry>` 表現上の scan、whole parser symbolic proof。
- C1/C2/C5 の arbitrary-length production connection、caller-loop composition、sample table/payload extraction の任意長接続、multi-chunk table、任意長/大容量 stream。
- parser byte walking、stsd parser completeness、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic。
- f32 NaN sign/payload/quiet bit exactness（Accepted residual、NaN 分類は維持）。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign、Issue close。

## 8. RF還元判定

first PCM selection は AudioLens の partial ingest と MP4 declaration 契約に結び付く。本 slice では Ruviform 側へ還元すべき新規の汎用契約を確定していない。Ruviform 側ファイルや Issue は変更・起票しない。候補が後続で確定した場合は既存 Issue との重複を確認して分離する。
