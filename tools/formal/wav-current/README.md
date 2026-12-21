# WAV の再検証記録

対象は AudioLens `dd40ba485e8bbb08ee45c1393837ec61152772aa` の
`crates/al-media/src/wav.rs`。過去の `113354b5` に対する観測は
`../inputs.lock` と `../fixtures/` に残す。現行ソースとの一致はこのディレクトリの台帳で検査する。

## 差分と保証範囲

- `587bfe30` は decode_samples の長さ不一致を扱う proof を追加した。
- `88eca165` は wav_layout で解析済み fmt の本文と最大2件の bext 位置を保持する。
  fmt の解析成功時に本文も保存するため、必須チャンク確認後の本文取得は同じ fmt に対応する。
  チャンクの役割判定、必須チャンクの選択、writer のヘッダー生成と終了サイズ計算は変わっていない。
- Kani は WAV-FMT-005 と WAV-WRITER-009 の構造に関する4 harness を再検証した。
  wav_layout 全体、BWF の意味、実 I/O、全 pack の再証明やコスト更新は含まない。
  native の unit・integration・property tests は実行したケースに対する別の観測である。

## 再実行

1. clean な wav.rs の原本をバイト列で保存する。mutation-ledger.json の各行について
   from が1箇所だけ一致することを確認し、to に置換する。
   AL_KANI_HARNESSES に harness、AL_KANI_LOG_DIR に個別の出力先を指定し、
   `mise run test-formal-kani` を実行する。exit 1 と対象 assertion の失敗を確認し、
   成否にかかわらず毎回原本を書き戻し、バイト列と SHA-256 を照合する。
2. AL_KANI_HARNESSES を解除し、AL_KANI_HARNESS_GROUP に順に `wav-fmt`、
   `wav-writer-structure` を指定して同タスクを実行する。post_revert は復元後の
   group 実行から対応する結果を記録する。padding と RIFF サイズは同一 harness を共有する。
3. Windows で native-checks.json の command を順に実行する。
   raw_sha256 は元ログ、log_sha256 は同梱した判定行の抜粋（LF）の SHA-256。
   台帳の SHA-256 は validate-matrix.mjs で固定する。
4. `mise run check-formal-registry` を実行する。過去の原本照合には全履歴で
   `node tools/formal/validate-matrix.mjs --verify-source` を使う。
