# MP4 PCM first selection len3 proof の検証境界

対象は Issue #274 の MP4-PCM-EXTRACT-007 C6/parser integration のうち、production `first_pcm_declaration` が所有する固定 3 entry の first PCM selection と、実 `decode_mp4` が 3 番目の sample description を選ぶ接続である。本 slice は parser integration の必要保証を len2 から len3 の finite boundary へ前進させるが、MP4-PCM-EXTRACT-007 全体、動的 entry 数、whole parser symbolic proof の Pass 化ではない。PR では `Refs #274` を使い、Issue を close しない。

base は作業開始時の `892f0fd3`（PR #396 merge 済み `origin/main`）である。既存の fixed 2-entry proof、parser integration oracle、controlled assurance-pack cost matrix を変更で壊さないことを前提とする。

## 1. Property と製品リスク

MP4 の PCM extraction は `soun` track の sample description を declaration order に調べ、最初に PCM layout として認識できる entryを選び、その 1-based description indexを sample table へ渡す。len2 の証明だけでは、先頭 2 件が非 PCM で 3 件目が PCMの列、および 3 件目まで見たときの first-match/stop rule が未証明である。ここを誤ると、2 件目までで走査を打ち切る、compressed/unknown codec を PCMとして選ぶ、または 3 件目の PCM description を飛ばして別 layoutの bytesを解釈する。

この slice が所有する Propertyは次の 2 つである。

1. **MP4-PCM-EXTRACT-007 C6a-len3 fixed 3-entry first selection。** production `first_pcm_declaration` が、固定 3 entry の declaration 列について first-match、skip-first/skip-first-two、no-match complementを exact に実施すること。unsupported capability は declaration selectionを後退させない現行契約は既存 len2 proofが所有し、ここで弱めない。
2. **MP4-PCM-EXTRACT-007 C6b-len3 parser integration oracle。** 実 `decode_mp4` が、先頭 2 件が非 PCMで 3 件目が PCMの sample-description listについて、3 番目の description indexの payloadを選択し、PCM bytes/format/track observationを既存契約どおり返すこと。

C1 table/chunk map、C2 extraction/copy、C3 validation、C4 scalar conversion、C5 ordering/interleaving の保証は既存 proof boundaryに留める。本 slice はそれらを重複して証明しない。

## 2. Kani proof の input domain と harness 数

Kani harness は 1 件、`mp4_first_pcm_selection_len3_bounded_exact` とする。runner group は既存 `mp4-pcm-first-selection` を変更せず、新規 `mp4-pcm-first-selection-len3` とする。len2 group の controlled measurement済み memberを未測定 extensionへ混ぜないためである。

- entries: 固定 3 件の `SoundEntry`。
- 各 entry は既存 declaration proofと同じ fixed scalar declaration domainを取る。`format: [u8; 4]` は全 bit pattern、`channels`/`bits` は full u16、`sample_rate` は full u32、`lpcm_flags` は presence bit + full u32、`pcmc` は presence bit + full u8 flags/sample sizeの exact reparameterizationである。
- `kani::assume` は使わない。fmt/alloc/IO stub、production 置換、proof-only copy、`cfg(kani)` による実装置換は使わない。
- unwind は 3 entry scanと fixed 4-byte fourcc 比較を覆う最小の fixed structural boundとし、unwinding assertionを無効化しない。実装上の初期値は `#[kani::unwind(6)]` とし、不足なら領域を狭めず bound根拠を記録して修正する。

独立 oracle は既存 declaration proofの specification-level `expected_pcm_layout` を使う。production `pcm_layout` の分類写像を oracleへ再帰的に呼んで自己証明しない。oracleは selectionの四場合を明示する。

- entry 0 が PCM declarationなら、後続に関係なく index 0、その entry、その layoutを返す。
- entry 0 が非 PCMで entry 1 が PCM declarationなら、index 1、その entry、その layoutを返す。
- entry 0/1 が非 PCMで entry 2 が PCM declarationなら、index 2、その entry、その layoutを返す。
- 3 件とも PCM declarationでなければ `None`を返す。

この 1 proofは scan orderと stop ruleのみを所有する。`pcm_layout` 自体の全 declaration exactnessは既存 `mp4_pcm_declaration_classification_exact`、capability matrixは既存 `mp4_pcm_capability_width_exact`、len2 scanは既存 `mp4_first_pcm_selection_len2_bounded_exact`が所有する。

## 3. production への接続条件

