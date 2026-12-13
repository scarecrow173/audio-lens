# 検証結果: WAV decode_samples bounded length reject-path

基点は `origin/main`（作業開始時 HEAD `dad93ac9`、PR #448 merge
後）。検証対象 SHA は implementation/proof commit
（`test(formal)` commit）であり、evidence commit は logs・audit
metadata・参照のみを追加する。audit manifest は evidence artifact の
canonical committed blob bytes を SHA-256 で束縛し、exact final PR
head は push 後に PR 本文へ記録する（commit は自身の commit id を
含められないため）。

[境界分析](boundary-analysis.md)（PR #448 で merge 済みの second
boundary analysis が固定した次 slice）を実装前に確定した。対象は
WAV `decode_samples` の bounded symbolic data length 導入で、
mono Ok-path 6 proof + multi-frame_bytes reject-path 1 proof が
当初案だったが、analysis §4/§5 の mandatory canary ladder
（`AL_KANI_HARNESSES` 先行・K shrink 12→10→9・破たん時
reject-only fallback・判断の証拠化）に従い、Ok-path を
measured-infeasible として除外し reject-path 1 proof に縮退した。
新 group `wav-decode-bounded-length`（1 proof）として追加し、
canonical harness 数は 246→247、canonical local は 227→228 に
増える。

## Runtime Verification

Windows x64 / MINGW64、rustc 1.99.0、mise 2026.11.2 で実行した。
生ログは `normal-verification.log` に集約した。

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `mise run fmt` | 0 | Pass |
| `mise run check al-media` | 0 | Pass |
| `mise run lint al-media` | 0 | Pass |
| `mise run test al-media` | 0 | Pass。lib 151 件を含む全対象テスト |
| `mise run test-formal` | 0 | Pass。formal_containers 8・formal_wav 11・pcm_nan_classification 3 |
| `mise exec -- node --check tools/run-formal-kani.mjs` | 0 | Pass（`nodecheck-runner.log`） |
| `mise run measure-formal-cost-smoke` | 0 | Pass（print-plan のみで Kani 実行なし、`cost-smoke.log`、errors 空） |
| `mise exec -- prek run --all-files` | 0 | Pass（初回は selective-closure 再生成 log と generated matrix の trailing whitespace/EOF/biome hook が修正し、再実行で全 hook Pass。`prek.log` は最終 Pass run） |

## Formal Verification

Ubuntu / WSL2、Kani Rust Verifier 0.68.0、CBMC 6.11.0 で実行した。
runner は Windows 側 `mise run test-formal-kani` が WSL mirror 内で
実行する。`KANI_JOBS=1`（runner は harness を逐次実行）、
`AL_KANI_TIMEOUT_MS=600000`、unwinding assertions を無効化する
runner flag はなく、proof の `#[kani::unwind(40)]`、loop bound、
`kani::assume`、fmt/alloc/IO stub は先行 slice と同系統。
proof は production `decode_samples` を concrete fmt +
concrete zero storage（reject path は payload byte を読まず
`is_multiple_of` guard で early return するため content の
symbolic 化は不要）で直接呼び、`channels{1,2,3} × 全 6
SYMBOLIC_SUPPORTED_LAYOUTS` の 18 組合せについて
`len = frame_bytes + 1`（frame boundary 直後の最小非整列長・
storage bound 内）の concrete 長で Malformed
`"data chunk ends mid-frame"` を返すことを照合する。
`frame_bytes == 1`（channels=1 × width=1 の 1 組合せ）は拒否長を
持たないため early return で除外する（後述の vacuity 根因を
参照）。channels/frames/sample_rate/block_align/format_tag は
concrete、data content は concrete zero、len は concrete。

### Canary ladder と measured-infeasible 判定（analysis §5 準拠）

当初案の mono Ok-path（symbolic bounded sample count
`count∈[0,K]` の decode → symbolic Vec len → symbolic trip
decode → oracle 照合）を heaviest layout（width24）で canary した。

| lane | 対象 | 結果 |
| --- | --- | --- |
| `kani-canary-k12` | width24, K=12 | SIGTERM timeout 600154 ms。cbmc RSS 実測約 22〜29 GiB |
| `kani-canary-k10` | width24, K=10 + reject | width24 SIGTERM 600014 ms。reject PASS 51 s / 941472 KiB |
| `kani-canary-k9` | width24, K=9 | SIGTERM 600016 ms |
| `kani-canary-k9w` | width24+width8, K=9（per-width storage） | width24 timeout。width8 exit=1 at 556886 ms（約 4 分で約 26 GiB RSS に達し未完了） |

K=12→10→9 の shrink ladder と per-width storage 縮小の両方で
600 s / 4 GiB budget を大きく超過したため、analysis §4.3 の
fallback 規則どおり Ok-path を measured-infeasible として除外し、
reject-path のみへ縮退した。reject-path canary 自体は 51 s /
941472 KiB で大きな headroom があった。

