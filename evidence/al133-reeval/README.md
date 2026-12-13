# AL#133 mixed-radix FFT 回帰の現行 pin 再評価

## 判定

終了形は **(a) 現行 pin で解消済み**。exact regression shape（template 2,400,000 / signal 2,400,240）は 5 回すべて `fft_len()==0` で、plan 経路が `NccDirect` に戻っている。`plan.ncc` 中央値は 136.07ms（範囲 134.93–136.85ms）で、upstream Issue #265 の 134.95ms との差は +0.83%、AL#133 で観測した回帰時の 218.61ms からは -37.76% だった。production path はこの shape を使い続けているため、obsolete ではない。

## 対象 pin と production path

- AudioLens base: `d3b7428095b9f8a6c1f04f183c2c1823f5dbe69d`（作業開始時 `origin/main`）
- Cargo.lock resolved ruviform pin: `60519d022002566c737d53eb7994baef61b3cd4f`
- 作業仕様が参照していた `41b54eccc860dd2b91ed1620d6b8272464b9391b` は、実測した現行 pin の ancestor だった。`41b54ecc..60519d02` に `crates/ruviform-numeric/src/corr.rs` の変更 commit はなく、現行 pin でも calibrated `fft_cost_units` / `prefers_direct` と shape 2,400,000/2,400,240 を `NccDirect` に固定する unit test が存在する。
- production path は `FullNcc` → `CorrelationPool::ncc` → `CorrelationPlan::new_ncc` を使う。frozen baseline の canonical manifest では source `IN-#3` が 2,400,000 frames、capture `IN-#1` / `IN-#2` が 2,400,240 frames で、対応する locate artifact に `full_ncc` evidence が残る。exact shape は production input で現役である。

## 環境

- Windows 11 Pro 10.0.26300 / x86_64
- CPU: Intel Core i9-9900K 3.60GHz / 16 logical cores
- toolchain: rustc/cargo 1.99.0（mise 管理）
- コマンド: `mise exec -- cargo run --release -p al-locate --example bench_reeval`
- 生ログ: [bench-reeval-5runs.txt](bench-reeval-5runs.txt)

## `bench_reeval` の結果

harness は現行 API でコンパイルできた（`mise run check al-locate` Pass）。修正はしていない。各 process 内の値は harness 仕様どおり反復の最小値で、表は独立した 5 process の中央値と範囲である。

| shape | template | signal | fft_len | plan build 中央値 | workspace 中央値 | ncc 中央値 | ncc 範囲 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| narrow_lo | 512 | 64,000 | 65,536 | 0.41ms | 0.50ms | 1.69ms | 1.67–1.79ms |
| narrow_hi | 512 | 132,000 | 147,456 | 4.01ms | 0.29ms | 4.98ms | 4.82–6.17ms |
| widen_mid | 512 | 580,000 | 589,824 | 17.16ms | 0.02ms | 29.94ms | 27.25–38.31ms |
| widen_hi | 512 | 1,050,000 | 1,105,920 | 34.53ms | 0.03ms | 88.51ms | 67.89–116.29ms |
| full | 512 | 2,400,240 | 2,457,600 | 77.70ms | 0.04ms | 226.94ms | 216.43–232.24ms |
| band_win | 4,800 | 8,640 | 10,240 | 0.26ms | 0.12ms | 0.21ms | 0.21–0.22ms |
| method（exact regression shape） | 2,400,000 | 2,400,240 | **0** | 0.00ms | 0.00ms | **136.07ms** | 134.93–136.85ms |

exact shape の 5 回の `ncc` は 135.74 / 134.93 / 136.85 / 136.49 / 136.07ms だった。`fft_len()==0` は 5 回とも不変で、direct mode では FFT plan build と workspace 確保が計測表示上 0.00ms になる。返却 curve length は毎回 241 で、計測区間が空実行ではない。

比較基準との差は次のとおり。upstream Issue #265 evidence の 134.95ms に対して +1.12ms（+0.83%）、AL#133 前の direct 実測 134.38ms に対して +1.69ms（+1.26%）、AL#133 の回帰時 218.61ms に対して -82.54ms（-37.76%）だった。5 回の spread は 1.92ms（中央値比 1.4%）で、回帰時との差は run-to-run noise より大きい。引用元の upstream evidence には環境詳細がないため、絶対時間の一致は同程度へ戻った補助証拠とし、主証拠は consumer pin での `fft_len()==0` と plan 経路時間の再現である。

`bench_direct` が出す公開 `ncc_direct` の値は upstream warning どおり plan 内部 direct kernel と access pattern が異なるため、判定には使わなかった。結論は `CorrelationPlan` 経路の時間と `fft_len` に限定する。

## `bench-frozen --test` smoke

`mise run bench-frozen --test` は exit 1 だった。生ログは [bench-frozen-test.txt](bench-frozen-test.txt)。kernel 4 cell はすべて pass だったが、pipeline 3 cell は `fingerprint_pin_diffs=11` による `errors>0` で fail だった。いずれも `lag_mismatch=0`、`fingerprint_rep_divergence=0`、`stage_failed=0`、`run_error=null` で、性能 ratio は threshold 内だった。

| cell | verdict | ratio / norm ratio | 備考 |
| --- | --- | ---: | --- |
| kernel/full_ncc | pass | 49.48（min 33.74） | errors 0 |
| kernel/band_ncc | pass | 11.31（min 6.703） | errors 0 |
| kernel/gcc_phat | pass | 38.76（min 29.844） | errors 0 |
| kernel/spectral_envelope | pass | 12.02（min 6.341） | errors 0 |
| pipeline/e2e | fail | 7.309（max 8.85）、locate 4.201（max 4.97） | fingerprint pin diff 11 |
| pipeline/avi | fail | 8.559（max 9.11）、locate 4.593（max 5.07） | fingerprint pin diff 11 |
| pipeline/mp4 | fail | 9.860（max 13.58）、locate 3.907（max 5.4） | fingerprint pin diff 11 |

この smoke は性能比較の補助証拠であり、Pass ではない。full `bench-frozen` は NotRun。

## 残りの制約

- `bench_reeval` は synthetic sine input の plan 単位計測であり、decode、worker scheduling、channel 並列、後段 analysis を含まない。
- CPU 周波数とメモリ帯域のどちらが direct kernel を制限しているかはプロファイルしていない。ここで確認したのは、現行 pin で direct mode が選ばれ、時間が upstream evidence と同程度に戻ったことである。
- pipeline fingerprint pin diff の artifact hash reverse-check は本 slice の範囲外。既存 baseline review と同じ 11 件だが、今回の smoke だけでは rev stamp への完全帰属を証明していない。
