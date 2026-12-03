# Cost comparison assessment

本書は、Issue #274 の「旧新検証の保証範囲・実行時間・ピークメモリ・再実行コストが比較されている」という受入条件を評価する。実測の再実行はしない。数値は `coverage-matrix.json` / `cost-comparison.md` / `coverage-closeout-inputs.json` からの引用または再現可能な集計である。

## 現行 evidence で示せているもの

### 保証範囲の比較

旧 whole-call proof は公開 API 全体や writer/container round-trip を symbolic に通す構成だったが、20/21 が 1500 秒/proof の canonical lane で timeout し、Required assurance を取得できなかった。新構成は pure helper、fixed-width scalar、finite composition、small scan model へ分解し、公開 API 全体 no-panic や dynamic arbitrary length は Deferred/未証明として明示する。この保証差は `docs/designs/al274-formal-verification-boundary.md` §旧新の保証範囲・コスト比較と `cost-comparison.md` §旧 whole-call proofとの比較不能条件に記録されている。

### 新 local proof の完了時間とピークメモリ

canonical local proof は 71/71 Pass で、30 group すべてに selected/verified proof 数、total elapsed、max observed RSS、lane、evidence path がある。再現集計は次の通りである。

| 集計 | groups | verified proofs | elapsed 合計 | max observed RSS | 注意 |
| --- | ---: | ---: | ---: | ---: | --- |
| 全 local proof group | 30 | 71 | 1595.759 s（26.60 分） | 3526920 KiB | 別々の group run の合計。単一 assurance-pack lane の実測ではない |
| WAV group | 8 | 17 | 182.860 s | 632612 KiB | 同上 |
| MP4 group（shared boundary を除く） | 7 | 33 | 1182.654 s | 3526920 KiB | 同上 |
| AVI group | 13 | 18 | 199.083 s | 822924 KiB | 同上 |
| shared boundary/signature | 2 | 3 | 31.162 s | 431084 KiB | MP4/AVI/WAV に跨るため family 集計へ二重計上しない |

最大 RSS は `mp4-pcm-stream-copy` の 3526920 KiB であり、十進で約 3.53 GB、二進で約 3.36 GiB である。4 GiB 未満だが、3 entry/10 byte/最大 6 byte output の小さい bounded stream でこの値に達する cost cliff が記録されている。したがって 4+ entries、任意長 Vec、multi-chunk、parser integration へ直接拡張できない。

### 選択再実行コスト

各 group は `AL_KANI_HARNESS_GROUP` または subset で選択再実行でき、group 別の完了時間がある。例えば `avi-clock-composition` は 3/3 Pass・47.137 s・323176 KiB、`mp4-pcm-decode` は 7/7 Pass・106.755 s・517060 KiB、`mp4-table-chunk-map` は 14/14 Pass・580.185 s・2596916 KiBである。関連変更ごとの選択再実行という設計要件には、group 単位の根拠がある。

### 比較不能条件の明示

旧 proof の timeout 到達時間を完了時間にせず、進行中 RSS sample を新 proof の `/usr/bin/time -v` max RSS と同じ指標にしない、という判断は明示されている。cache、cold/warm、canonical entrypoint/direct runner、post-revert の差をまたぐ速度比も計算していない。この正直な比較不能性の記録は coverage matrix の成果である。

## 残っている欠測

1. **Property/assurance-pack 単位の実測がない。** 30 group の elapsed を合計した 1595.759 s は、別々の実行を足した comparison input である。同一環境・同一 cache 条件で 71 proof を選択した単一 assurance-pack lane の wall time、process-tree peak RSS、cache 状態は未計測である。
2. **旧 proof の完了時間と完了時ピークメモリは未知である。** 旧 proof は多くが timeout し、完走しなかった。timeout までの wall clock と RSS lower bound は記録できるが、完了時間や完了時 peak は原理的に得られない。
3. **旧新の定量速度比・メモリ削減率は計算できない。** 保証範囲、完了可否、計測方法が違うため、`cost-comparison.md` は速度比を出さない判断をしている。これは正当だが、AC を「定量比較が存在する」と厳密に読む場合は不足である。
4. **mutation cost は正常 proof cost と分離されているが、再実行シナリオ全体の cost は未集計である。** 設計では mutation、復元後確認、失敗再試行を別行にする。現行は個別 slice evidence に散在し、complete cost matrix の集約行にはなっていない。

## AC 判定

**一部充足。** 保証範囲と選択再実行 cost の比較、group 別の新 proof cost、比較不能条件の明示はある。一方、実行時間・ピークメモリの旧新比較は direct measurement では完結しておらず、Property/pack 実測もない。したがって AC9 を完全に満たしたとは判定しない。

比較不能であることを示すだけで AC9 を満たすと解釈するかは close 判定者の承認が必要である。本 evaluation は保守的に、欠測を残るものとして扱う。

## 補完に必要な最小追加計測案

実測は本 slice では行わない。追加計測が必要な場合の最小構成は次の通りである。

1. **controlled assurance-pack lane を 1 回実行する。** 同一 WSL/Kani/CBMC、同一 main SHA、cache 状態を cold/warm 明示、legacy を含めない canonical local 71 proof を group 順に逐次実行し、lane wall time、proof 別 elapsed、max RSS、process-tree peak RSS、cache 状態、evidence path を記録する。予測される order は既存 group 合計 26.60 分だが、この値を予算達成の証拠にしない。
2. **representative legacy measurement は必要な場合に限る。** 旧 whole-call proof の完了時間は得られないため、全件再実行は不要である。厳密な定量比較が必要なら、WAV no-panic、MP4 writer round-trip、AVI writer round-trip の代表 3 件だけを同じ timeout・同じ環境・`/usr/bin/time -v` で測り、timeout 時 max RSS を lower bound として記録する。これは速度比を計算するためではなく、比較不能性を定量 evidence で補強するためである。
3. **Property aggregate を matrix へ追加する。** MP4-TABLE-005、MP4-PCM-EXTRACT-007、AVI-TIME-004 などの Required member 集合について、重複 proof を除いた構成要素 cost、欠測、接続 proof NotRun を機械可読にする。別実行の合計と同一 lane 実測を別欄にする。
4. **mutation scenario cost を別集計にする。** mutation injection、mutation lane、byte-for-byte revert、post-revert laneを 1 scenario として記録し、正常 assurance cost に混ぜない。

上記 1 は cost evidence の主欠測を埋める最小計測である。2 は AC9 の解釈が厳密な場合だけ必要であり、3–4 は再実行コストの解釈を安定させる台帳改善である。
