# WAV RIFF size/input length proof の検証境界

対象は Issue #274 の WAV-RIFF-002 scalar helper slice である。production `wav_layout` が行う RIFF size field と実ファイル長の整合判定を、production から実際に呼ばれる小さい pure helper へ抽出し、その exact complement を Kani で検証する。本 slice は WAV-RIFF-002 を閉じる最小単位であり、Issue #274 全体、WAV parser 全体、MP4/AVI residual を完了させるものではない。

base は dispatch 時点に fetch した `origin/main` = `19cde3dac6468dd189fe242d533edddfc7dae9e8`（PR #313 merge commit）である。run id は Orca task id `task_a8a59a775071` とする。

## 1. Property と製品リスク

RIFF size field はファイル全体から 8 byte の RIFF header を引いた長さを宣言する。WAVEFORMATEX header まで含む最小長は 12 byte なので、この判定は `file_len >= 12` を前提条件として扱う。受理すべき入力を拒否すると正常な WAV を読めず、拒否すべき不一致を受理すると以後の chunk scan が宣言長と実長のずれた入力を正しい容器として扱う危険がある。

この Property は header の 2 scalar だけで決まり、I/O、chunk scan、fmt/data semantics、PCM decode、diagnostic 文言とは独立である。したがって検証粒度は parser whole-call ではなく production pure helper の scalar arithmetic とする。

## 2. production seam と True to the Code

production `wav_layout` は先頭 12 byte を読み、`RIFF`/`WAVE` signature を確認した後で、4..8 byte目の little-endian `u32` を RIFF size として解釈する。本 slice では次の private pure helper を production code 内に置き、`wav_layout` がその戻り値を使って既存と同じ `MediaError::malformed("RIFF size does not match file length")` を返す構成にする。

```text
riff_size_matches_file_len(riff_size: u32, file_len: u64) -> bool
```

helper は signature 検査、file length の取得、chunk scan、fmt/data presence、PCM decode、diagnostic formatting を持たない。`cfg(kani)` だけの複製 model、proof-only production 置換、production semantics を変える stub は使わない。proof はこの helper を直接呼ぶため、proof 対象と production 対象の同一性は call graph 上の直接利用で確認する。

## 3. harness 数と input domain

harness は 1 件だけとする。

- `wav_riff_size_file_len_exact`

input domain は次の全 symbolic scalar domainである。

- `riff_size`: full `u32`
- `file_len`: full `u64`

`kani::assume` は置かない。入力領域分割、符号付き/符号なし分割、代表値への narrowing、unwind bound は不要である。反復、Vec、I/O、allocation、formatting を含まないため `#[kani::unwind]` も追加しない。unwinding assertions は無効化せず、`prove_safety_only` にしない。

## 4. oracle と exact complement

independent oracle は production の短絡評価をそのまま写さず、次の三分解で判定する。

1. `file_len < 12` なら必ず reject。
2. `file_len >= 12` では `payload_len = file_len - 8` が安全に構成できる。
3. accept は `u64::from(riff_size) == payload_len` のときだけであり、それ以外は reject。

proof は actual/expected equality に加えて、accept 側では `file_len >= 12` と `riff_size == file_len - 8` を確認し、reject 側では `file_len < 12` または size mismatch の complement を確認する。`u32` から `u64` への widening は losslessであり、accept 時の `file_len - 8` は `u32::MAX` を超えないことも確認する。helper 呼出し自体に arithmetic underflow/overflow がないことは Kani の標準 assertion で検出する。

## 5. mutation plan

primary mutation は production helper の equality を壊す変更とする。候補は次のいずれか1件で、実際に適用した内容は actions/ledger に記録する。

- `==` を `!=` へ変える。
- minimum length `12` を変える。
- subtraction offset `8` を変える。

期待結果は `wav-riff` lane exit 1、runner verdict `fail`、少なくとも `wav_riff_size_file_len_exact` の raw log が `VERIFICATION:- FAILED` であることである。diagnostic-only mutation、runner error、compile error は検出証拠にしない。確認後は保存した byte-for-byte copy で完全 revert し、SHA256/cmp を記録して canonical lane を再実行する。

