# WAV selective formal closure 検証記録

Refs #274。WAV-FMT-005 と WAV-WRITER-009 の Required selective local assurance を閉じる。
Sync Commit / 検証対象: `fdc96e5f22058a2fa6e4d5b2d37c83eb6d48dd66`。取り込み済み main: `3a3a2d73015b87ec3c11581af7ca86d420b8c65c`。
source/runner/mise/Cargo.lock の対応は [execution context](execution-context.json) の SHA256 と生成時に照合する。

## 結果と保証範囲

両 Property は Property Tested + selective Bounded Exhaustive **Pass**。
これは [boundary analysis](boundary-analysis.md) の scalar/fixed prefix の保証である。
production seam の同一性、全入力域、error の優先、公開 parser/writer への接続を self-review した。
Boundary Discipline に従い I/O/diagnostic shell を分離した。
Attack the Premise に従い、初案の frame 除算まで含む境界を元の構造責務へ戻した。
製品の検査、公開 API、error kind/message、I/O 呼出順、出力 bytes は維持する。

whole-call/end-to-end symbolic proof、dynamic arbitrary length、任意回数 scan/sample loop、
diagnostics、I/O、allocation、公開 API 全体 no-panic は Deferred/未証明である。
data extent/frame alignment は従来の WavDataLayout が担う別境界で、本 slice の新規 proof に含めない。
WAV-PCM-CONV-007 overall、MP4/AVI rows、AC14、Issue close は変更しない。

## 正規 native 検証

Windows OS-L1。Rust の通常 build/test では cfg(kani) を含めない。

| command | exit | verdict | raw |
| --- | ---: | --- | --- |
| mise run fmt | 0 | Pass | [log](native-fmt.txt) |
| mise run check al-media | 0 | Pass | [log](native-check.txt) |
| mise run lint al-media | 0 | Pass | [log](native-lint.txt) |
| mise run test al-media | 0 | Pass | [log](native-test.txt) |
| mise run test-formal | 0 | Pass | [log](native-test-formal.txt) |

formal suite は正規 proptest 14 件と WAV deterministic 4 件を実行する。
追加 generated oracle は 0..12 chunks / unknown body 0..7 byte を public decode_wav へ渡し、
両順序、最初の duplicate、missing、unknown skip を比較する。
固定 wire oracle は 5 encoding × 0..3 mono samples の header/backpatch/padding 全 bytes を比較する。

## 復元後 Kani / cost

Windows から既存 runner の Ubuntu WSL2 mirror 経由で実行した。
全行で AL_KANI_TIMEOUT_MS=600000 と AL_KANI_LOG_DIR=evidence/al274-wav-selective-closure/kani/post-revert/<group> を指定する。
command は AL_KANI_HARNESS_GROUP=<group> mise run test-formal-kani。
全 proof で exit 0、raw SUCCESSFUL、timedOut=false、unwinding assertions 有効を確認した。

| group | proofs | verdict | elapsed sum ms | peak RSS KiB | raw |
| --- | ---: | --- | ---: | ---: | --- |
| wav-fmt | 2 | Pass | 20056 | 334556 | [verdict](kani/post-revert/wav-fmt/verdict.json) |
| wav-writer-structure | 2 | Pass | 25827 | 454472 | [verdict](kani/post-revert/wav-writer-structure/verdict.json) |
| wav-riff | 1 | Pass | 5536 | 324124 | [verdict](kani/post-revert/wav-riff/verdict.json) |
| wav-chunk-scan | 2 | Pass | 15732 | 341424 | [verdict](kani/post-revert/wav-chunk-scan/verdict.json) |
| wav-range | 2 | Pass | 17175 | 327216 | [verdict](kani/post-revert/wav-range/verdict.json) |
| wav-pcm-layout | 1 | Pass | 11655 | 336504 | [verdict](kani/post-revert/wav-pcm-layout/verdict.json) |
| avi-strf-audio-declaration | 1 | Pass | 5464 | 327952 | [verdict](kani/post-revert/avi-strf-audio-declaration/verdict.json) |

elapsed は proof process の wall time の合計、peak RSS は GNU time -v の member 別最大値。
初回/復元後の各1回の観測であり、速度比や統計的性能改善は主張しない。
cache は既存 WSL mirror の target を保持し、他 task のホスト負荷がある。
89 member controlled pack の wall time は NotRun/null。既存85 member pack の実測を維持し、追加分と合算して補間しない。

## Able to Fail と復元

command: mise exec -- node evidence/al274-wav-selective-closure/mutation-check.mjs。
[mutation ledger](mutation-ledger.json) は各 mutation の assertion failure、exit 1、raw FAILED、
元/復元 SHA256 一致と byte-for-byte 比較を保持する。復元後に上記 Kani と native を順に再実行した。

| mutation | 検出した harness | result |
| --- | --- | --- |
| fmt-duplicate | wav_fmt_chunk_role_exact | detected + byte-for-byte revert |
| fmt-presence | wav_fmt_required_chunks_exact | detected + byte-for-byte revert |
| writer-header | wav_writer_parameters_header_exact | detected + byte-for-byte revert |
| writer-padding | wav_writer_finish_sizes_exact | detected + byte-for-byte revert |
| writer-riff-size | wav_writer_finish_sizes_exact | detected + byte-for-byte revert |

## 除外した試行

- initial-interrupted-wav-fmt、completion-default-solver、remainder-default-interrupted、remainder-bitwuzla-interrupted は初案の alignment/division 試行を手動中断した Resource Limit / NotRun。runner の raw verdict は fail だが assertion failure 0 件/ERROR であり、製品欠陥や Pass と解釈しない。elapsed/RSS は中断観測で完了 cost へ含めない。
- bitwuzla-completion-counterexample は初案の quotient/product oracle の classification Fail。native replay は Pass。SMT trace の arithmetic 表現に不一致があるが原因は未解決で、solver 不具合と断定しない。[counterexample](kani/completion-counterexample.txt) と [trace excerpt](kani/completion-trace-excerpt.txt) を保持する。最終 proof は元の WAV-FMT structural boundary と既定 solver を使い、除算を保証対象へ追加しない。
- [mutation と重なった native 試行](native-overlapped-mutation/README.md) は最終 verdict から除外した。全 mutation の復元後に再実行した ledger のみ使う。

## 文書・構成チェック

| command | exit | verdict |
| --- | ---: | --- |
| mise exec -- node evidence/al274-kani-coverage-matrix/build-matrix.mjs | 0 | Pass |
| mise exec -- node evidence/al274-kani-coverage-matrix/validate-matrix.mjs | 0 | Pass |
| mise exec -- prek run --all-files | 0 | Pass |

## 残る作業

独立レビューは NotRun。単独 worker 指定に従い helper を起動せず、Coordinator へ引き渡す。
docs index は Coordinator が統合時に整備する。
ローカル検証は変更範囲の検証であり、統合検証は merge 後 main SHA の CI 証拠で別途確認する。
GUI-L2/EXT-L3 はこの pure codec/formal slice には NotApplicable。
macOS/Linux native OS-L1 と全件 legacy lane は本 slice では NotRun。WSL Kani を native 3OS CI の代用にしない。
