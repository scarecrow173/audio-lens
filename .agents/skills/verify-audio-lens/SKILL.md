---
name: verify-audio-lens
description: Drive and verify AudioLens — the `al` job-runner CLI, the `al-desktop` GPUI app, and the `al-ctl` control CLI — the way a user does, with local output in `evidence/al<N>/`. Use for /verify-audio-lens, runtime verification of a change against the real binaries, or when a task needs a proof that exercises the real user path.
---

# Verify AudioLens

Use [POLICIES.md](../../../POLICIES.md) for acceptance and the [feature traps](features/README.md) before driving real inputs. Commands and option spellings belong to `al-ctl --help`, not a second option table. Build with `mise run build al-cli`; use `al-ctl doctor --json` to distinguish missing binaries or LFS pointers from product failures.

- CLI: run `al-ctl launch --json -- <al arguments>`. Check stdout for the actual job ID and directory, then independently inspect the result. An exit code alone does not demonstrate a persistent change.
- GUI: use `al-ctl drive --list --json` for the current catalog. Fake and GPUI checks do not establish real input or paint. A real OS run needs an interactive desktop and drives the complete catalog; a blocked probe is NotRun, not Pass. Keep action, receipt, and visible state distinct.
- Stop only processes launched for this check. Remove only its temporary fixtures; preserve existing evidence. Report the command, result, scope and blocked prerequisites. Observed behavior and a requested but unexecuted check are different facts.

## Media contracts

Use the [assurance criteria](../../../docs/specs/formal-verification.md). Resolve a production change to the affected `property_ids`, `production_subject`, `rerun_group` and `harness` in the [matrix](../../../tools/formal/coverage-matrix.json). `mise run check-formal-registry` checks the mapping, not the proofs. To audit pinned observations against Git history, run `node tools/formal/validate-matrix.mjs --verify-source` in a full clone.

Run `mise run test-formal` for native properties. For `mise run test-formal-kani`, use either `AL_KANI_HARNESS_GROUP` or `AL_KANI_HARNESSES` (comma-separated), never both. A changed shared boundary needs the wider lane. See the [runner](../../../tools/run-formal-kani.mjs) for the live group definitions and provider checks. Environment absence can exit zero: inspect the JSON verdict. Windows uses WSL2; the sampled division proofs require Bitwuzla. Provision tools separately from evaluation.

Do not reuse an old Pass until the inputs, assumptions, stubs, bounds and independent oracle still match and required reruns finish. A bounded local proof says nothing about arbitrary-length inputs or full integration. Keep requirement state separate from observed verdict; do not advance a sync commit on stale evidence.

## Performance

Use [the frozen benchmark contract](../../../crates/al-service/benches/frozen_pipeline.rs) and `mise run bench-frozen --selftest`. A smoke run is not an acceptance measurement. A generated baseline is a candidate, never an automatic promotion.
