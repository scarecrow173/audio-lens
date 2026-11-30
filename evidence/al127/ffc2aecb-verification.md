# AL#127: Ruviform `ffc2aecb` の検証記録

## 候補と検証環境

- Ruviform 固定候補・`Cargo.lock` resolved SHA・UI vendor `REV`:
  `ffc2aecb03355c5eaecc90373d5441e33a27ee17`。
- AudioLens: `chore/127-ruviform-pin-ffc2aecb`、
  pin と実行対象の commit `dfa778dc22bb19900173b78df00f2a5200114441`。
  後続の証拠コミットは文書のみ。開始時と最終検証前に `git fetch origin main` し、
  `e60d7417094d3a9c550427e2e52d7cc0737791ed`（AL PR 322 統合後）を取り込んだ。
  再 fetch でも同一 SHA。起稿時の base `0771c8d90f1cae4223d112b5994fd744f24830dd` から
  進んでいたが、更新前の pin は `f4d1334ef22af7b9781b27166c763512e8b1f44c` のまま。
- Windows 11（NT 10.0.26300）、x86_64 MSVC、headless。mise 2026.11.2、
  rustc/cargo 1.99.1、rustfmt 1.10.0-stable、Clippy 0.1.99、Node.js 26.12.1。
  正規のローカル検証は mise task。以下の Git・GitHub・Cargo tree は補助証拠。