reject-path 側でも symbolic bounded len
（`kani::any::<u8>() % (storage.len()+1)` +
`assume(len % frame_bytes != 0)`）を試したが、symbolic slice
length が pointer offset を symbolic 化するため solver cost が
支配的となり、channels=3 の 6 call 構成でも約 2.8〜2.7 GiB /
4 分超で kill された（`kani-debug-ch3conc`、`kani-debug-len13`）。
domain を `len % 13`（len≤12）へ縮めても同様に爆発したため、
symbolic bounded len は本環境では infeasible と実測し、
`len = frame_bytes + 1` の concrete 代表長へ縮退した。reject
guard `is_multiple_of(len, frame_bytes)` は非倍数を一様に
扱うため、remainder 値の違いは同一 code path であり、
concrete 代表長で reject contract を実証する。symbolic len
全域・Ok-path・channels≥4 は `coverage-matrix` の
`unproven_scope` に残件として記録する。

### Vacuity 根因の特定と修正（実測 bisection）

初期の proof 形状では reason assert
`assert_eq!(reason, "data chunk ends mid-frame")` が
**全構成で UNREACHABLE** を報告し、proof が vacuous（mutated
文字列を検出できない）だった。`kani-debug-*`・`kani-mutation-v*`
の実測 bisectionで以下を切り分けた。

- symbolic storage / symbolic len / channels loop / closure /
  array-iter / concrete storage / concrete len / unwind(80) /
  flat CASES など形状を変えても arm は到達しなかった。
- `channels=3` 固定の 6 call 構成では arm が到達し mutated
  文字列を FAILED で検出した（`kani-debug-ch3`）。
- 根因: `frame_bytes == 1` の組合せで
  `kani::assume(len % frame_bytes != 0)` が `assume(false)`
  となり、**逐次 path 全体を kill** する。loop は逐次展開
  されるため、fb=1 の case が先に来るとそれ以降の全
  (layout, channels) case が unreachable になり、
  Malformed arm が一度も実行されない。最初の
  (layout0=width1, channels=1) がまさに fb=1 であり、
  18 call 構成では全 case が poison されていた。
- 修正: helper `check_decode_samples_len_reject_bounded` で
  `frame_bytes == 1` を assume の前に early return する。
  fb=1 は全長が倍数となり拒否長が存在しないため、除外は
  coverage 的にも正しい（analysis も vacuous と明記）。
- 修正後は単一 proof のまま channels{1,2,3}×6 layout の
  18 組合せ（17 拒否 case + fb=1 除外）が全て reachable
  となり、mutated guard/文字列の両 mutation を検出した。

### Required proof group

コマンド:

```bash
AL_KANI_HARNESSES=wav_decode_samples_len_reject_bounded_exact AL_KANI_LOG_DIR=evidence/al274-wav-decode-bounded-length/kani-post-revert mise run test-formal-kani
```

| lane | verdict | harness | elapsed | max RSS |
| --- | --- | --- | ---: | ---: |
| pre-mutation（最終 bytes 確認） | pass | 1 proof | 37355 ms | 694960 KiB |
| mutation（frame-align guard） | fail（期待どおり） | FAILED | 17250 ms | 676340 KiB |
| mutation（reason literal、診断用） | fail（期待どおり） | FAILED | 20412 ms | 768740 KiB |
| post-revert canonical | pass | 1 proof | 43934 ms | 677992 KiB |

post-revert canonical lane の verdict は
`kani-post-revert/verdict.json`、raw log は
`kani-post-revert/kani-wav_decode_samples_len_reject_bounded_exact.txt`
に `VERIFICATION:- SUCCESSFUL` がある。設計予算の 1 proof
600 秒以内・4 GiB 未満を満たす（最大 RSS 677992 KiB ≈ 0.65 GiB
で budget の約 16%、最長 43934 ms で budget の約 7%）。
pre-mutation run では reason assert が SUCCESS（reachable）
であることを確認し、proof が vacuous でないことを実測した。

## Mutation detection と byte-for-byte revert

semantic mutation として、production `decode_samples` の
frame alignment guard の除数を `frame_bytes` から `1` へ
変異させた（`is_multiple_of` が恒真となり mid-frame 拒否が
消える、`mutation-frame-align-guard.diff`）。

- mutation lane: exit 1、lane verdict `fail`。
- `wav_decode_samples_len_reject_bounded_exact` が
  `VERIFICATION:- FAILED`。guard bypass で
  `decode_samples` が misaligned len に対し `Ok` を返すため
  `expect_err` が panic（`std::result::unwrap_failed`）。
- mutation raw log: `kani-mutation-guard/`。
- 補助的に reason literal を `"data chunk ends mid-frame!"`
  へ変異させた診断 lane（`kani-mutation-single18/`）でも
  reason assert の `Status: FAILURE` で検出され、Malformed
  arm と文字列照合が live であることを確認した。
