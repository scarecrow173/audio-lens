# dirty worktree 整理証跡（2026-11-29）

このディレクトリは Completion Gate `needs-fix` 修正の開始時に残っていた未コミット状態を、canonical evidence と混ぜずに保存したものである。

- `mp4-rs-residual-mutation.diff`: `crates/al-media/src/mp4.rs` に残っていた semantic mutation（unsigned centering subtraction 除去）の `git diff`。復元前に保存した。
- `kani-canonical-cached-rerun/`: 未コミットだった `kani-canonical/` の pass ログをそのまま保存したもの。mutation 適用前の cached rerun と判断できるが、本ディレクトリのログは canonical evidence として使わない。
- 未コミットだった `mutation/` の raw log は、上位の `../kani-mutation-rerun/` へ移動した。これは supplemental mutation rerun であり、committed `kani-mutation/` の再確認 evidence である。

production の正本は復元後の tracked `crates/al-media/src/mp4.rs`、mutation の正本は `../kani-mutation/`、post-revert canonical lane の正本は `../kani-post-revert/` とする。
