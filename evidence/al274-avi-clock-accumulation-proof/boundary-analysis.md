# AVI-TIME-004: stream clock accumulation の検証境界

対象は Issue #274 の AVI-TIME-004 のうち、production
`avi_stream_clock_step`（`crates/al-media/src/avi.rs`）をまたぐ accumulation
関連の 2 つの bounded seam である。本書は実装前に確定し、sampled 2 packet
合成の実測 infeasibility を受けて確定し直した境界である。`packet_ticks`/
`stream_timings` の Vec・allocation・stream 分離・PCM/video decode・parser
integration・公開 API whole-call はこの slice の保証に含めない。

## 0. slice 選定の経緯

coverage matrix 監査の結果、残 Required/NotRun のうち C6（MP4-PCM-EXTRACT-007
bounded tail-window）と直前 slice が所有した WAV-PCM-CONV-007
`decode_samples` stream-order 以外で、budget 内に前進できる最小 coherent
slice として、AVI-TIME-004 の複数 packet accumulation を選んだ。当初は
sampled/unsampled の exact complement 2 proof（`avi_stream_clock_step` の
2 packet 逐次適用）を設計したが、sampled 側が budget を超過することが
実測で確定したため、次の 2 proof へ確定し直した。

- `avi_stream_clock_two_packet_unsampled_exact`: `dwSampleSize == 0` の
  全 u32 領域で 2 packet 逐次適用を証明する。unsampled は除算を含まず
  既存 `avi-clock-*` proof と同程度の cost で収まる。
- `avi_stream_clock_step_sampled_remainder_domain_exact`: sampled step の
  成功時 post-remainder が `sample_size` 未満へ正規化され、次 packet の
  事前条件（`remainder < dwSampleSize`）を再成立させることを全 u32 領域で
  証明する。matrix の connection_conditions が要求する「remainder が毎回
  dwSampleSize 未満へ正規化される」接続条件を step seam で形式的に閉じる
  帰納補題である。

sampled 2 packet 合成の infeasibility 実測（本 slice の証拠として記録）:

- bitwuzla + u128 oracle + `total/divisor`・`total%divisor` の閉形式照合:
  600 秒 timeout。
- bitwuzla + u128 oracle + 積形閉形式 `total == (advance1+advance2)*ss +
  remainder2`: 600 秒 timeout。
- bitwuzla + u64 oracle（`body_len*scale+remainder < u64::MAX` の証明済み
  等価縮約）+ 閉形式なし逐次 oracle: 600 秒 timeout。
- cvc5 + u64 oracle + 積形閉形式: 600 秒 timeout。
- z3 + u64 oracle + 積形閉形式: 600 秒 timeout。

harness は commit されなかった abandoned proof であり、variant ソース・
残存 GOTO・計測記録は `abandoned-sampled-two-packet/` に保存した。
上記 5 件の内訳は、2026-12-11 試行の残存生 log 3 件
（`kani-canary-sampled*/`、VCC fingerprint で variant 同定）と、
log の残らなかった bitwuzla 2 variant の復元ソース再計測 2 件
（`abandoned-sampled-two-packet/remeasure-v1|v2/`）である。

1 packet の sampled proof は約 7 秒で Pass するのに対し、2 packet は同一
`scale`/`sample_size` を共有する 2 組の symbolic-division 合成で急激に難化
する。field 幅を u16 等へ絞る bounded variant は `body_len*scale` の積が
`i64::MAX` を超えられなくなり `ClockAdvance` 経路が到達不能になるため、
error 網羅性を犠牲にする sub-domain となり採用しない。ClockAdvance を
保持する full u32 領域での sampled 2 packet 合成は、現 proof shape と
600 秒/4 GiB budget では証明不能として正直に NotRun に留める。

## 1. Property と製品リスク

