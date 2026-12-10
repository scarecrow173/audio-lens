# MP4 PCM first selection bounded-length-8 proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 C6/parser integration のうち、production `first_pcm_declaration` が所有する sample-description scan の prefix 長 0..=8 全域と、独立 oracle による first-match/stop rule/exact complement の検査である。本 slice は fixed-array の bounded-length-6 proof（prefix 長 0..=6）が覆えなかった長さ 7・8 の frontier を一つの bounded proof として覆うが、MP4-PCM-EXTRACT-007 全体、長さ 9 以上の scan、動的 Vec、whole parser symbolic proof の Pass 化ではない。PR では `Refs #274` を使い、Issue を close しない。

base は作業開始時の `origin/main`（PR #405 merge 済み、`09dd6a9c`）である。既存の fixed 2-entry / fixed 3-entry / bounded-length / bounded-length-6 proof、parser integration oracle、controlled assurance-pack cost matrix を変更で壊さないことを前提とする。

## 1. Property と製品リスク

MP4 の PCM extraction は `soun` track の sample description を declaration order に調べ、最初に PCM layout として認識できる entry を選び、その 1-based description index を sample table へ渡す。bounded-length-6 proof は prefix 長 0..=6 の scan を検証したが、長さ 7・8 は未検証であり、prefix 長を個別に伸ばす方式では「len9 以降」が構造的に残り続ける。

この slice が所有する Property は次の 1 つである。

1. **MP4-PCM-EXTRACT-007 C6-bounded-length-8 first PCM selection。** production `first_pcm_declaration` が、固定 8 entry の symbolic declaration domain の任意 prefix（長さ 0..=8）について、declaration order の最初の PCM declaration を index・entry・layout ごと返すこと、全 entry が非 PCM のとき `None` を返すことを、独立 oracle と照合して検査する。

`pcm_layout` 自体の全 declaration exactness は既存 `mp4_pcm_declaration_classification_exact`、capability matrix は既存 `mp4_pcm_capability_width_exact`、fixed/bounded 長 proof は既存 len2/len3/bounded-len/bounded-len6 proof が所有する。本 slice はそれらを置き換えず、prefix 長方向の bounded 一般化として追加する。C1 table/chunk map、C2 extraction/copy、C3 validation、C4 scalar conversion、C5 ordering/interleaving の保証は既存 proof boundary に留め、重複して証明しない。

## 2. Kani proof の input domain と harness 数

Kani harness は 1 件、`mp4_first_pcm_selection_bounded_len8_exact` とする。runner group は既存 `mp4-pcm-first-selection` / `mp4-pcm-first-selection-len3` / `mp4-pcm-first-selection-bounded-len` / `mp4-pcm-first-selection-bounded-len6` を変更せず、新規 `mp4-pcm-first-selection-bounded-len8` とする。測定済み group の member を未測定 extension へ混ぜないためである。

- entries: 固定 8 件の `SoundEntry` 配列。各 entry は既存 declaration proof と同じ fixed scalar declaration domain を取る。`format: [u8; 4]` は全 bit pattern、`channels`/`bits` は full u16、`sample_rate` は full u32、`lpcm_flags` は presence bit + full u32、`pcmc` は presence bit + full u8 flags/sample size の exact reparameterization である。
- len: `usize::from(kani::any::<u8>() % 9)` による exact reparameterization で 0..=8 の全 prefix 長を覆う。input narrowing `kani::assume` は置かない。剰余による再パラメータ化は値域を狭めるのではなく、宣言した bound 0..=8 の各長さへ到達可能な全射である。
- proof は production `first_pcm_declaration(&entries[..len])` を直接呼ぶ。`entries[len..8]` は slice の外にあり、選択・assertion の対象にならない。
- fmt/alloc/IO stub、proof-only production 置換、`cfg(kani)` による実装置換は使わない。unwinding assertions は有効のままとし、無効化しない。unwind は symbolic length の scan（高々 8 iteration）・独立 oracle の prefix 照合 loop（高々 8 iteration）・fixed 4-byte fourcc 比較を覆う structural bound とし、実装上の初期値は `#[kani::unwind(18)]` とする。不足があれば領域を狭めず bound 根拠を記録して修正する。

独立 oracle は既存 declaration proof の specification-level `expected_pcm_layout` を使う。production `pcm_layout` の分類写像を oracle へ再帰的に呼んで自己証明しない。selection の契約は match で場合分けせず、位置に関する条件として記述する。

- `actual` が `Some((index, entry, layout))` のとき: `index < len`、`layout` が `expected_pcm_layout(&entries[index])` の `Some` 値と一致、`entry` が `entries[index]` と全 field 一致、かつ `0 <= j < index` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（first-match/stop rule）。
- `actual` が `None` のとき: `0 <= j < len` の全 `j` で `expected_pcm_layout(&entries[j])` が `None`（no-match exact complement）。
- 長さ 0 の prefix は空 slice であり、`None` と全称条件の空真で覆う。

