# AL#127: Ruviform `4ad7e1e1` の検証記録

## 候補と環境

- Ruviform 固定候補、`Cargo.lock` resolved SHA、UI vendor `REV`:
  `4ad7e1e1bbadbac4c018fdd01689bf765eb5b491`。
- AudioLens: `chore/127-ruviform-pin-4ad7e1e1`、実行対象の pin commit
  `14ac8829cf5942945c5723e251a92c096e62f880`。後続の差分は文書と証拠のみ。
- AL の `origin/main` は作業前と最終検証前の `git fetch origin main` と
  `git merge --ff-only origin/main` でいずれも
  `a5adf7ac64bf6cf2c6722b99fb726ec1c3abac03`（PR 323/324 統合後）。両回 exit 0。
- Windows 11（NT 10.0.26300）、x86_64 MSVC、headless。mise 2026.11.2、
  rustc/cargo 1.99.1、rustfmt 1.10.0-stable、Clippy 0.1.99、Node.js 26.12.1。
  回帰の正規入口は mise task。Git・GitHub・Cargo tree と locked fetch は補助証拠。
  `target` は mise 経由の Cargo 実行で mbx 管理先へリンクされた。出力先を指定・変更していない。

`git ls-remote https://github.com/scarecrow173/ruviform.git refs/heads/main` は各回 exit 0。

| JST | stdout |
| --- | --- |
| 2026-12-01T11:33:46+09:00（開始時） | `4ad7e1e1bbadbac4c018fdd01689bf765eb5b491 refs/heads/main` |
| 2026-12-01T11:35:04+09:00（最終検証前） | `4ad7e1e1bbadbac4c018fdd01689bf765eb5b491 refs/heads/main` |
| 2026-12-01T12:09:50+09:00（再照合） | `4ad7e1e1bbadbac4c018fdd01689bf765eb5b491 refs/heads/main` |

3 回の観測で drift はない。同時刻の AL `git ls-remote origin refs/heads/main` も
`a5adf7ac64bf6cf2c6722b99fb726ec1c3abac03`（exit 0）。

## 差分と AL 依存の対応