AVI demux の packet timing は `decode_avi` → `avi_layout` → `packet_ticks` →
`stream_timings` の経路で `movi` packet ごとの stream-clock 位置
（`TimestampOrigin::MoviOrder`）を生成する唯一の production 経路である。
`packet_ticks` は stream ごとに `AviStreamClock` state を保持し、各 packet で
`avi_stream_clock_step` を呼んで返却 tick を位置とし、post-state を次
packet へ commit する。

この accumulation を誤ると、2 packet 目以降の timestamp が実際の累積 tick
からずれ、remainder の持ち越しを誤れば sampled stream の位置が packet
境界で系統的にずれる。結果として discontinuity/duplicate 判定や frame
抽出の時刻対応が壊れ、音声・動画のアラインメント計測という製品目的を
損なう。

この slice が所有する Property は次の 2 つである。

**AVI-TIME-004 unsampled 2 packet accumulation。** `dwSampleSize == 0` の
stream について、`avi_stream_clock_step` を同一 clock state へ 2 回逐次
適用した結果が、独立 oracle（各 step の advance は `dwScale`、remainder
不変、各 `checked_add` の可否）と一致し、返却 tick が各 step 前位置、
error precedence（第 1 step の error が第 2 step を隠す）、post-state の
tick/remainder が oracle と一致する。

**AVI-TIME-004 sampled remainder domain closure。** `dwSampleSize != 0` の
stream について、`avi_stream_clock_step` が `Ok` を返すとき、post-state
の remainder が `sample_size` 未満である。これは `packet_ticks` が各
packet で要求する `remainder < dwSampleSize` 事前条件を post-state が
再成立させることを意味し、任意長 packet 列への帰納的拡張を可能にする
補題である。値の正しさ（`post.remainder == numerator % sample_size`）は
既存 `avi_stream_clock_step_sampled_exact` が所有し、本 proof はその
post-condition の domain 不変量だけを独立に検査する。

proptest は引き続き executable production oracle/regression lane であり、
`avi_writer_output_round_trips_through_decode` が任意 packet 数の
`movi_order` timing を独立 model で照合する。local proof の代替にも local
proof の重複証明にもしない。proof は `packet_ticks`/`stream_timings` の
Vec commit・stream 分離・interleaving、sampled 2 packet 合成、3 packet
以上の任意長 accumulation、PCM/video decode、chunk/movi walk、parser
integration、diagnostics、I/O、allocation 一般、公開 API 全体 no-panic を
証明済みとみなさない。

## 2. exact input domain

入力は production `avi_stream_clock_step` の scalar field と packet body
長だけである。

- `scale`: full `u32`（`dwScale`）。
- `sample_size`: two-packet unsampled proof は `== 0` 固定、sampled
  remainder-domain proof は `!= 0` の full `u32`（`dwSampleSize`）。
- `body_len1`/`body_len2`（two-packet unsampled のみ）: 各 packet の
  `p.body.len()` に対応する full `u32` を `as usize` で渡す。`u32` への
  限定は入力領域の縮小ではなく、AVI chunk size の型（`avi_chunk_step`
  の `size: u32`）に根拠を置く既存 proof と同じ境界である。2 packet は
  同一 stream の連続 packet をモデル化し、`scale`/`sample_size` は
  `packet_ticks` が `StreamHead` から stream ごとに固定で読む値として
  両 step で共有する。
- `tick`: full `i64`（`AviStreamClock.tick`）。負値を含む到達可能性のない
  値も排除しない保守的全域であり、非負 invariant へ narrow しない。
- `initial_remainder`: `remainder < sample_size` を満たす full `u128`。
  これは外部入力を狭める assume ではなく、`packet_ticks` が初期
  remainder を 0 で始め、前回成功時の剰余が modulo により `sample_size`
  未満へ正規化されることから来る内部 state 事前条件である
  （`avi-clock-composition` boundary と同じ根拠）。

storage・allocation・Vec は使わず、harness は `avi_stream_clock_step` を
値渡しで呼び、two-packet unsampled は結果を組み合わせた
`(returned1, returned2, post2)` または最初の `Err` を独立 oracle の期待値と
`assert_eq!` で照合する。sampled remainder-domain は `Ok` 時の
`post.remainder < sample_size` を直接 `assert!` する。

