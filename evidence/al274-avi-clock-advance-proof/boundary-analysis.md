# AVI-TIME-004: packet clock advance の検証境界

## 必要保証と実行予算

`tick_advance` は 1 個の `movi` packet が stream clock を進める量を決める。
`dwSampleSize != 0` の stream では `len * dwScale + remainder` を
`dwSampleSize` で Euclidean division し、商を tick 増分、剰余を次の
packet へ引き継ぐ。`dwSampleSize == 0` の stream では packet ごとに
`dwScale` tick を進め、remainder を変えない。商が `i64` に表現できない
場合は受理せず、表現できる場合は正確な値を返す必要がある。

この slice の必要保証は、production の caller が作る有効な入力領域での
1 step 算術である。packet payload length は AVI chunk size 由来なので
`u32` 全域とする。`dwSampleSize != 0` の初期 remainder は caller が
0 で初期化し毎回 `dwSampleSize` 未満へ正規化する不変条件にあるため、
`remainder < dwSampleSize` に限る。この assume は外部入力の任意性を
狭めるものではなく、内部 state の事前条件である。`dwSampleSize == 0`
側は remainder を読まないため、remainder は全 `u128` を覆う。

proof は 1 件あたり **600 秒以内・ピーク RSS 4 GiB 未満**を予算とする。
`AL_KANI_HARNESS_GROUP=avi-clock-advance AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
で 2 proof を実行する。予算を超えた場合は Pass にせず、Symex/Solver/
memory のどこで停まったか、縮小しない理由、代替境界を記録する。

## 境界と入力分割

入力領域は `dwSampleSize` の有無で二分し、合わせて全 case を覆う。

1. `avi_tick_advance_sampled_exact`: `dwSampleSize != 0`。`dwScale` と
   `dwSampleSize` は全 `u32`、payload length は全 `u32`、初期 remainder は
   `0 <= remainder < dwSampleSize` の全 `u128` 値。商と剰余の正確さ、
   remainder 更新、`i64::MAX` を含む受理/拒否境界を検証する。
2. `avi_tick_advance_unsampled_exact`: `dwSampleSize == 0`。`dwScale` は
   全 `u32`、payload length と remainder は関数が読まない全値を置き、
   `dwScale` だけを返し remainder を変更しないことを検証する。

`len` を全 `usize` に広げない。AVI chunk size は `u32` で、parser は
その size から payload slice を作る。全 `usize` は到達不能な内部領域で、
`u128` numerator の overflow を人為的に導く。反対に `u32` への制限は
製品入力を弱めず、chunk size の型がそのまま根拠になる。remainder の
初期値を任意の `u128` にしない理由も同じで、parser/caller を通る限り
0 または前回の剰余であり、`dwSampleSize` 以上にはならない。

## solver 戦術(境界確定後の実行技術選定)

入力領域・境界・oracle は上記で確定し、ここではそれらを変えずに実行技術だけを選ぶ。
`dwSampleSize != 0` 側は、全 bit 幅が symbolic のままの変数除数除算(`u128` numerator /
`u32` 拡張 divisor)を含む。bit-blast した CDCL SAT では非線形 bitvector 算術の入出力関係を
辿る必要があり、解くべき assertion とは独立に回路推論が支配的な cost になる。

実測(このディレクトリの `kani-initial/`・`kani-experiment1/`):

- cadical(kani default)では 2 回とも 600 秒 timeout。symex は 0.5 秒で終わり、
  solver instance ごとに 3〜103 秒を要し、4 instance 目以降が完了しない。
  停止したのは solver 段であって、symex や memory ではない(ピーク RSS 約 157 MiB)。
- oracle から primitive 整合性の確認(`quotient * divisor + r == numerator` と
  primitive `%` の下界。Rust の `/`/`%` 意味論が保証するもので、production の
  配線の保証を増減しない)を外しても timeout は変わらなかった。
  したがって cost の原因は oracle の問題数ではなく除算回路そのものにある。
- 同じ `.out`・同じ入力領域のまま solver だけを替えると、bitwuzla 0.9.1 は
  direct cbmc で 9.3 秒、z3 5.3.3 でも 47.4 秒で全 query を完了した。
  canonical の `cargo kani --solver bitwuzla` では verification time 1.8〜8.4 秒で
  `VERIFICATION:- SUCCESSFUL` となった。

この結果から、sampled proof には `#[kani::solver(bitwuzla)]` を harness attribute
として宣言する。solver は証明技術であって保証の一部ではなく、入力領域・assume・
oracle・境界を狭める変更ではない。attribute は harness と一緒にレビューされ、
canonical runner は solver を指定しないため attribute がそのまま使われる。
環境依存は新たに bitwuzla binary(0.9.1、WSL の `~/.local/bin`)を必要とし、
不在環境では kani が失敗し lane は fail-closed の not_run になる。
unsampled proof は除算を含まず、cadical default で数秒のままとする。

mutation 検出では、production と oracle の式が一致しなくなるため syntactic
unification が効かず、solver が非線形 modular 算術の反例探索を実際に行う。
この cost は unmutated proof より大きくなりうることを事前に記録しておく。

## 局所証明と実装への接続

proof は production の `tick_advance` を直接呼ぶ。`assume` は
`dwSampleSize != 0` の場合の remainder 事前条件だけで、stub、製品
コードの `cfg(kani)` 置換、unwinding assertion 無効化は使わない。
oracle は符号なし `u128` の Euclidean division で商・剰余を計算し、
`i64::MAX as u128` と比較する。`sample_size == 0` の complement proof
を合わせ、入力分割に穴を残さない。

接続条件は二つある。第一に、packet length が `u32` chunk size 由来である
ことは `Chunks` と `avi_chunk_step` の型・境界 proof が支える。第二に、
remainder が 0 から始まり毎回正規化されることは `packet_ticks` の初期化と
`tick_advance` の剰余更新から成る。後者の多 packet 累積、stream 間分離、
開始 tick との合成はこの proof だけでは証明せず、proptest integration と
既存の start tick proof に留める。任意長 packet 列の invariant は Lean
候補であって、この slice の Required ではない。

runtime では remainder 跨ぎの具体例、`i64::MAX` ちょうどの商の受理、
その 1 packet 分超過の拒否を通常 test で確認する。これらは接続と
境界例の証拠であり、全域証明の代替ではない。

## 除外と残留リスク

この slice は packet 増分の 1 step を証明する。複数 packet の累積、
interleaving をまたぐ stream 分離、開始 tick との加算、video frame
selector、PCM 抽出、parser integration、diagnostics、I/O、allocation、
公開 API 全体 no-panic は未証明領域に残す。MP4 stream-copy へ直接拡張
しない。`stream_timings` の `start_tick` 表示は `i64::from(start) *
i64::from(scale)` を直接行う既存コードであり、この slice では変更しない。
その算術と `avi_stream_start_tick` の関係は別の設計課題として扱う。

## Mutation による検出能力

採用後、remainder carry を外す mutation（分子へ remainder を足さない）
を一時的に入れ、少なくとも `avi_tick_advance_sampled_exact` が反例を
検出することを確認する。必要なら overflow を wrapping/cast で受理する
mutation も試す。検出後は対象ファイルを byte-for-byte で復元し、同じ
group を再実行して Pass を確認する。
