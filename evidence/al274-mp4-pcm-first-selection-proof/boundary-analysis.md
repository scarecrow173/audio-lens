# MP4 PCM first selection proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 C6 のうち、production `first_pcm_declaration` が所有する固定 2 entry の first PCM selection と、実 `decode_mp4` parser integration の選択規則である。本 slice は MP4-PCM-EXTRACT-007 全体や Issue #274 全体の Pass 化ではない。PR では `Refs #274` を使い、Issue を close しない。

base は作業開始時の `78b7ced147550d2ee1e0791a966d69b81941037c`（PR #339 merge 済みの branch head）である。MP4-TABLE-005 residual slice は ancestor として取り込まれている。

## 1. Property と製品リスク

MP4 の PCM extraction は `soun` track の sample description を declaration order に調べ、最初に PCM layout として認識できる entry を選ぶ。ここを誤ると、compressed/unknown codec を PCM として選ぶ、先頭の PCM entry を飛ばして別 description の byte layout を使う、unsupported width の PCM entry を後続 description で置き換えてしまう、または最初に復号できた track の後で別 track を選び直す。結果として PCM の endianness、width、channel、sample stream、partial ingest observation が変わる。

この slice が所有する Property は次の 2 つである。

1. **MP4-PCM-EXTRACT-007 C6a fixed 2-entry first selection。** production `first_pcm_declaration` が、固定 2 entry の declaration 列について first-match、skip-first、no-match complement を exact に実施し、最初の PCM layout が unsupported width であっても declaration 選択から外さないこと。
2. **MP4-PCM-EXTRACT-007 C6b parser integration oracle。** 実 `decode_mp4` が、複数 track/description、非 PCM から PCM への fallback、unsupported width/mid-sample 後の後続 track 選択、空 PCM の最初の `Ok` での選択固定、secondary `soun` observation、欠損 table と構造破損の分類を既存契約どおりに行うこと。

C1 table/chunk map、C2 extraction/copy、C3 validation、C4 scalar conversion、C5 ordering/interleaving の保証は既存 proof boundary に留める。本 slice はそれらを重複して証明しない。

## 2. Kani proof の input domain と harness 数

Kani harness は 1 件、`mp4_first_pcm_selection_len2_bounded_exact` とする。

- entries: 固定 2 件の `SoundEntry`。
- 各 entry は既存 declaration proof と同じ fixed scalar declaration domain を取る。`format: [u8; 4]` は全 bit pattern、`channels`/`bits` は full u16、`sample_rate` は full u32、`lpcm_flags` は presence bit + full u32、`pcmc` は presence bit + full u8 flags/sample size の exact reparameterizationである。
- `kani::assume` は使わない。fmt/alloc/IO stub、production 置換、proof-only copy、`cfg(kani)` による実装置換は使わない。
- `#[kani::unwind(5)]` は 2 entry scan と fixed 4-byte fourcc 比較の builtin 展開を同時に覆う fixed structural bound とする。unwinding assertion を無効化しない。

独立 oracle は既存 declaration proof の specification-level `expected_pcm_layout` を使い、production `pcm_layout` の分類写像を production implementation から再帰的に呼んで自己証明しない。oracle は selection の三場合を明示する。

- entry 0 が PCM declaration なら、entry 1 に関係なく index 0、その entry、その layout を返す。
- entry 0 が PCM declaration でなく entry 1 が PCM declaration なら、index 1、その entry、その layoutを返す。
- 両方とも PCM declaration でなければ `None` を返す。

さらに entry 0 の PCM layout が capability unsupported（zero channels/sample rateまたは unsupported width）でも、declaration selection が index 0を返すことを確認する。capability 判定の独立 oracle は既存 width matrix と zero gate に従う。これは「unsupported でも最初の PCM declaration を選ぶ」現行契約の保存であり、capability/probe がその entryを decodable とみなすことを意味しない。

この 1 proof は scan order と stop rule のみを所有する。`pcm_layout` 自体の全 declaration exactness は既存 `mp4_pcm_declaration_classification_exact`、capability matrix は既存 `mp4_pcm_capability_width_exact` が所有する。

## 3. production への接続条件

1. harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof 内へ複製して実物判定を迂回しない。
2. production `pcm_tracks` と extraction selection は同じ `first_pcm_declaration` を共有する現行構造を維持する。公開 API、error kind/message、PCM conversion semantics、diagnostics 文言は変更しない。
3. parser oracle は testkit が生成した実 byte container を production `decode_mp4` に入力する。parser を Kani symbolic proof の対象にしない。
4. testkit 側の writer 拡張は、複数 sample-description entry と sample-table box emission を明示する test fixture 生成だけに使う。production parser の semantic や既存 `write_mp4` の既定出力は変えない。
5. production seam の抽出が必要になった場合は behavior-preserving に限る。現時点では `first_pcm_declaration` が既に pure seam なので production 変更は不要と判断する。

## 4. parser integration oracle の範囲

`crates/al-media/tests/mp4.rs` に deterministic oracle を追加し、少なくとも次を観測する。

- 1 track 内の複数 sample descriptionで、先頭が非 PCM、後続が PCMのとき、後続 description indexの payloadが選ばれる。
- 先頭 PCM description が unsupported widthでも、同じ track の後続 PCM descriptionへ切り替えず、decode failure observation のあと次の trackへ進む。
- mid-sample の PCM trackのあと、後続の valid PCM trackが選ばれる。
- 有効な空 PCM streamを最初に `Ok` した trackで選択を固定し、後続 valid PCM trackは secondary observationになる。
- compressed/unsupported only の `soun` は capability observationになり、`audio` は `None` でも `decode_mp4` 自体は失敗しない。
- sample-table box がすべて欠損した PCM trackは observationで、次の valid PCM trackへ進む。
- incomplete/corrupt sample table は structural `Malformed` として `decode_mp4` を失敗させ、後続 track fallbackの対象にしない。

oracleは選択 track index、PCM bytes/format、metadata、integrity observation の kind/track/reason、または top-level error classificationを独立に期待値として与える。production observation文言の変更はこの sliceの対象外であり、分類に必要な部分だけを比較する。

## 5. runner、registry、cost

runner に `mp4-pcm-first-selection` group を追加し、上記 1 proofを選択する。実装後の registry は canonical 100 件、local proof 81 件、legacy inventory 19 件となる。PR #339 で未同期だった `mise.toml`、`.agents/skills/verify-audio-lens/SKILL.md`、`docs/knowledge/formal-verification.md` の 90/71 記述は、まず現行の 99/80 へ合わせ、さらに本 slice追加後の 100/81へ同期する。`mp4-table-time` と `mp4-table-finite-shape` の group 記述も現行 runnerへ合わせる。

canonical command は次とする。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-proof/kani-canonical mise run test-formal-kani
```

設計予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満とする。Timeout/OOM は Pass にしない。予算超過時は oracleや契約を弱めず、entry class decompositionなどの boundary 再評価を evidence に記録する。

## 6. mutation plan

primary mutation は production `first_pcm_declaration` の scan orderを反転するか、先頭 entryを skipする変更とする。期待は `mp4-pcm-first-selection` lane exit 1、verdict `fail`、対象 harnessの `VERIFICATION:- FAILED` である。diagnostic-only mutation、runner error、harness compile error、別 proofだけの失敗は検出証拠にしない。

確認後は保存した byte-for-byte copyで完全 revertし、`cmp` と SHA-256を記録して post-revert canonical laneを再実行する。post-revert evidenceを canonical evidenceとする。

## 7. 未証明領域

この sliceで証明しない residual NotRun scopeは次である。

- MP4-PCM-EXTRACT-007 Property 全体の Pass。
- len3以降の sample description scan、任意長 Vec、動的 entry 数、multi-chunk table、whole parser symbolic proof。
- C1/C2/C5 direct expansion、4+ entries/copy stream、任意長/大容量 stream。
- parser byte walking、stsd parser completeness、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic。
- f32 NaN sign/payload/quiet bit exactness（Accepted residual、NaN 分類は維持）。
- cost matrix assurance-pack 実測、runner/Daily tactical redesign、Issue close。

## 8. RF 還元判定

first PCM selectionはAudioLensの partial ingestと MP4 declaration契約に結び付く。現時点では Ruviform側へ還元すべき新規の汎用契約を確定していない。Ruviform側ファイルや Issue は変更・起票しない。候補が後続で確定した場合は既存Issueとの重複を確認して分離する。
