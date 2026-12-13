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
