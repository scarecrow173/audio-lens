# Browse and drive jobs on the desktop screen

- With no `--base-dir` and no stored preference, all three tabs show
  `base_dir is not set` — the window opening is not proof the screen
  is usable.
- Run and Dataset show `no job selected` until a Jobs row is selected
  or a `job-id` arg is passed; Dataset shows `job has no input` for a
  job without inputs.
- `tab-select` accepts only indexes 0–2 for the root tabs; the Run
  actions (`resume`/`cancel`) are intents, not synchronous job
  control — observe the job state separately (Run panel or
  `al inspect`).
- Dataset opens the job's `analysis/` — a job whose `dataset` stage
  did not complete has no workspace to show.
