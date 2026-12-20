# Drive the GUI scenario catalog

- The real-os lane has **no per-scenario filter** — `scenario <id>
  --driver real-os` is a usage error by design (one session runs the
  whole catalog).
- `--blocked-probe` and `--out` are valid only with `--driver
  real-os`; fake/gpui reject them.
- `drive` forwards nothing after `--` — the lane argv is built by
  `al-ctl`, not the caller.
- A scenario id that exists but lacks a fake/gpui filter (the
  `al.real-os.*` ids) is rejected with guidance, not silently skipped.
- Semantic Pass on fake/gpui never substitutes for real-window
  evidence — `NotRun` + `environment_blocked` is the honest headless
  record (`POLICIES.md` §3).

## Final-head evidence stamp

- Use a real-lane Pass as PR evidence only after every lane input
  (product code, tests, docs, and verification harness changes) is
  committed. The JSONL `repo.sha` names a commit but cannot represent
  uncommitted input changes.
- Immediately before the run, require
  `git status --short --untracked-files=all` to be empty (the evidence
  output path is ignored) and record `git rev-parse HEAD` as the run SHA.
- Compare only lane inputs when stamping the final PR head:
  `git diff --quiet <run_sha> <final_pr_sha> -- . ':(exclude)evidence'`.
  If that comparison differs, rerun the real lane instead of reusing the
  earlier Pass.
- A deterministic/headless blocked probe is outside this stamp rule and
  is never promoted to real-window Pass evidence.
