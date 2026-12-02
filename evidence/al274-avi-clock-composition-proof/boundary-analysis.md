# AVI-TIME-004: stream clock state composition の検証境界

## この slice の必要保証

PR #333 は 1 packet 分の `tick_advance` 算術を証明したが、`packet_ticks` が
行う開始 tick の初期化、返却 tick、返却後の `checked_add`、remainder の
受け渡しをまたぐ合成は対象外だった。この slice では、その 1 packet 分の
stream clock state composition を証明する。任意長 packet 列、複数 stream の
分離、parser integration には進まない。

必要保証は次の 3 件である。

1. `dwStart` と `dwScale` の全 `u32` 入力対について、数学上の積が
   `i64` に入る場合だけ初期 clock state を作り、超過を拒否する。初期
   remainder は 0 である。
2. `dwSampleSize != 0` の 1 packet について、返却 tick は step 前の
   tick、成功時の post-state は pre-state の tick に Euclidean division の
   商を正確に加えた値、post-state の remainder は同じ除算の剰余である。
   商が `i64` に入らない場合、または tick 加算が `i64` overflow する
   場合は拒否する。
3. `dwSampleSize == 0` の 1 packet について、返却 tick は step 前の
   tick、成功時の post-state は pre-state + `dwScale`、remainder は不変、
   tick 加算の `i64` overflow は拒否する。

各 proof は **600 秒以内・ピーク RSS 4 GiB 未満**を予算とする。
`AL_KANI_HARNESS_GROUP=avi-clock-composition AL_KANI_TIMEOUT_MS=600000`
で実行し、timeout や環境不足を Pass にしない。

## production seam

`packet_ticks` が保持していた `next` tick と `remainder` の並列 Vec を、
allocation・Vec・I/O・diagnostic を持たない scalar state へ分離する。
採用する seam は次の内部 API とする。

- `AviStreamClock { tick: i64, remainder: u128 }`
- `AviStreamClockError::{StartProduct, ClockAdvance, ClockAdd}`
- `avi_stream_clock_initial(start: u32, scale: u32)`
- `tick_advance(scale: u32, sample_size: u32, body_len: usize, remainder: &mut u128)`
- `avi_stream_clock_step(scale: u32, sample_size: u32, body_len: usize, clock: AviStreamClock)`

`avi_stream_clock_step` は `(returned_tick, post_state)` を返す純粋な値渡し
step とし、成功時だけ caller が state を commit できる形にする。error 時の
state mutation は返さない。現行 `packet_ticks` は error 時に `Err` を返して
内部 state 全体を破棄するため、error 時 state は外部観測できない。したがって
成功時だけ commit する seam は production observable behavior を変えない。
`tick_advance` は private なので、診断用 `MediaError` ではなく scalar error
を返す seam へ揃え、呼び出し側を同時に移行する。quotient overflow 時に
remainder を先に更新する内部性質は残るが、`packet_ticks` の外から観測
できない。既存 public 挙動、timestamp origin、error precedence、
diagnostic 文言は変えない。

`packet_ticks` は `AviStreamClockError` を次の既存文言へ 1 箇所で写像する。

| scalar error | MediaError::malformed reason |
| --- | --- |
| `StartProduct` | `stream start offset overflows i64` |
| `ClockAdvance` | `stream clock advance overflows i64` |
| `ClockAdd` | `stream clock overflows i64` |

formal proof は allocation のない scalar error variant まで検証し、文言との
対応はこの写像表と runtime regression test が担う。proof-only model の複製は
作らず、production `packet_ticks` も同じ seam を呼ぶ。

## harness と独立 oracle

group は `avi-clock-composition` とする。harness は次の 3 件である。

- `avi_stream_clock_initial_exact`: full `u32 start` / `u32 scale`。
  oracle は `u64` に widen した積 `start * scale` が `i64::MAX` 以下かで
  受理・拒否を決める。受理時は `tick == product` かつ `remainder == 0`、
  拒否時は `StartProduct` を期待する。