- 復元: pre-mutation backup から byte-for-byte 復元し、
  `revert-check.txt` が pre-mutation/mutated/post-revert の
  wav.rs sha256 を記録する（pre-mutation = post-revert =
  `9ae73eaf02a958ab289e0c2fcee072a1bdd5af5f6e4c9234f056c56f21854c73`、
  mutated = `051ee132bed421725b69420d448deac3a6d20fbc469abde46a0c11530b55c802`）。
  `wav.rs.pre-mutation-final` は検証済み復元 bytes を保存する。
  revert 後の bytes は fmt-clean で変更を受けておらず、
  post-revert canonical lane がこの bytes をそのまま検証した。
  最終 commit 対象 source の sha256 は
  `tested-source-sha256.txt` に記録する。

post-revert canonical lane は上表のとおり Pass に戻った。

## Production seam と保証範囲

proof harness は production `decode_samples` を concrete fmt +
concrete zero storage で直接呼び、frame alignment guard の
reject contract（非整列長 → Malformed
`"data chunk ends mid-frame"`）を 18 組合せで照合する。
scalar per-sample 変換 semantics は既存
`wav-pcm-conversion`/`wav-pcm-float-conversion` proof 群が、
stereo 2 frame の stream-order は `wav-pcm-stream-order` が、
product≤4 の shape enum は `wav-decode-shape-enum` が、
product 5..=6 は `wav-decode-shape-enum-wide`、product 7..=8 は
`wav-decode-shape-enum-wider` が、mid-frame fault の 1 case は
同 group の fault proof が所有する。本 group は bounded length
reject-path を所有する。

証明範囲は channels{1,2,3} × 6 concrete layout（u8/s16/s24/
s32/f32/f64）× `len = frame_bytes + 1` の concrete 非整列長
（frame_bytes==1 を除く 17 拒否 case）のみに限る。
mono Ok-path の symbolic bounded sample count decode・
symbolic bounded len 全域（`len∈[0,storage.len()]` の任意
非整列長）・channels≥2 の arbitrary length Ok-path・
channels×frames>8 の shape への一般化・fmt 全 bit pattern・
symbolic fmt field・整列長側の受理→decode 合成・data byte の
全 256 値 domain・parser whole-call・writer/round-trip・
diagnostics・I/O・allocation・公開 API 全体 no-panic は
証明していない。WAV-PCM-CONV-007 Property overall は
引き続き Required/NotRun である。

## Cost comparison

本 group の post-revert canonical は 43934 ms /
max observed RSS 677992 KiB（約 0.65 GiB）。reject-path は
`is_multiple_of` guard で early return するため decode loop・
Vec 確保を通らず、cost は 18 組合せの `sample_layout` 検証と
String reason の memcmp 照合が支配的である。
`cost-comparison.md` の `current_registry_extension` に
1 member の未計測枠として記録される（selective 実測を
assurance-pack cost へ合算しない既存規則どおり）。

## Coverage matrix

`build-matrix.mjs` で `coverage-matrix.json` / `coverage-matrix.md` /
`cost-comparison.md` を再生成し、`validate-matrix.mjs` が
`canonical=247 local=228 legacy=19 spike_excluded=12 proptest=14
deterministic=23 properties=30` で PASS した（`build-matrix.log`、
`validate-matrix.log`）。`measure-formal-cost-smoke` も exit 0
（`cost-smoke.log`、print-plan のみで Kani 実行なし、errors 空）。
`al274-wav-selective-closure` の mutation/native ledger は新しい
wav.rs bytes に対して再 baseline した（5 mutation 全件 detected・
byte-for-byte revert、5 native task 全件 exit 0）。
WAV-PCM-CONV-007 の `overall_verdict` は Required/NotRun のまま
（local proof のみ Pass）。

## NotRun / Unsupported / NotApplicable

- WAV-PCM-CONV-007 の mono Ok-path symbolic bounded sample
  count decode: NotRun（K=12/10/9 canary と per-width storage
  で 600 s timeout・RSS 約 22〜29 GiB を実測、measured-infeasible）。
- reject-path の symbolic bounded length 全域: NotRun
  （symbolic slice offset の solver cost で 4 GiB 超過を実測、
  concrete 代表長へ縮退）。
- channels≥2 の arbitrary length Ok-path・channels×frames>8 の
  shape・fmt 全 bit pattern・symbolic fmt field・整列長側の
  受理→decode 合成・data byte 全 256 値 domain・parser
  whole-call・writer/round-trip: NotRun。
- 未選択 Kani group、legacy timeout proof を含む全件 lane:
  NotRun。この slice の必須検証ではない。
- controlled assurance-pack の現行 member 集合に対する再測定:
  NotRun（`cost_matrix.current_registry_extension` の規則どおり、
  selective 実測を合算しない）。
- branch CI: NotApplicable/NotRun。merge 後の main SHA に対する
  CI 証拠は Coordinator が確認する。
- 統合 CI: NotRun。
- GUI/hardware/audio-device gate: NotApplicable。
- `/usr/bin/time -v`: WSL Ubuntu で利用可能であり、全 Kani proof で
  max RSS を測定した。
