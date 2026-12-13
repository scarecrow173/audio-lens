---
id: "EVID-uM3qVsXzRwPnYjKbHgTf"
type: "evidence"
status: "approved"
title: "検証記録: 性能計測・最適化・baseline 管理"
created: "2026-11-19"
updated: "2026-11-30"
owners: []
relations:
  source: []
  changes:
    added: []
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on: []
  blocks: []
  supersedes: []
  superseded-by: []
  related: []
  refines: []
  refined-by: []
  derives-from: []
  derived-by: []
  verifies: []
  verified-by: []
  references: []
  defers: []
  deferred-by: []
---

# 検証記録: 性能計測・最適化・baseline 管理

特性化・最適化・等価性ゲート・baseline 管理に関する検証の事実記録。

## 特性化と baseline 構築

- AL#98 の run matrix(canonical + variant-*×5 + small + resume + aa の 9 run)で baseline を固定。全体で約 40 分・生成物 ~20GB。
- `tools/baseline/` の `capture.mjs`(run matrix 実行)、`compare.mjs`(contracts.json による golden/index 比較、閾値 rel 1e-9/abs 1e-12)、`lib/store.mjs`(al-dataset 読取)、`lib/procmon.mjs`(子プロセス CPU/RSS ポーリング)を構築。
- `crates/al-analysis/examples/bench_alloc.rs` で counting allocator による代表処理の alloc 計測。
- `baseline/` 成果物: environment.json / inputs.json / config.json / coverage.json / contracts.json / runs/*/ / bench/。

## 階層的位置合わせ(locate)

- canonical e2e 368.0s→186.8s、locate stage 270.2s→87.6s、`window_anchors_in` 252.0s→68.0s。
- Golden 比較(9 run、rel 1e-9/abs 1e-12): 全 run 0 diffs(bit-exact 維持)。

## caller 側最適化

- `analyze_pair` ~691.2→581.0ms(-15.9%)。STFT -13.22%/-12.51%(1M/512k)。`prepare_residual` 19.3→7.1ms(-63.2%)。`lstsq solve` の 2 列回帰は承認済みトレードオフとして記録。

## Ruviform 置換の性能影響

- AL#101: e2e ネット -1.7%(124612→122529ms)。locate -2.8%、reference_analysis +24.8%(band_gain 3rd-octave×窓 NCC ~380ms/pair + f0 corr0 sweep)、expensive_analysis +18.6%。カーネル単位は corr0 sweep 4.0x、NCC plan +23%、conv +45% 等の scalar 化トレードオフ。
- AL#104: e2e 8/9 run で中立〜改善(-8.2%〜+0%)。`bench_dsp` legacy_fft 4M 325.0ms→ruviform fft 184.6ms/plan 再利用 120.6ms/rfft 68.5ms、`bench_residual` sub_scaled 1src -19%・2src -53%。
- AL#133 mixed-radix: canonical e2e +10.2%/locate +17.1% の net 回帰。変換長 narrow_lo 65536→64000(-2.3%)、narrow_hi 262144→135000(-48.5%)、widen_mid 1048576→583200(-44.4%)、widen_hi 2097152→1062882(-49.3%)、full 4194304→2430000(-42.1%)。tpl≈sig メソッドは direct→FFT 反転で ncc 134.38→218.61ms(+63%)。これは AL#133 当時 pin の歴史記録である。
- AL#133 再評価(2026-12-13、ruviform `60519d022002566c737d53eb7994baef61b3cd4f`): exact shape 2,400,000/2,400,240 は `fft_len()==0` の direct mode に戻り、`plan.ncc` 中央値 136.07ms(5 run、範囲 134.93–136.85ms)。upstream Issue #265 evidence 134.95ms との差は +0.83%、回帰時 218.61ms 比では -37.76%。根拠は `evidence/al133-reeval/README.md`。

## frozen benchmark baseline review（AL#127 / ruviform `ef848f5c`）

- 対象 tuple: AudioLens `6b5c2e662c1ec450861fb9109d49ffce2dcf4209` / ruviform `ef848f5c12a7b31a86c4c8a7196c22a1517a1f11` / Windows x86_64 / rustc 1.99.1 / 16 cores。詳細は `evidence/al127/ef848f5c-baseline-review/baseline-review.md`。
- repin前 `bench-frozen` は pipeline 3 cell で fingerprint pin diff 各 11 により fail だった。本 review で 11件/cell が decoder/feature provenance rev stamp に完全帰属することを artifact hash reverse-check で確認し、added/missing path 0、lag/stage/rep divergence 0、artifact 構造・decision path の未説明差 0 を確認した。
- candidate（promotion 採用 run、wall 316,739ms）の measured は kernel ratio 69.967/11.005/54.734/12.176（full_ncc/band_ncc/gcc_phat/spectral_envelope）、pipeline norm ratio 6.190/5.779/8.779（e2e/avi/mp4）、locate norm ratio 3.469/3.085/3.693。いずれも旧 pinned baseline の閾値内だった。
- 初回 candidate の AVI cell は wall median 18.880s・最大 30.837s と分散が大きかったが、filtered probe では median 10.394s、再実行 candidate では 9.632s だった。初回を持続的退行と断定せず、promotion には再実行 candidate を採用した。
- repin後 `mise run bench-frozen` は exit 0、wall time 339,222ms、7 cells pass。pipeline wall median は e2e 9.938s、AVI 10.644s、MP4 16.078s。norm ratio は 6.005/6.431/9.714、locate norm ratio は 3.295/3.551/3.454 で、repin後 pin の閾値内だった。pipeline fingerprint pin diff は 0、lag/stage/rep divergence 0。

## frozen benchmark baseline review（AL#127 / ruviform `36867def`）

- 対象 tuple: AudioLens `1ef0d4534afe8867f86d22343c26ce47a6ea266e` / ruviform `36867defc8db395768ddf397bfe746466dcb8542` / Windows x86_64 / rustc 1.99.1 / 16 cores。詳細は `evidence/al127/36867def-baseline-review/baseline-review.md`。
- repin前 `bench-frozen --test` は pipeline 3 cell で fingerprint pin diff 各 11 により fail だった。本 review で 11件/cell が decoder/feature provenance rev stamp に完全帰属することを artifact hash reverse-check で確認し、added/missing path 0、lag/stage/rep divergence 0、artifact 構造・decision path の未説明差 0 を確認した。
- candidate（promotion 採用 run、wall 323,304ms）の measured は kernel ratio 66.480/12.406/58.686/11.681（full_ncc/band_ncc/gcc_phat/spectral_envelope）、pipeline norm ratio 5.897/6.073/9.052（e2e/avi/mp4）、locate norm ratio 3.312/3.378/3.599。いずれも旧 pinned baseline の閾値内だった。
- 初回 candidate の AVI cell は 1 rep で `Export: アクセスが拒否されました。 (os error 5)` を返し errors=9 だったため採用しなかった。再実行では AVI を含む全 cell errors=0 であり、初回を持続的退行や behavior diff と断定せず、promotion には再実行 candidate を採用した。
- repin後 `mise run bench-frozen` は exit 0、wall time 295,026ms、7 cells pass。pipeline wall median は e2e 9.171s、AVI 9.177s、MP4 14.234s。norm ratio は 5.526/5.530/8.577、locate norm ratio は 3.001/3.012/3.305 で、repin後 pin の閾値内だった。pipeline fingerprint pin diff は 0、lag/stage/rep divergence 0。

## PcmView 計測

- mmap `open` p50 81–86µs。全長 materialize(debug、N=30): 36MB baseline 248ms/mmap view 219ms/owned view 161ms、368MB 2548ms/2242ms/1584ms。Owned が mmap より p50 高速だが alloc bytes 半分で mmap-first 維持。

## 計測ノイズの管理

- 並行負荷時は span busy/call が 3-6 倍に膨らむため、初回 `*-pre133.json`(canonical 208.2s/small 223.1s)を棄却しアイドル時 `*-pre133b.json` を採用。初回で「canonical -32%」と読めたのは計測誤差。

## 未検証・制約

- baseline の詳細ベンチマーク(criterion)は `target/criterion` 参照で baseline にはサマリのみ。
- 性能比較の #98 基準との定量追跡は tools/baseline 資産の対象。
- AL#133 の direct-mode 回帰は現行 pin `60519d022002566c737d53eb7994baef61b3cd4f` で解消済み。更新根拠は `evidence/al133-reeval/README.md` の consumer 再計測で、exact shape が `fft_len()==0`・`plan.ncc` 中央値 136.07ms に戻ったことを確認した。当時の canonical e2e +10.2%/locate +17.1% は歴史記録として残し、現行 pin での e2e 再計測は本記録では扱わない。