1. harness は production `first_pcm_declaration` を直接呼ぶ。選択規則を proof内へ複製して実物判定を迂回しない。
2. production `pcm_tracks` と extraction selectionは同じ `first_pcm_declaration` を共有する現行構造を維持する。公開 API、error kind/message、PCM conversion semantics、diagnostics文言は変更しない。
3. parser oracle は testkitが生成した実 byte containerを production `decode_mp4` に入力する。parser を Kani symbolic proofの対象にしない。
4. testkit writerや production parserの semanticは変更しない。既存 `write_mp4_with_entries_and_tables` の複数 entry fixture生成をそのまま使う。
5. len3 proofは declaration scanの finite boundaryであり、stsd parser の byte walking、dynamic Vec、entry count の任意長性、sample table/payload extractionの任意長接続を証明しない。

## 4. parser integration oracle の範囲

`crates/al-media/tests/mp4.rs` に deterministic oracleを 1 件追加し、次を観測する。

- 1 track内の sample descriptionが `[非PCM, 非PCM, PCM]` のとき、parser が 3 番目の PCM declarationを選び、sample tableの description index 3 に対応する payloadだけを decode orderで選ぶ。
- 選択された audio codec/format/channel/rate/sample valuesが独立期待値と一致する。
- 後続 valid PCM trackがある場合は、最初に decodeできた trackで選択が固定され、後続 trackが secondary observationになる。

oracleは選択 track index、PCM bytes/format、metadata、integrity observationの kind/track/reasonを独立に期待値として与える。proptest件数には混ぜない。production observation文言の変更はこの sliceの対象外であり、分類に必要な部分だけを比較する。

## 5. runner、registry、cost matrix

canonical commandは次とする。

```bash
AL_KANI_HARNESS_GROUP=mp4-pcm-first-selection-len3 AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-pcm-first-selection-len3/kani-post-revert mise run test-formal-kani
```

設計予算は 1 proof 600秒以内・peak RSS 4 GiB未満とする。Timeout/OOMは Passにしない。予算超過時は oracleや契約を弱めず、支配要因を Solver/Symex/Compile/Memoryに分類し、NotRunのまま残す。

新規 harnessは PR #396 の controlled assurance-pack measurement（106/106 Pass）に含まれない。したがって現行 controlled packの wall timeへ選択 laneの costを合算・補間しない。coverage matrixは測定済み 106 memberと、今回の未測定 extensionを区別する。extensionの controlled pack verdictは `NotRun`、selective groupだけ実測 costを記録する。validatorは「過去に追加された group名の静的一覧」ではなく、measurement evidenceの selected membersと現行 registryの差分から unmeasured extensionを判定するようにする。これは len2など measurement済み memberを誤って未測定扱いしないための matrix tooling修正である。

## 6. mutation plan

primary mutationは production `first_pcm_declaration` の scanを先頭 2 entryへ制限する変更（例: `.take(2)`）とする。len2 proofだけでは検出できず、len3 proofの `(None, None, Some(_))` 領域が `VERIFICATION:- FAILED` になることを期待する。期待は `mp4-pcm-first-selection-len3` lane exit 1、verdict `fail`、対象 harnessの `VERIFICATION:- FAILED` である。diagnostic-only mutation、runner error、harness compile error、別 proofだけの失敗は検出証拠にしない。

確認後は保存した byte-for-byte copyで完全 revertし、`cmp` と SHA-256を記録して post-revert canonical laneを再実行する。post-revert evidenceを canonical evidenceとする。

## 7. 未証明領域

この sliceで証明しない residual NotRun scopeは次である。

- MP4-PCM-EXTRACT-007 Property全体の Pass。
- len4以降の sample description scan、任意長 Vec、動的 entry 数、whole parser symbolic proof。
- C1/C2/C5 の arbitrary-length production connection、caller-loop composition、allocation/Vec growth、multi-chunk table、任意長/大容量 stream。
- parser byte walking、stsd parser completeness、compressed codec semantics、diagnostics、I/O、allocation、公開 API 全体 no-panic。
- f32 NaN sign/payload/quiet bit exactness（Accepted residual、NaN分類は維持）。
- 新規 harnessを含む controlled assurance-pack cost matrix全体の再測定、runner/Daily tactical redesign、Issue close。

## 8. RF還元判定

first PCM selectionはAudioLensの partial ingestと MP4 declaration契約に結び付く。本 sliceでは Ruviform側へ還元すべき新規の汎用契約を確定していない。Ruviform側ファイルや Issueは変更・起票しない。候補が後続で確定した場合は既存Issueとの重複を確認して分離する。