この 1 proof は scan order と stop rule のみを所有する。`pcm_layout` 自体の全 declaration exactness は既存 `mp4_pcm_declaration_classification_exact`、capability matrix は既存 `mp4_pcm_capability_width_exact`、fixed/bounded 長 proof は既存 len2/len3/bounded-len/bounded-len6 proof が所有する。

## 3. production への接続条件

1. harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回しない。oracle の first-match 条件は「最初の `Some` 位置」という仕様記述であり、production の `find_map` を再実装するものではない。
2. production `pcm_tracks` と extraction selection は同じ `first_pcm_declaration` を共有する現行構造を維持する。公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
3. 本 slice では新規 parser integration oracle を追加しない。既存 len2/len3 parser oracle は固定長の実 `decode_mp4` 接続を所有し、本 proof の接続条件はそれらを弱めない。長さ 9 以降の parser oracle は別 slice の対象である。
4. production semantic、公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
5. bounded-length-8 proof は declaration scan の有限 bound（prefix 長 0..=8）であり、stsd parser の byte walking、動的 Vec、entry count の任意長性（長さ 9 以上を含む）、sample table/payload extraction の任意長接続を証明しない。

## 4. runner、registry、cost matrix

canonical command は次とする。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-bounded-len8 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-bounded-len8/kani-post-revert mise run test-formal-kani
```

設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。Timeout/OOM は Pass にしない。予算超過時は oracle や契約を弱めず、支配要因を Solver/Symex/Compile/Memory に分類し、bound を下げて再測定するか NotRun のまま残す。bounded-length-6 slice で動的 `Vec<SoundEntry>` 入力・unwind 20・bound 8 の組合せは peak RSS が 4 GiB 予算を超過した記録があり、本 slice は fixed-array の proven pattern を bound 8 へ拡張する（allocation/Vec growth は別 slice の対象として残す）。

新規 harness は PR #396 の controlled assurance-pack measurement（当時 106 member）にも bounded-len/bounded-len6 追加後の registry にも含まれない。したがって現行 controlled pack の wall time へ選択 lane の cost を合算・補間しない。coverage matrix は測定済み member と、今回の未測定 extension を区別する。extension の controlled pack verdict は `NotRun`、selective group だけ実測 cost を記録する。

## 5. mutation plan

primary mutation は production `first_pcm_declaration` の scan を先頭 7 entry へ制限する変更（`sound.iter()` を `sound.iter().take(7)` にする）とする。prefix 長 0..=6 を覆う bounded-length-6 proof では `take(7)` が全 prefix を包含するため検出できないが、本 proof の長さ 8 prefix で `entries[7]` が唯一の PCM declaration の領域が `VERIFICATION:- FAILED` になることを期待する。具体的には長さ 8 の prefix で末尾 `entries[7]` にのみ PCM declaration がある counterexample で、full scan は `Some((7, ..))` を返すのに対し mutated scan は `None` を返し、no-match exact complement の `expected[7].is_none()` が破れる。期待は `mp4-pcm-first-selection-bounded-len8` lane exit 1、verdict `fail`、対象 harness の `VERIFICATION:- FAILED` である。diagnostic-only mutation、runner error、harness compile error、別 proof だけの失敗は検出証拠にしない。

確認後は保存した byte-for-byte copy で完全 revert し、`cmp` と SHA-256 を記録して post-revert canonical lane を再実行する。post-revert evidence を canonical evidence とする。

## 6. 未証明領域

この slice で証明しない residual NotRun scope は次である。

- MP4-PCM-EXTRACT-007 Property 全体の Pass。
- 長さ 9 以上の sample description scan、真の任意長 Vec、動的 entry count の無制限一般化、動的 `Vec<SoundEntry>` 表現上の scan、whole parser symbolic proof。
- C1/C2/C5 の arbitrary-length production connection、caller-loop composition、sample table/payload extraction の任意長接続、multi-chunk table、任意長/大容量 stream。
- parser byte walking、stsd parser completeness、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic。
- f32 NaN sign/payload/quiet bit exactness（Accepted residual、NaN 分類は維持）。
- 新規 harness を含む controlled assurance-pack cost matrix 全体の再測定、runner/Daily tactical redesign、Issue close。

## 7. RF還元判定

first PCM selection は AudioLens の partial ingest と MP4 declaration 契約に結び付く。本 slice では Ruviform 側へ還元すべき新規の汎用契約を確定していない。Ruviform 側ファイルや Issue は変更・起票しない。候補が後続で確定した場合は既存 Issue との重複を確認して分離する。
