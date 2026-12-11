# MP4 PCM first selection bounded-length-64 tail-window proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 C6/parser integration のうち、production `first_pcm_declaration` が所有する sample-description scan の frontier 拡張である。bounded-length-56 tail-window proof 群（len49..=56: 各 len は singleton prefix 長・position len-1 が唯一の symbolic entry、post-revert 2035388..2444604 KiB、scan 高々 49..=56 iteration × symbolic entry instance 1）は 4 GiB 予算内に収まった（最大は len56 の 2444604 KiB、4 GiB 予算の約 58%）。本 slice は同じ分割則を維持したまま frontier を len 64 まで延伸し、8 proof（len57: prefix 長 57・position 56 symbolic、len58: prefix 長 58・position 57 symbolic、len59: prefix 長 59・position 58 symbolic、len60: prefix 長 60・position 59 symbolic、len61: prefix 長 61・position 60 symbolic、len62: prefix 長 62・position 61 symbolic、len63: prefix 長 63・position 62 symbolic、len64: prefix 長 64・position 63 symbolic）で固定 64 entry 配列の任意 prefix（長さ 0..=64）を覆う。scan iteration は 57..=64 へ増えるが symbolic entry instance は 1 のままであり、精緻化された cost model（memory/solver cost は symbolic entry instance 数 = symbolic len case 数 × symbolic position 数に強く支配される）では iteration 増分より symbolic entry 削減が支配的だった実測に基づき、4 GiB 予算内に収まる設計とする。前 slice の RSS は len ごとに約 5〜8 万 KiB ずつ増加しており増加傾向にあるため、len64 の外挿見積もりは約 2.8〜2.9 GiB（4 GiB 予算の約 70%）であり、実測で予算超過または timeout となった場合は oracle・契約を弱めず対象範囲の縮小またはさらなる len/position 分割で対応する。MP4-PCM-EXTRACT-007 全体、長さ 65 以上の scan、動的 Vec、whole parser symbolic proof の Pass 化ではない。PR では `Refs #274` を使い、Issue を close しない。

base は `origin/main`（PR #419 merge 済み、`bf378c6f`）である。既存の len2/len3/bounded-len/bounded-len6/bounded-len8/bounded-len12-tail/bounded-len16-tail/bounded-len18/19/20-tail/bounded-len21..=56-tail proof、parser integration oracle、controlled assurance-pack cost matrix を変更で壊さないことを前提とする。

## 1. Property と製品リスク

MP4 の PCM extraction は `soun` track の sample description を declaration order に調べ、最初に PCM layout として認識できる entry を選び、その 1-based description index を sample table へ渡す。bounded-length-56 tail-window proof 群は固定 56 entry 配列の任意 prefix（長さ 0..=56）を検証したが、scan の出力は first PCM position `p` が決まれば `entries[0..=p]` だけで確定し、`p` より後ろの entry と prefix 長には依存しない。したがって coverage の frontier は「first-match position」と「scan iteration 数」の 2 軸であり、配列全体を symbolic に保つ必要はない。

この slice が所有する Property は次の 1 つである。

1. **MP4-PCM-EXTRACT-007 C6-bounded-length-64 tail-window first PCM selection。** production `first_pcm_declaration` が、(a) 固定 57 entry 配列（positions 0..=55 は concrete な非 PCM entry、position 56 は full symbolic entry）の prefix 長 57、(b) 固定 58 entry 配列（positions 0..=56 は concrete な非 PCM entry、position 57 は full symbolic entry）の prefix 長 58、(c) 固定 59 entry 配列（positions 0..=57 は concrete な非 PCM entry、position 58 は full symbolic entry）の prefix 長 59、(d) 固定 60 entry 配列（positions 0..=58 は concrete な非 PCM entry、position 59 は full symbolic entry）の prefix 長 60、(e) 固定 61 entry 配列（positions 0..=59 は concrete な非 PCM entry、position 60 は full symbolic entry）の prefix 長 61、(f) 固定 62 entry 配列（positions 0..=60 は concrete な非 PCM entry、position 61 は full symbolic entry）の prefix 長 62、(g) 固定 63 entry 配列（positions 0..=61 は concrete な非 PCM entry、position 62 は full symbolic entry）の prefix 長 63、および (h) 固定 64 entry 配列（positions 0..=62 は concrete な非 PCM entry、position 63 は full symbolic entry）の prefix 長 64 について、declaration order の最初の PCM declaration を index・entry・layout ごと返すこと、prefix 内に PCM declaration がないとき `None` を返すことを、独立 oracle と照合して検査する。prefix 長 0..=56 と first-match position 0..=55 は既存 proof の所有領域であり、union で prefix 長 0..=64 を覆う（§2）。