## 3. 証明する性質

**`avi_stream_clock_two_packet_unsampled_exact`** は次を証明する。

1. `avi_stream_clock_step(scale, 0, body_len1, clock)` の結果が oracle の
   第 1 step 期待値（`tick.checked_add(scale)` の可否による
   `ClockAdd`/`Ok((tick, post1))`）と一致する。成功時 `returned1 == tick`、
   `post1.tick == tick + scale`、`post1.remainder == initial_remainder`。
2. 第 1 step 成功時のみ第 2 step を `post1` state で呼び、その結果が
   oracle の第 2 step 期待値と一致する。`returned2 == post1.tick`、
   `post2.tick == tick + 2*scale`、`post2.remainder == initial_remainder`。
3. error precedence: 第 1 step が `Err` なら第 2 step は実行されず最初の
   error（`ClockAdd`）が返る。第 1 step 成功・第 2 step 失敗なら第 2 step
   の `ClockAdd` が返る。unsampled では `tick_advance` が `scale` をそのまま
   返すため `ClockAdvance` は到達不能である。
4. 正味 advance の閉形式: 両 step 成功時 `post2.tick - tick == 2 * scale`
   （`checked_add` 成功により中間 overflow がないため厳密に成立）。

**`avi_stream_clock_step_sampled_remainder_domain_exact`** は次を証明する。

1. `dwSampleSize != 0` の全 u32 領域・full i64 tick・`remainder <
   sample_size` の全 remainder について、`avi_stream_clock_step` が `Ok`
   を返すなら `post.remainder < sample_size` である。
2. これは `post.remainder == numerator % sample_size`（値の正しさは
   `avi_stream_clock_step_sampled_exact` が所有）の帰結として、Euclidean
   剰余が除数未満へ正規化されることを production 出力へ直接適用した
   post-condition である。`Err` の場合は何も主張しない（error 時の state
   は `packet_ticks` の外から観測できない）。

## 4. production への接続条件

1. production `avi_stream_clock_step`・`tick_advance`・`AviStreamClock`・
   `AviStreamClockError` が唯一の seam であり、harness は
   `avi_stream_clock_step` を直接呼ぶ。state の構築は
   `AviStreamClock { tick, remainder }` の値渡しで、`packet_ticks` の Vec
   commit 機構を proof 内へ複製しない。
2. `packet_ticks` が stream ごとに `avi_stream_clock_initial` で始めた
   clock を packet 順に `avi_stream_clock_step` へ渡し、成功時だけ
   `clocks[stream_no] = next_clock` で commit し、`Err` を
   `avi_stream_clock_malformed` 経由の既存 `MediaError::malformed` reason
   （`stream clock advance overflows i64`/`stream clock overflows i64`）へ
   写像すること。この写像・commit・`streams.get(p.stream_no)` の
   `avi_packet_owns_timeline_slot` 分岐は本 proof の対象外であり、接続は
   既存の `avi-clock-composition` proof と runtime regression test が担う。
3. `cfg(kani)` による製品置換、fmt/alloc/IO stub、proof 専用の不自然な
   抽象化、任意の `kani::assume` input narrowing は使わない。

## 5. 検証しない領域

この slice の local proof は次を証明しない。

- sampled stream の 2 packet 以上の accumulation（600 秒 budget を 3
  solver・複数 oracle 形状で超過することを実測。ClockAdvance 経路を保持
  する full u32 領域では現 proof shape/budget では証明不能）。
- unsampled stream の 3 packet 以上の任意長 accumulation・termination・
  長期 overflow（2 packet の bounded composition のみ）。
- `packet_ticks`/`stream_timings` の Vec commit・stream separation・
  interleaving・`avi_packet_owns_timeline_slot` 分岐（scalar seam のみ）。