## 6. production integration と未証明領域

proof が示すのは helper input domain 全域での accept/reject exact complement、checked subtraction の underflow 安全性、accept 時の size equality、reject 時の complement である。production `wav_layout` が実際に同じ helperを呼ぶこと、既存の error kind/message が変わらないことは、コード review、対象 crate の regression test、既存 `rejects_inconsistent_riff_size` test で補完する。

この slice で証明しない残余領域は次である。

- signature 検査、12 byte read、seek/read failure、実ファイル streaming reader 全経路。
- chunk boundary/scan、fmt/data chunk presence/order/semantics、PCM layout/conversion/decode。
- diagnostic 文言の symbolic proof、formatting、allocation、I/O。
- `decode_wav`、`wav_frame_count`、`read_wav_range` を含む公開 API 全体 no-panic。
- dynamic arbitrary length parser integration、writer round-trip、mutation/truncation 全般。
- WAV-FMT-005、WAV-PCM-LAYOUT-006、WAV-PCM-CONV-007、WAV-WRITER-009、MP4/AVI residual。

local proof Pass をこれらの未証明領域や公開 API 全体 no-panic へ転用しない。

## 7. runner group と予算

runner には `wav-riff` group を追加し、1 proof `wav_riff_size_file_len_exact` を登録する。registry 総数は 69 件、canonical local proof は 50 件、legacy inventory は 19 件のままとする。coverage matrix、validator、`mise.toml`、formal spec、verify skill の件数・group名・再実行方法をこの構成へ同期する。

目標予算は matrix の WAV-RIFF-002 行どおり 1 proof 5 分以内・peak RSS 4 GiB 未満とし、少なくとも共通予算の 10 分以内・4 GiB 未満を満たす。選択再実行は 1 proof なので実用上 5 分以内を期待する。timeout、resource abort、environment missing は Pass にしない。scalar proofで予算を超える場合は入力や oracle を弱めず、Required NotRun evidenceとして止めて Coordinator へ報告する。

## 8. 検証レーン

Required verification は次である。

- `mise run fmt`
- `mise run check al-media`
- `mise run lint al-media`
- `mise run test al-media`
- `mise run test-formal`
- `AL_KANI_HARNESS_GROUP=wav-riff AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-riff-proof/kani-canonical mise run test-formal-kani`
- production mutation 後の `AL_KANI_HARNESS_GROUP=wav-riff AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-wav-riff-proof/kani-mutation mise run test-formal-kani`（fail を期待）
- 完全 revert 後の canonical lane 再実行
- 近傍 regression として `wav-chunk-scan` と `wav-range`
- `mise exec -- node --check tools/run-formal-kani.mjs`
- `mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs`
- `mise exec -- prek run --all-files`

`mise run test-formal-kani` が正規実行入口である。cargo 単独実行は canonical evidence にしない。

## 9. 実測に基づく boundary 確定

2026-11-30 の canonical lane は post-revert 条件で 1/1 proof Pass、5.867 秒、max RSS 257712 KiB だった。初回 pre-mutation lane も 1/1 proof Pass、8.795 秒、max RSS 311532 KiB だった。どちらも 1 proof 5 分以内・4 GiB 未満の目標を満たす。raw log は `VERIFICATION:- SUCCESSFUL` を示し、timeout ではない。

mutation lane では、production helper の subtraction offset を `8` から `7` へ変えた変更を `wav_riff_size_file_len_exact` が `VERIFICATION:- FAILED` で検出した。lane exit は 1、runner verdict は fail、6.101 秒、max RSS 258132 KiB だった。revert は byte-for-byte copy で行い、SHA256 `72bd87a8d00e8d63e3359466a9ddf52d6fbe1bf74e5aee4817b9407cdeb6df0b` が pre/post で一致し、cmp exit 0 を確認した。

近傍 regression は `wav-chunk-scan` が 2/2 Pass・16.425 秒・max RSS 328900 KiB、`wav-range` が 2/2 Pass・18.745 秒・max RSS 313952 KiB だった。これらは本 slice の新規保証ではなく、helper extraction が既存 proof 境界を壊していないことの確認である。