`pcm_layout` 自体の全 declaration exactness は既存 `mp4_pcm_declaration_classification_exact`、capability matrix は既存 `mp4_pcm_capability_width_exact`、prefix 長 0..=8 の scan は既存 bounded-length-8 proof、prefix 長 9..=12 の tail window は既存 bounded-length-12 tail-window proof、prefix 長 13..=16 の tail window は既存 bounded-length-16 tail-window proof、prefix 長 17..=18 は bounded-length-18 tail-window proof、prefix 長 19 は bounded-length-19 tail-window proof、prefix 長 20 は bounded-length-20 tail-window proof、prefix 長 21..=56 は bounded-length-21..=56 tail-window proof が所有する。本 slice はそれらを置き換えず、first-match position 56..=63 と scan iteration 57..=64 の frontier を追加する。

## 2. Input Domain 分割と coverage union の根拠

本 slice は POLICIES §6.2 の Input Domain 分割である。len49..=56 tail-window proof の post-revert 実測（2035388..2444604 KiB、いずれも symbolic entry instance 1、RSS は len ごとに増加傾向）に対し、len57..=64 を scan iteration 増分のみで延伸する場合、精緻化 cost model 上の支配項である symbolic entry instance 数は 1 のままであり、iteration 57..=64 への増分が RSS/solver cost へ与える影響は実測で確認する。budget 超過が判明した場合は len 範囲の再分割で対応し、実際の RSS/verdict/時刻を budget 証拠として記録する。

scan の出力は `entries[0..min(len, p+1))` のみの関数である（`p` は first PCM position、`find_map` は short-circuit する）。64 entry 配列・prefix 長 0..=64 の任意入力 `X` の振る舞いは次のいずれかに写像できる。

- len ≤ 8 の入力: 既存 bounded-length-8 proof の domain。
- len 9..=12 の入力: 既存 bounded-length-12 tail-window proof の domain。
- len 13..=16 の入力: 既存 bounded-length-16 tail-window proof の domain。
- len 17..=18 の入力: 既存 bounded-length-18 tail-window proof の domain。
- len 19 の入力: 既存 bounded-length-19 tail-window proof の domain。
- len 20 の入力: 既存 bounded-length-20 tail-window proof の domain。
- len 21..=56 の入力: 既存 bounded-length-21..=56 tail-window proof の domain。
- len 57..=64 の入力で first PCM position `p <= len-2` の入力: `p` に対応する len p+1 tail proof（len'=p+1 ≤ 63）へ写像できる（`p <= 55` は既存 proof、`p >= 56` は本 slice の len p+1 proof）。
- len 57..=64 の入力で first PCM position `p = len-1` の入力: positions 0..=len-2 はすべて非 PCM であり、これらを concrete 非 PCM filler に置き換えた入力 `X'`（len entry 配列、position len-1 は `X` の実 entry、len' = len）は各 len-tail proof の domain にある。
- PCM declaration を持たない `X`: len ≤ 56 なら既存 proof、len 57..=64 なら position len-1 の symbolic entry が非 PCM を取る割り当てが各 proof の domain から到達可能（concrete filler はすべて非 PCM なので no-match 割り当ては到達可能）である。

したがって、既存 bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21..=56 tail-window proof と本 slice の 8 proof の union は、固定 64 entry 配列の任意 prefix（長さ 0..=64）の全振る舞いを覆う。concrete filler を使うのは coverage を狭めるためではなく、first-match position で分割した入力領域の代表を選ぶためであり、写像後の入力が production scan と独立 oracle の両方で同じ結果を与えることを上記の通り確認できる。

## 3. Kani proof の input domain と harness 数