- `avi_stream_clock_step_sampled_exact`: `dwSampleSize != 0`。
  full `u32 scale` / `u32 sample_size` / `u32` 由来 payload length、
  full `i64` current tick、内部 state 事前条件 `remainder < dwSampleSize`
  を満たす全 remainder。oracle は `u128` numerator
  `len * scale + remainder` を `sample_size` で Euclidean division し、
  商・剰余・`i64` 商変換・`checked_add` の可否を独立に計算する。
  商 overflow は `ClockAdvance`、商が有効で加算だけ overflow する場合は
  `ClockAdd`、成功時は pre-tick 返却と post-state を照合する。
- `avi_stream_clock_step_unsampled_exact`: `dwSampleSize == 0`。
  full `u32 scale`、関数が読まない payload length / remainder、full `i64`
  current tick。oracle は `scale` を `i64` へ widen した加算だけで、
  成功時は remainder 不変、overflow 時は `ClockAdd` を期待する。

sampled/unsampled は `sample_size != 0` と `sample_size == 0` の exact
complement で、合わせて全 `u32 sample_size` を覆う。`u32` payload length
への限定は入力領域の縮小ではなく、AVI chunk size の型に根拠を置く。
`remainder < dwSampleSize` は外部入力を狭める assume ではない。初期
remainder が 0 で、前回成功時の剰余が `dwSampleSize` 未満へ正規化される
ことから来る内部 state 事前条件であり、この slice では 1 step の pre-state
として与える。複数 step にわたる invariant 閉包は未証明領域に残す。

full `i64` current tick には production で到達不能な負値が含まれうるが、
state 型の保守的な全域を使い、非負 invariant へ narrow しない。負値を含む
全域で証明できれば、より狭い到達可能領域への転用ではなく強い side condition
として成立する。公開 API 全体 no-panic、parser correctness、任意長
accumulation へこの local proof を転用しない。

## 既存 proof との差分

`avi_stream_start_tick_exact` は scalar の積だけを対象とし、state の初期
remainder や error variant への接続を見ない。`avi_stream_clock_initial_exact`
は production state 初期化がその積を initial clock state に接続し、remainder
を 0 にすることを対象にする。

`avi_tick_advance_sampled_exact` / `avi_tick_advance_unsampled_exact` は 1
packet の増分算術だけを対象とし、返却 tick、開始 tick との加算、state commit
を見ない。`avi_stream_clock_step_*_exact` はその増分算術と `checked_add`、
pre-tick 返却、remainder の state 接続を合成して対象にする。逆に複数 packet
累積、stream separation、parser integration はこの slice でも証明しない。

## solver 戦術の制約

入力領域、assume、oracle、境界は上記で確定する。runner、timeout 単純延長、
入力縮小、representative sampling、unwinding-check weakening で Pass を作らない。
sampled proof は PR #333 と同じく全 bit 幅 symbolic の変数除数除算を含むため、
既定 solver で solver-bound になる場合は入力や保証を変えずに solver だけを
選ぶ。bitwuzla を採用する場合も、PR #333 の実測に倣った実行技術であり、
保証範囲を変えるものではない。選択理由（Symex/Solver/memory の支配要因）と
環境依存は verification.md に実測付きで記録する。

## Mutation と復元

canonical proof Pass 後、少なくとも 1 件の semantic mutation を一時注入する。
第一候補は post-state 更新の `checked_add` を外して wrapping 加算を受理する
 mutation とする。必要に応じて返却 tick を post-state に変える mutation も
検討するが、少なくとも 1 件を `avi-clock-composition` lane が fail または
反例で検出することを確認する。mutation evidence は canonical evidence と別
ディレクトリに記録し、対象ファイルを byte-for-byte revert（SHA-256 一致）
してから同じ group を再実行する。

## 残留リスク

この slice が証明するのは初期 state と 1 packet の composition だけである。
任意長・任意回数の packet accumulation、termination、長い packet 列の
invariant、stream separation/interleaving、複数 stream の分離、parser
integration、PCM decode、video frame extraction、diagnostics、I/O、
allocation、公開 API 全体 no-panic は未証明領域に残す。MP4/WAV や他の
AVI residual へ拡張しない。