- `avi_stream_clock_initial` との 3 段合成（initial は既存 proof が所有）。
- PCM decode・video frame extraction・chunk/movi/strh/strf walk・parser
  integration whole-call・diagnostics・I/O・allocation・公開 API 全体
  no-panic。
- `body_len` の `u32` 以外の値（`usize` 全域。AVI chunk size の型に根拠を
  置く既存境界と同じ）。

これらは residual NotRun scope として ledger と PR に残す。

## 6. runtime/proptest 接続

既存 AVI proptest（`formal_containers.rs`）と deterministic test は弱めない。
`avi_writer_output_round_trips_through_decode` は任意 packet 数の
`movi_order` timing を `avi_spec` の独立 model（文書化された累積 tick 規則）
で照合しており、本 proof はその scalar seam の accumulation 深さを bounded
exhaustive に追加する。`packet_ticks` の deterministic test
（`packet_ticks_track_existing_media_streams_and_skip_missing_or_other_streams`、
`packet_ticks_use_nonzero_start_at_i64_max` 等）は弱めない。lease 外 test
file は変更しない。

## 7. runner と予算

runner に `avi-clock-accumulation` group を追加し、2 proof を漏れなく選択する。
既存 env-detect、WSL mirror、per-harness sequential execution、timeout
semantics、elapsed ms、raw log、`/usr/bin/time -v` max RSS、verdict schema、
fail-closed、group/subset 排他、既定全件挙動は変えない。

`AL_KANI_TIMEOUT_MS=600000` を canonical budget とし、1 proof 10 分以内・
ピーク RSS 4 GiB 未満を設計予算とする。既存 `avi-clock-composition` group
（3 proof、約 47 秒・max RSS 約 323 MiB）の実測に対し、本 slice の 2 proof
はいずれも 1〜2 step の scalar composition で同程度以下の cost を見込む
（sampled remainder-domain は 1 step の post-condition、unsampled
2-packet は除算を含まない）。timeout/Fail の場合は、solver 設定だけで帳尻を
合わせず、exact decomposition または Required NotRun/Fail の事実を記録する
（sampled 2 packet 合成はこの規則に従い実測付きで NotRun とした）。
legacy timeout proof を含む全件 lane はこの slice の必須検証にしない。

## 8. mutation plan

Able to Fail 証拠として、semantic mutation を 1 つ入れる。採用したのは
production `avi_stream_clock_step` の remainder carry を断つ mutation
（`let mut remainder = clock.remainder;` を `let mut remainder = 0;` へ変え、
次 packet へ渡すべき前 packet の剰余を捨てる）である。これは accumulation
seam（packet 間の remainder 持ち越し）を壊す semantic defect であり、
`avi_stream_clock_two_packet_unsampled_exact` は `post2.remainder ==
initial_remainder` の不一致で検出する設計である（unsampled の
`tick_advance` は remainder を更新しないため、mutation は post-state の
remainder を 0 に固定し、初期 remainder が非 0 の入力で照合が破れる）。
期待は `avi-clock-accumulation` lane が exit 1 / verdict `fail` /
対象 harness `VERIFICATION:- FAILED` になることである。診断的 mutation、
runner error、harness compile error、別 proof だけの失敗は検出証拠にしない。
確認後は保存した byte-for-byte copy で復元し、hash が一致することを確認して
post-revert canonical lane を再実行する。

## 9. RF 還元判定

stream-clock accumulation（`len*scale + remainder` の Euclidean division
による tick 進行と剰余持ち越し、剰余の除数未満正規化）は AVI/RM 等の
chunked media timing で一般化しうる arithmetic である。ただし現行契約には
`AviStreamClock` の `i64` tick・`u128` remainder、`dwScale`/`dwSampleSize`
の `strh` 由来、`movi_order` timestamp origin、既存 malformed reason
写像が結び付く。本 slice では Ruviform 側ファイルや Issue を変更せず、
候補と理由を PR 本文へ記録する。ruviform#1015 の重複起票はしない。