Kani harness は 8 件、`mp4_first_pcm_selection_bounded_len57_tail_exact`、`mp4_first_pcm_selection_bounded_len58_tail_exact`、`mp4_first_pcm_selection_bounded_len59_tail_exact`、`mp4_first_pcm_selection_bounded_len60_tail_exact`、`mp4_first_pcm_selection_bounded_len61_tail_exact`、`mp4_first_pcm_selection_bounded_len62_tail_exact`、`mp4_first_pcm_selection_bounded_len63_tail_exact`、`mp4_first_pcm_selection_bounded_len64_tail_exact` とする。runner group は既存 group を変更せず、新規 `mp4-pcm-first-selection-bounded-len57`、`mp4-pcm-first-selection-bounded-len58`、`mp4-pcm-first-selection-bounded-len59`、`mp4-pcm-first-selection-bounded-len60`、`mp4-pcm-first-selection-bounded-len61`、`mp4-pcm-first-selection-bounded-len62`、`mp4-pcm-first-selection-bounded-len63`、`mp4-pcm-first-selection-bounded-len64` とする。測定済み group の member を未測定 extension へ混ぜないためである。

- len N-tail entries: 固定 N 件の `SoundEntry` 配列。positions 0..=N-2 は同一の concrete 非 PCM entry（`format` は既知の PCM fourcc に一致しない `b"zzzz"`、`channels`/`bits`/`sample_rate` は 0、`lpcm_flags`/`pcmc` は `None`）。position N-1 は既存 declaration proof と同じ fixed scalar declaration domain の symbolic entry である。`format: [u8; 4]` は全 bit pattern、`channels`/`bits` は full u16、`sample_rate` は full u32、`lpcm_flags` は presence bit + full u32、`pcmc` は presence bit + full u8 flags/sample size の exact reparameterization である。
- len N-tail len: `N` の singleton exact domain（prefix 長 N のみ）。len ≤ N-1 の入力は scan が positions 0..=N-2 に限られ、first-match position 0..=N-2 / no-match の全振る舞いが既存 proof（len8・len12-tail・len16-tail・len18-tail・len19-tail・len20-tail・len21..=56-tail）の domain に写像できるため、本 proof は len N を所有する。coverage union は oracle・契約を弱めない入力域の分割で維持する。
- len N-tail proof は production `first_pcm_declaration(&entries[..len])` を直接呼ぶ。`entries[len..N]` は slice の外にあり、選択・assertion の対象にならない。
- 8 proof とも fmt/alloc/IO stub、proof-only production 置換、`cfg(kani)` による実装置換は使わない。unwinding assertions は有効のままとし、無効化しない。unwind は scan（高々 57 / 58 / 59 / 60 / 61 / 62 / 63 / 64 iteration）・独立 oracle の prefix 照合 loop（高々 57..=64 iteration）・fixed 4-byte fourcc 比較を覆う structural bound とし、len57-tail は `#[kani::unwind(60)]`、len58-tail は `#[kani::unwind(61)]`、len59-tail は `#[kani::unwind(62)]`、len60-tail は `#[kani::unwind(63)]`、len61-tail は `#[kani::unwind(64)]`、len62-tail は `#[kani::unwind(65)]`、len63-tail は `#[kani::unwind(66)]`、len64-tail は `#[kani::unwind(67)]` とする（tail-window 系の実 iteration 上限 +3 余裕則を踏襲）。bound 不足は unwinding assertion FAILURE として検出される。

独立 oracle は既存 declaration proof の specification-level `expected_pcm_layout` を使う。production `pcm_layout` の分類写像を oracle へ再帰的に呼んで自己証明しない。concrete filler についても同じ oracle を全 position に適用し、filler が実際に非 PCM であることを proof 内で確認する（`Some` を返せば oracle assertion が失敗する）。selection の契約は match で場合分けせず、位置に関する条件として記述する。

- `actual` が `Some((index, entry, layout))` のとき: `index < len`、`layout` が `expected_pcm_layout(&entries[index])` の `Some` 値と一致、`entry` が `entries[index]` と全 field 一致、かつ `0 <= j < index` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（first-match/stop rule）。
- `actual` が `None` のとき: `0 <= j < len` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（no-match exact complement）。

## 4. production への接続条件

1. 全 harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回しない。oracle の first-match 条件は「最初の `Some` 位置」という仕様記述であり、production の `find_map` を再実装するものではない。
2. production `pcm_tracks` と extraction selection は同じ `first_pcm_declaration` を共有する現行構造を維持する。公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
3. 本 slice では新規 parser integration oracle を追加しない。既存 len2/len3 parser oracle は固定長の実 `decode_mp4` 接続を所有し、本 proof の接続条件はそれらを弱めない。長さ 65 以降の parser oracle は別 slice の対象である。
4. production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
5. 本 slice の bounded-length-64 tail proof 群は declaration scan の有限 bound（prefix 長 0..=64、first-match position 56..=63）であり、stsd parser の byte walking、動的 Vec、entry count の任意長性（長さ 65 以上を含む）、sample table/payload extraction の任意長接続を証明しない。

