# AudioLens

- [POLICIES.md](POLICIES.md) が着手・受入・検証の正本。共通基盤は
  [Ruviform](https://github.com/scarecrow173/ruviform)、製品の意味と独立 Oracle はここ。
  共通の問題は既存 Issue を確認し、根拠・影響・検証条件と相互参照を残す。
  恒久的に二重実装せず、一時回避には理由と解消条件を記す。
- 調査だけなら編集しない。前提を示して範囲外の作業を保持する。
  依存変更・破壊的 Git 操作は要確認。秘密のコミット、リポジトリ外の変更は禁止。
  文書・報告は指定がなければ日本語。技術用語・製品名は原語、スキル等は英語可。
- 作業と受入条件は [Issue](https://github.com/scarecrow173/audio-lens/issues) で管理。
  `main` から短命の `feature/`, `bugfix/`, `hotfix/`, `release/`, `chore/`＋小文字 kebab-case。
  Conventional Commits を論理単位で。PR 本文は完了なら `Closes #N`、部分なら `Refs #N`。
- 初回・生成物欠落・APM 変更時は `mise install` → `mise run setup`。
  [mise.toml](mise.toml) の `check-agent-assets` は未追跡ファイルでなく index を検査する。
  `check-cli-headless` は dev/build も対象。参照更新は [update-ruviform-rev.mjs](tools/update-ruviform-rev.mjs)。
- PR 作成・push 前は `mise run preflight` で変更範囲を検証する。
- [実動作の確認](.agents/skills/verify-audio-lens/SKILL.md)：headless の成功は実 Window の成功ではない。
  [保証の境界を決めるとき](docs/specs/formal-verification.md)。