`git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は各回 exit 0。

| JST | stdout |
| --- | --- |
| `2026-12-01T04:54:01+09:00` 開始時 | `ffc2aecb03355c5eaecc90373d5441e33a27ee17 refs/heads/main` |
| `2026-12-01T04:55:47+09:00` 最終検証前 | `ffc2aecb03355c5eaecc90373d5441e33a27ee17 refs/heads/main` |
| `2026-12-01T05:02:13+09:00` drift 確認 | `4ad7e1e1bbadbac4c018fdd01689bf765eb5b491 refs/heads/main` |
| `2026-12-01T05:03:39+09:00` 再確認 | `4ad7e1e1bbadbac4c018fdd01689bf765eb5b491 refs/heads/main` |

`ffc2aecb..4ad7e1e1` は [Ruviform PR 1110](https://github.com/scarecrow173/ruviform/pull/1110)
の 1 commit・13 files（+1,467 / −31）。read-only Git object と GitHub compare API の
結果は一致した。CLAP/VST3 の RFDP 動的 parameter fixture と E2E、および実装記録と mise の
テスト設定を追加した差分で、文書だけの更新ではない。この fixture は AL lock の外にあり、
実走した tuple もこの差分を含まない。Coordinator 承認により target・作業ブランチ・文書名を
維持する。`ffc2aecb` は固定候補であり current main ではない。`4ad7e1e1` は後続 pin 候補とする。

## upstream 差分と AL 依存の対応

参照 clone を更新せずに `git merge-base --is-ancestor`、`git log --reverse`、
`git diff --stat`、`git diff --name-status`、個別 commit/ファイルの差分を確認した。
`f4d1334e..ffc2aecb` は祖先からの前進で、8 commits・47 files（+4,664 / −299）。
`c3f1eee2..ffc2aecb` は `ffc2aecb` の 1 commit。協調 capture の仕様・設計・検証仕様・
実装記録の 4 文書と closeout evidence 1 件だけで、実装差分はない。

| commit | 差分と適用範囲 | AL での扱い |
| --- | --- | --- |
| `111605bb`, `f364f3f1`, `ffc2aecb` | [rf1072](https://github.com/scarecrow173/ruviform/issues/1072) の Created negative と Initialized positive。前者は実 ABI の初期化前に token を発行せず、後者は明示 opt-in の CLAP/VST3 `test_stateful` で agreement を実測。closeout は既存証拠と AC の照合であり、候補 SHA の再計測ではない。 | fixture は lock 外。一般の plugin や AL の capture 品質への適用なし。 |
| `91e78980` | [rf1090](https://github.com/scarecrow173/ruviform/issues/1090) の host-owned snapshot、non-RT query/refresh、wire v12 → v13 の追加契約。 | plugin-core/host は推移コンパイル。plugin-export と本番 L1 runner の挙動は対象外。 |
| `6d1a121a` | bridge が host の capability generation と binding generation を別々に検査し、plan の受理前に古い token を判定する。 | core/bridge は推移コンパイル。AL の parameter write としては使わない。 |
| `c3f1eee2` | CLAP/VST3 が初期化後の live instance を non-RT で走査し、所有値の行を返す。初期化後の静的 fixture は検証範囲に含むが、動的追加・削除は含まない。 | plugin-core の契約は推移コンパイル。実 ABI adapter/test crate は lock 外。 |
| `67895b6c` | 仮想 capture driver の content gap の zero-fill 範囲を frame quantum から導出する。device 側 test、provisioning script、設計と証拠が付随。 | driver・OS endpoint・device crate は lock 外。AL のファイル解析上の欠測とは別契約。 |
| `54cdc796` | [rf1009](https://github.com/scarecrow173/ruviform/issues/1009) の xrun matrix を既存 [Windows run](https://github.com/scarecrow173/ruviform/actions/runs/46441303988/attempts/1) に同期。content-gap negative は Pass、overflow positive は Fail のまま。 | 文書・証拠の更新。先行 run の job success は対象 SHA や AL の xrun 検証にならない。 |

直接利用は `crates/al-media/src/ruviform_backend.rs` の media/audio ingest と
`crates/al-analysis/tests/rf628_oracle.rs` の deterministic PCM fixture を確認した。
`crates/**/*.rs` で plugin・audio device・offline・coordinated capture・parameter snapshot
の focused search を行い、直接利用は見つからなかった。差分に media IO、audio-core、
audio-test、observability、UI/GPUI の実装変更はない。lease 内の Rust 2 ファイルは未変更。

`mise exec -- cargo tree --locked -p al-analysis -i <package>`（補助、各 exit 0）で
`ruviform-plugin-core`、`ruviform-plugin-host`、`ruviform-audio-plugin-bridge` が
`ruviform-audio-test` から AL の dev-dependency に接続することを確認した。
`ruviform-plugin-{clap,vst3,export,test-clap,test-vst3}` と `ruviform-audio-device` は
`Cargo.lock` の Ruviform Git source 25 件に含まれない。

## 実行結果

コマンドに対する結果。各行は上記 Windows 環境の実測で、テスト件数は実行された成功件数。
setup/fetch は回帰の Pass ではなく、実行の前提を確認した記録である。

| 要件 | コマンド | exit | 結果 |
| --- | --- | ---: | --- |
| PIN | `node tools/update-ruviform-rev.mjs ffc2aecb03355c5eaecc90373d5441e33a27ee17` | 0 | `f4d1334e… -> ffc2aecb… (25 packages)`。 |
| PIN | `mise run sync-ui-deps` | 0 | `synced ruviform ui/* @ ffc2aecb03`。 |
| PIN | `mise exec -- cargo fetch --locked` | 0 | 補助。locked fetch 成立。 |
| PIN | `mise run check-ruviform-lock` | 0 | Pass。25 パッケージが固定候補へ収斂。 |
| PIN | `mise run check-ruviform-rev` | 0 | Pass。`lockfile-primary, REV match`。 |
| PIN | `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | 補助。vendor の実在と `REV` 一致を確認。 |
| PIN | `mise run verify-toolchain` | 0 | Pass。rustc/cargo と rustfmt/Clippy の解決を確認。 |
| UI | `mise run setup-ui` | 0 | `ui/node_modules` 不在のため復元。npm が 10 packages を導入。 |
| AL | `mise run fmt` | 0 | Pass。Rust 整形差分なし。 |
| AL | `mise run check al-media` | 0 | Pass。全 target の型検査。 |
| AL | `mise run test al-media` | 0 | Pass。234 件（AAC 6、MP4 32、ingest 10、golden 12 を含む）。 |
| AL | `mise run check al-analysis` | 0 | Pass。分析と dev-dependency の型検査。 |
| AL | `mise run test al-analysis` | 0 | Pass。151 件。`rf628_oracle` 7 件（独立 fixture 比較、f64、長尺、gap/NaN/Validity、75.23 秒）、avsync 7 件（stream clock/provenance を含む）。 |
| AL | `mise run check al-service` | 0 | Pass。サービスの型検査。 |
| AL | `mise run test al-service` | 0 | Pass。11 件。Dataset query、cancel/resume、export を含む。 |
| AL | `mise run check al-cli` | 0 | Pass。CLI の型検査。 |
| AL | `mise run test al-cli` | 0 | Pass。50 件。CLI/CLI control、OBS、export を含む。 |
| OBS | `mise run test al-cli --test obs_noninterference` | 0 | Pass。2 件、失敗・無視 0、wall 18 秒（Git Bash の秒単位、test harness 16.75 秒）。 |
| UI | `mise run check-cli-headless` | 0 | Pass。CLI headless 依存木に禁止対象の GUI/GPU/WebView framework なし。 |
| AL | `mise run test-formal` | 0 | Pass。MP4/AVI 7 件、WAV 7 件。AL の proptest であり、Kani や上流の proof ではない。 |
| UI | `mise run check al-gui` | 0 | Pass。既定 feature の型検査。 |
| UI | `mise run lint al-gui` | 0 | Pass。既定 feature、warnings denied。 |
| UI | `mise run test al-gui` | 0 | Pass。100 件。ViewSpec/Theme、デスクトップ、service/scenario を含む。 |
| UI | `mise run check-ui` | 0 | Pass。vendor 同期照合と TypeScript 型検査。 |
| UI | `mise run test-ui` | 0 | Pass。113 件・36 suites（失敗・skip 0）。 |
| UI | `mise run check-ui-gpui` | 0 | Pass。`gpui-test` feature、全 target。 |
| UI | `mise run lint-ui-gpui` | 0 | Pass。`gpui-test` feature、warnings denied。 |
| UI | `mise run test-ui-gpui` | 0 | Pass。118 件。Fake/GPUI parity 12 件と GPUI scenario 5 件を含む。 |
| UI | `mise run build-ui-gpui` | 0 | Pass。`gpui` production feature で `al-desktop` を Native Build/Link。GPUI fork は `v0.2.2-rf2` / `b3144f286b942fbb5f478da73db13a826cef054a`。 |
| UI | `mise run test-ui-gpui-real-headless` | 0 | Pass。blocked-probe の形状のみ。9 ケースすべて `NotRun` / `environment_blocked`、`environment_kind=deterministic-backend`、`real_window_session=not_started`。wall 110.54 秒。 |
| EVIDENCE | `mise exec -- prek run --all-files` | 0 | Pass。文書を含む staged tree と追跡済みファイルを検査。Windows 名検査 hook は対象なし、ファイル修正なし。 |

DIFF は Git object と依存木の照合で Pass。EVIDENCE の rev-watch 3 点と実行記録の
ローカル参照 20 件、`git diff --check` は補助検査で exit 0。

OBS の個別 lane は、ログ状態を変えて実際の AL CLI を実行し、解析値と CLI/export の
比較を行った Consumer oracle である。対象は `dfa778dc22bb19900173b78df00f2a5200114441`
と resolved `ffc2aecb03355c5eaecc90373d5441e33a27ee17` の組合せに限る。
上流 OBS 差分、rf281、Synvelis、cross-consumer tuple の検証ではない。

GPUI の各 feature lane で Cargo が未変更の `proc-macro-error2 v2.0.1` の将来互換性を
警告した。各 lane の exit は 0 で、警告抑制や依存変更は行っていない。

blocked-probe は Coordinator が許可した `evidence/al219/gui-real-headless.jsonl` のみ
一時生成した。出力の AL SHA は候補 commit と一致した。観測後に元バイトを復元し、
前後とも 6,186 bytes、SHA-256
`c4c369e650378c7da3a3c5a193c7432c4727c9f67faeb6ef89f62109270e97af`
と `git diff --quiet HEAD -- evidence/al219/gui-real-headless.jsonl` の exit 0 を確認した。
復元したファイルはこの差分に含まれない。

## 証拠の適用範囲と残件

- `gh run list -R scarecrow173/ruviform --commit ffc2aecb03355c5eaecc90373d5441e33a27ee17`
  は exit 0 で `[]`。同 SHA の check-runs と commit status も 0 件。upstream `ci` は
  NotRun/unknown、exact `consumer-verify` は NotRun（未観測・dispatch なし）。
  [独立 Consumer 運用 rf294](https://github.com/scarecrow173/ruviform/issues/294) の Issue
  状態は Closed だが、本候補の独立結果は未確認。別 SHA の成功を流用しない。
- `lint al-media` / `lint al-analysis` は NotApplicable / NotRun（対象 Rust 未変更）。
  Kani と Ruviform 側 formal の再実行は本 slice の非必須につき NotRun。
- Windows の実 Window/Pixel/OS 入力/IME/DPI は NotRun。提供機能の GUI-L2 最終受入は
  Coordinator が interactive Windows runner で行う。環境不在は Unsupported としない。
- macOS/Linux OS-L1、3 OS 統合、Synvelis・cross-consumer tuple、exact consumer-verify は
  Deferred / NotRun。Coordinator が対象 SHA の通常 CI と独立結果を確認する。実 Plugin・
  Device と外部 runner は AL の新規消費なし。この slice の EXT-L3 判定には含めない。
- `Cargo.lock` は指定 helper が生成した Ruviform source fragment のみ（+25 / −25）。
  package 数は 25 → 25、無関係な package/version/source の差分なし。manifest は全て未変更。
  `ui/vendor/ruviform/` は gitignore 済み。docs index は変更・再生成していない。

Windows ローカルで検証した範囲では候補を採用する。ローカル検証は変更範囲の証拠であり、
統合受入は merge 後の対象 SHA に対する CI 結果で判定する。

## 復帰条件

候補に起因する独立 oracle の退行、API 不適合、lock/vendor 不整合が確認され、
許可範囲で解消できなければ採用を止める。helper へ直前 SHA
`f4d1334ef22af7b9781b27166c763512e8b1f44c` を渡し、`mise run sync-ui-deps`、
`mise run check-ruviform-lock`、`mise run check-ruviform-rev`、vendor 必須照合と
原因 lane を再実行する。採用できない場合は PR を作らず Coordinator に報告する。