## 5. runner、registry、cost matrix

canonical command は次とする（8 group を個別に実行する）。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len57 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len57 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len58 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len58 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len59 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len59 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len60 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len60 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len61 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len61 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len62 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len62 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len63 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len63 mise run test-formal-kani
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len64 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len64 mise run test-formal-kani
```

設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。Timeout/OOM は Pass にしない。cost 予測は精緻化済み cost model（memory/solver cost は symbolic entry instance 数 = symbolic len case 数 × symbolic position 数に強く支配され、scan iteration 数の寄与は相対的に小さい）に基づく。len49..=56 の post-revert 実測（2035388..2444604 KiB、いずれも symbolic entry instance 1、RSS は len ごとに増加傾向）に対し、本 slice の 8 proof は scan 高々 57..=64 iteration × symbolic entry instance 1 であり、len64 の外挿見積もりは約 2.8〜2.9 GiB で 4 GiB 予算内に収まる設計とする。実測で予算超過または timeout となった場合は、oracle・契約を弱めず len 範囲・symbolic positions・unwind の再分割で対応し、実際の RSS/verdict/時刻を budget 証拠として記録する。

新規 harness は現行 registry にも controlled assurance-pack measurement にも含まれない。したがって現行 controlled pack の wall time へ選択 lane の cost を合算・補間しない。coverage matrix は測定済み member と、今回の未測定 extension を区別する。extension の controlled pack verdict は `NotRun`、selective group だけ実測 cost を記録する。

## 6. mutation plan

primary mutation は production `first_pcm_declaration` の scan を先頭 56 entry へ制限する変更（`sound.iter()` を `sound.iter().take(56)` にする）とする。prefix 長 0..=56 を覆う既存 proof（bounded-length-8 は positions 0..=7、bounded-length-12 tail-window は positions 8..=11、bounded-length-16 tail-window は positions 12..=15、bounded-length-18 tail-window は positions 16..=17、bounded-length-19 tail-window は position 18、bounded-length-20 tail-window は position 19、bounded-length-21..=55 tail-window は positions 20..=54、bounded-length-56 tail-window は position 55 のみを scan する）では、scan 対象が positions 0..=55 に限られるため `.take(56)` は検出できない。本 slice では、len 57..=64 の prefix で positions 56..=63 のいずれかが唯一の PCM declaration の領域が `VERIFICATION:- FAILED` になることを期待する。具体的には len57-tail では `entries[56]` のみが PCM declaration である len 57 の counterexample、len58-tail では `entries[57]` のみ、len59-tail では `entries[58]` のみ、len60-tail では `entries[59]` のみ、len61-tail では `entries[60]` のみ、len62-tail では `entries[61]` のみ、len63-tail では `entries[62]` のみ、len64-tail では `entries[63]` のみが PCM declaration である各 len の counterexample で、full scan は `Some((index, ..))` を返すのに対し mutated scan は positions 0..=55 に PCM がなく `None` を返し、no-match exact complement の `expected[j].is_none()` が破れる。期待は全対象 harness の `VERIFICATION:- FAILED` である。diagnostic-only mutation、runner error、harness compile error、別 proof だけの失敗は検出証拠にしない。

確認後は保存した byte-for-byte copy で完全 revert し、`cmp` と SHA-256 を記録して post-revert canonical lane を再実行する。post-revert evidence を canonical evidence とする。

## 7. 未証明領域

この slice で証明しない residual NotRun scope は次である。

- MP4-PCM-EXTRACT-007 Property 全体の Pass。
- 長さ 65 以上の sample description scan、真の任意長 Vec、動的 entry count の無制限一般化、動的 `Vec<SoundEntry>` 表現上の scan、whole parser symbolic proof。
- C1/C2/C5 の arbitrary-length production connection、caller-loop composition、sample table/payload extraction の任意長接続、multi-chunk table、任意長/大容量 stream。
- parser byte walking、stsd parser completeness、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic。
- f32 NaN sign/payload/quiet bit exactness（Accepted residual、NaN 分類は維持）。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign、Issue close。

## 8. RF還元判定

first PCM selection は AudioLens の partial ingest と MP4 declaration 契約に結び付く。本 slice では Ruviform 側へ還元すべき新規の汎用契約を確定していない。Ruviform 側ファイルや Issue は変更・起票しない。候補が後続で確定した場合は既存 Issue との重複を確認して分離する。
