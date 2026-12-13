# Run and inspect a job

- `al run` requires both `--base-dir` and `--input`; omitting either
  exits `2` with a named error, not a partial run.
- `--stages` must satisfy stage dependencies (`locate` needs ingested
  inputs, `export` needs `dataset`). An under-specified plan is
  rejected before writing — check the error, fix the plan, rerun.
- For the uncompressed AVI fixture route follow [the sample instructions](../../../../samples/README.md). A derived fixture is not evidence of direct codec support.
- `al export` on a job whose dataset stage has not completed fails —
  verify `stages` in the inspect output before driving export.
- `job_id` values are `JOB-*` strings; capture them from stdout rather
  than listing the base dir.
- `al inspect` is the read-only observation surface — prefer it over
  reading `manifest.json` by hand so the recipe also exercises the
  user path.