読み取り専用の Ruviform clone で `git merge-base --is-ancestor`（exit 0）、
`git log --oneline`、`git diff --stat`、`git diff --name-status` と個別差分を確認した。
`ffc2aecb..4ad7e1e1` は 1 commit、13 files（+1,467 / -31）。
GitHub compare API は `ahead`、1 commit、13 files を返し、
[上流 PR 1110](https://github.com/scarecrow173/ruviform/pull/1110) の merge commit は固定候補と一致した。

| 変更範囲 | 実測した差分と AL への影響 |
| --- | --- |
| `ruviform-plugin-test-clap` / `ruviform-plugin-test-vst3` | RFDP v1 の状態復元でパラメータ ID を削除・再追加する `test_dynamic_params` を、両テスト用 cdylib の末尾に追加した。CLAP discovery は 6 → 7、VST3 は component 照合 7 → 8（factory class 12 → 13）。既存 fixture の順序はそのまま。両 crate は AL lock の外。 |
| 上流 L1 | 各 ABI の `l1_dynamic_params_e2e` と `test-l1-real-plugin` の呼び出しを追加した。`Initialized` の通知 drain と明示的な再列挙で snapshot の generation/revision を照合する。CLAP は activate せず、VST3 の標準外の削除は障害注入。AL の検証 lane ではない。 |
| 上流の本番コードと記録 | 本番 adapter、wire、共有メモリ、AL が消費する Ruviform crate のソース・manifest に差分なし。両 fixture の README と RFDP 実装記録を追加・更新。型付き stale write 拒否、PCM 誤配送の negative、RT 直接計測、最終証拠、consumer 移行は上流の残件。 |

AL の直接利用は `ruviform_backend.rs` の media/audio 入力と `rf628_oracle.rs` の
決定的 PCM fixture を確認した。`crates/` とルート manifest の検索では
`test_dynamic_params`、`dynamic_parameter`、`ReenumerateParameters`、`ParameterSnapshot`、
`ruviform-plugin-test` の該当なし。両 Rust ファイルを変更しない。

`mise exec -- cargo tree --locked -p al-analysis -i <package>`（各 exit 0）で
`ruviform-plugin-core`、`ruviform-plugin-host`、`ruviform-audio-plugin-bridge` が
`ruviform-audio-test` を介して `al-analysis` の dev-dependency に接続することを確認した。
`Cargo.lock` と `mise exec -- cargo tree --locked --workspace --all-features --target all --prefix none`
の両方で、変更された CLAP/VST3 テスト crate は解決されていない。
この確認と AL 側のコンパイルは、上流の Plugin や Device の実行検証ではない。

## 上流の exact SHA

`gh run list -R scarecrow173/ruviform --commit 4ad7e1e1bbadbac4c018fdd01689bf765eb5b491`
で観測したのは [ci-issue-tracker-reconcile](https://github.com/scarecrow173/ruviform/actions/runs/46561405281)
の成功のみ。exact `ci` と `consumer-verify` は未観測（NotRun/unknown）。
[Ruviform issue 294](https://github.com/scarecrow173/ruviform/issues/294) は Closed だが、
この候補の独立実行結果ではない。上流 PR のローカル結果や祖先 SHA の run も代用しない。

## Pin と実行前提

| コマンド | exit | 結果 |
| --- | ---: | --- |
| `node tools/update-ruviform-rev.mjs 4ad7e1e1bbadbac4c018fdd01689bf765eb5b491` | 0 | `ffc2aecb03355c5eaecc90373d5441e33a27ee17` の 25 packages を固定候補へ更新。 |
| `mise run sync-ui-deps` | 0 | `synced ruviform ui/* @ 4ad7e1e1bb`。`ui/vendor/ruviform/REV` は gitignore 対象。 |
| `mise exec -- cargo fetch --locked` | 0 | 補助。locked fetch 成立。 |
| `mise run check-ruviform-lock` | 0 | Pass。単一 SHA、25 packages。 |
| `mise run check-ruviform-rev` | 0 | Pass。lockfile-primary、`REV match`。 |
| `mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` | 0 | 補助。vendor の実在と `REV` 一致。 |
| `mise run verify-toolchain` | 0 | Pass。rustc/cargo と rustfmt/Clippy を確認。 |
| `mise run setup-ui` | 0 | `ui/node_modules` 不在のため実施。npm が 10 packages を導入。 |

base の `Cargo.lock` に対して source fragment だけを候補 SHA に置き換えた参照出力と
生成後の lock がバイト一致した（`diff` exit 0）。`git diff --numstat` は `25/25`。
バージョン・依存グラフ・無関係 package・manifest は変更なし。vendor と docs index は
コミット対象外。docs index の整備は Coordinator が統合時に行う。

## Windows headless の実行結果

以下のコマンドは上記の Windows 環境で実行した。テスト件数は成功数。
時間は、特記がなければ Git Bash の秒単位で計ったコマンド全体の wall time であり、性能比較値ではない。

| 要件 | コマンド | exit | 結果 |
| --- | --- | ---: | --- |
| AL | `mise run fmt` | 0 | Pass。Rust 整形差分なし。 |
| AL | `mise run check al-media` | 0 | Pass。all-targets 型検査。 |
| AL | `mise run test al-media` | 0 | Pass。234 件。WAV/AVI/MP4・AAC、ingest、golden を含む。 |
| AL | `mise run check al-analysis` | 0 | Pass。all-targets 型検査。`ruviform-audio-test` の推移依存を含む。 |
| AL | `mise run test al-analysis` | 0 | Pass。151 件。`rf628_oracle` は 7 件（f64、長尺、gap/NaN/Validity、101.77 秒）。PTS・stream clock・provenance の `avsync` は 7 件。 |
| AL | `mise run check al-service` | 0 | Pass。all-targets 型検査。 |
| AL | `mise run test al-service` | 0 | Pass。11 件。Dataset query、cancel/resume、export を含む。 |
| AL | `mise run check al-cli` | 0 | Pass。all-targets 型検査。 |
| AL | `mise run test al-cli` | 0 | Pass。50 件。CLI、制御 CLI、OBS、Export を含む。 |
| AL | `mise run test-formal` | 0 | Pass。WAV 7 件、MP4/AVI 7 件。AL 実装の property test。[POLICIES.md](../../POLICIES.md) §6 への移行前の suite で、Kani・上流 proof は対象外。 |
| OBS | `mise run test al-cli --test obs_noninterference` | 0 | Pass。2 件、失敗・無視 0。wall 26 秒、test harness 23.74 秒。 |
| UI | `mise run check-cli-headless` | 0 | Pass。10 headless crate の依存木に禁止対象の GUI/GPU/WebView framework なし。 |
| UI | `mise run check al-gui` | 0 | Pass。既定 feature の all-targets 型検査。 |
| UI | `mise run lint al-gui` | 0 | Pass。既定 feature、warnings denied。 |
| UI | `mise run test al-gui` | 0 | Pass。100 件。ViewSpec、Theme、サービス binding、scenario を含む。 |
| UI | `mise run check-ui` | 0 | Pass。vendor 照合と TypeScript 型検査。 |
| UI | `mise run test-ui` | 0 | Pass。113 件、36 suites、失敗・skip 0。 |
| UI | `mise run check-ui-gpui` | 0 | Pass。`gpui-test` feature の all-targets 型検査。 |
| UI | `mise run lint-ui-gpui` | 0 | Pass。`gpui-test` feature、warnings denied。 |
| UI | `mise run test-ui-gpui` | 0 | Pass。118 件。Fake/GPUI parity を含む `scenario_gpui` 5 件。 |
| UI | `mise run build-ui-gpui` | 0 | Pass。GPUI fork `b3144f286b942fbb5f478da73db13a826cef054a` で `al-desktop.exe` を Native Build/Link し、生成を確認。アプリ起動・実 GUI は未測定。 |
| UI | `mise run test-ui-gpui-real-headless` | 0 | Pass（fail-closed のみ）。実 window 9 件はすべて `not_run`。 |
| EVID | `mise exec -- prek run --all-files` | 0 | Pass。全ファイルの hook 検査。tracked file の自動修正なし。 |

Native Build/Link は `proc-macro-error2 v2.0.1` の将来互換性警告を出した。
当該 package は base と同じで、警告の抑制や依存更新は行っていない。

blocked-probe の JSONL は `repo.sha=14ac8829cf5942945c5723e251a92c096e62f880`。
全 9 件が `environment_blocked`、`environment_kind=deterministic-backend`、
`real_window_session=not_started` で、実 window を開かなかった。これは意図的な probe の結果で、
interactive desktop の有無を実測した結果ではない。上書きされた
`evidence/al219/gui-real-headless.jsonl` は `cmp` で元バイト列と一致し、SHA-256 は前後とも
`c4c369e650378c7da3a3c5a193c7432c4727c9f67faeb6ef89f62109270e97af`。
`git diff --exit-code HEAD --` で差分なしを確認し、コミットから除外した。

OBS 個別 lane は `14ac8829cf5942945c5723e251a92c096e62f880` で `al` の実バイナリを起動し、
logging 設定間で解析値、CLI と Export の射影を比較した。上流 `ruviform-observability` 自体の
差分検証、exact consumer-verify、rf281 の受入、Synvelis の独立結果ではない。
cross-consumer 受入に向けた AL 側の部分証拠とする。

## 残る検証と担当

| 検証 | 要求状態と結果 | 条件・担当 |
| --- | --- | --- |
| `mise run lint al-media` / `mise run lint al-analysis` | NotApplicable / NotRun | 対象 Rust ファイルを変更していない。 |
| AL Kani、Ruviform formal/Kani | Deferred / NotRun | 本 slice は AL の property suite まで。Kani は手動・環境検出 lane。上流は Ruviform 側で管理。 |
| 3OS の OS-L1 統合 CI | Deferred / NotRun | Coordinator が merge 後の対象 AL SHA の CI Run を照合する。Windows ローカルの実行は代用にしない。 |
| Windows GUI-L2（実 window、OS 入力、pixel、IME/DPI） | 本 slice では Deferred / NotRun。提供機能の最終受入では Required | Coordinator が interactive desktop で `mise run test-ui-gpui-real` 等を実行する。 |
| macOS/Linux GUI-L2、外部接続・実機の EXT-L3 | Deferred / NotRun | Coordinator が機能の提供・利用時に対象、環境、独立 oracle を定義する。AL が提供しない Plugin/Device API は NotApplicable。 |
| 上流の VST3 標準準拠の動的削除 | NotApplicable（AL）/ Unsupported（上流 PR の範囲） | 上流 fixture は標準外の障害注入。AL の機能・受入の結果ではない。 |
| exact consumer-verify、Synvelis の収斂、cross-consumer tuple、rf281/rf294 の候補固有判定 | Deferred / NotRun | Coordinator・後続 slice。exact workflow_dispatch は実施していない。 |
| bench-frozen baseline/provenance の repin、長時間性能・メモリ | Deferred / NotRun | AL の後続性能・baseline 評価。他の候補の結果を流用しない。 |

## 採否と復帰条件

PIN・DIFF・AL・OBS・UI・EVID の本 slice の要件を満たしたため、Windows headless の範囲で
固定候補を採用する。ローカル検証は変更範囲の検証であり、統合受入は merge 後の対象 SHA の
CI 証拠で別に判定する。

候補起因の lock/vendor 不一致、コンパイル・リンクの失敗、独立 oracle の回帰が確定したら、
`node tools/update-ruviform-rev.mjs ffc2aecb03355c5eaecc90373d5441e33a27ee17` で復帰する。
`mise run sync-ui-deps`、`mise run check-ruviform-lock`、`mise run check-ruviform-rev`、
`mise exec -- node tools/check-ruviform-rev.mjs --require-vendor` と該当 lane を再実行する。
今回は rollback を実施していない。採用を阻む上流の欠陥は確認されなかった。
