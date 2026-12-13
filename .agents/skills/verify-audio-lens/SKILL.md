---
name: verify-audio-lens
description: Drive and verify AudioLens — the `al` job-runner CLI, the `al-desktop` GPUI app, and the `al-ctl` control CLI — the way a user does, with evidence in `evidence/al<N>/`. Use for /verify-audio-lens, runtime verification of a change against the real binaries, or when a task needs a proof that exercises the real user path.
---

# Verify AudioLens

AudioLens aligns game-capture video with reference inputs, measures
what happened to the audio, and emits structured analysis data. Its
user-facing surfaces are the `al` CLI (`run`/`resume`/`export`/
`inspect` — `crates/al-cli/src/main.rs`) and the `al-desktop` GPUI app
(`crates/al-gui/src/bin/al-desktop.rs`). `al-ctl` is the thin control
CLI this skill drives through.

Canonical entry point for builds and checks: `mise run <task>`
(`mise.toml`). Verdict vocabulary: `POLICIES.md` §3 — Required /
Deferred / NotApplicable crossed with Pass / Fail / NotRun /
Unsupported. A check that cannot run records `NotRun` with a reason,
never `Pass`.

## Launch

One-time build, then each drive is a fresh spawn — `al` is a one-shot
CLI with no server to keep alive.

```bash
mise install && mise run setup   # fresh checkout only: tools + hooks + LFS
mise run build al-cli            # -> target/debug/al and target/debug/al-ctl
al --help                        # ready check: exits 0, lists 4 subcommands
al-ctl doctor                    # health report (see Doctor)
```

- `mise run setup` restores `apm_modules/`, pre-commit hooks, and the
  git-lfs objects under `samples/` — required before driving real media.
- GUI build: `mise run build-ui-gpui` produces `target/debug/al-desktop`.
  Opening its real window requires an interactive OS desktop session.
- Ready means usable: `al --help` exits 0; `al-ctl doctor` reports
  `ok: true`.
- Teardown: nothing to stop — `al` exits per invocation. If a spawned
  child is still running, kill only the PID `al-ctl launch` reported.

## Doctor

`al-ctl doctor` is a read-only health report — it writes nothing.
Run it first whenever anything looks off.

```bash
al-ctl doctor                                    # text report
al-ctl doctor --json                             # machine-readable
al-ctl doctor --base-dir <scratch> --json        # include a job data dir
```

Checks (each `ok` / `fail` / `skipped`, with guidance on failure):

- `environment` — os / arch / pid of the probe.
- `tool` — `al-ctl` version (`CARGO_PKG_VERSION`).
- `git` — `rev-parse HEAD` SHA and dirty flag of `--repo` (default:
  discovered via `git rev-parse --show-toplevel` from cwd).
- `fixtures.samples` — `samples/` file count and LFS materialization
  (pointer-file scan). Fails with "run `mise run setup` or `git lfs
  pull`" when objects are pointers.
- `fixtures.dictionaries` — `dictionaries/capture-artifacts.v1.json`
  parses and carries `version` + `entries`.
- `base_dir` — `--base-dir` existence, job-dir (`JOB-*`) inventory.
  `skipped` unless `--base-dir` is given.
- `al_binary` — `al` resolution (`--al-path`, sibling of `al-ctl`,
  `<repo>/target/{debug,release}`, PATH) plus a read-only `al --help`
  probe.

Exit codes: `0` when every check is `ok`/`skipped`, `1` on any `fail`,
`2` on usage error. Process identity: `al-ctl launch` reports the
spawned child PID; doctor itself does not spawn anything besides the
`al --help` probe.

## Drive

Two wired surfaces: the `al` CLI through `al-ctl launch` (or
directly), and the GUI scenario lanes through `al-ctl drive` (which
spawns the lane's `cargo` command as a child process).

```bash
al-ctl launch -- run --base-dir <scratch> \
  --input capture_bug:<cap.wav>,source_asset:<src.wav> \
  --stages ingest,locate
al-ctl launch --json -- inspect --base-dir <scratch> --job-id <JOB-...>
al-ctl launch --dry-run -- run ...     # resolve + print, do not spawn
```

- `al run` prints `job_id=` and `job_dir=` on stdout — parse them.
  Stages: `ingest`, `locate`, `cheap_analysis`, `reference_analysis`,
  `expensive_analysis`, `dataset`, `export` (a stage plan missing a
  dependency is rejected).
- Input roles: `capture_bug`, `capture_reference`, `source_asset`
  (`samples/README.md`, `crates/al-cli/tests/cli.rs`).
- Deterministic inputs: synthesize tiny mono 48 kHz WAV files (the
  `tests/cli.rs` convention) or use the `samples/` LFS fixtures.
  Compressed MP4s need the ffmpeg-derived AVI described in
  `samples/README.md`; WAVs ingest directly.
- `al resume`/`export`/`inspect` take `--base-dir` + `--job-id`.
  `inspect` is read-only; `export` writes `export/<name>/` under the
  job dir.

GUI scenario catalog (driven via `al-ctl drive`):
`crates/al-gui/src/bin/al-gui-real-scenario.rs` `CASES` is the source
of truth — currently 9 cases (`al.desktop.jobs/job-select-resume`,
`al.source.seek/seek-commit`, `al.dataset.workspace/workspace-tabs`,
`al.real-os.input/os-input-preflight`,
`al.real-os.pointer/seek-pointer-click`,
`al.real-os.keyboard/seek-key-end`,
`al.real-os.visual/capture-frame-desktop` + `capture-frame-source`,
`al.real-os.window/close-veto-approve`). `al-ctl drive --list` prints
the catalog; the same bodies run under three drivers:

```bash
al-ctl drive --list [--json]                       # pinned 9-case catalog
al-ctl drive --driver fake [--json]                # all semantic tests, headless
al-ctl drive scenario al.desktop.jobs --driver fake    # one scenario's filter
al-ctl drive --driver gpui                         # gpui-test adapter lane
al-ctl drive --driver real-os [--blocked-probe] [--out <jsonl>]
al-ctl drive --driver fake --dry-run               # resolve + print, do not spawn
```

Drivers: Fake spawns `cargo test -p al-gui --test scenario` (headless,
any host); GPUI spawns `cargo test -p al-gui --features gpui-test
--test scenario_gpui`; RealOs spawns `cargo run -p al-gui --features
gpui-real --bin al-gui-real-scenario` — opt-in, interactive Windows
desktop only, always the whole catalog in one session (no
per-scenario filter). The same bodies are reachable as the canonical
mise lanes (`mise run test-ui-gpui`, `test-ui-gpui-real`,
`test-ui-gpui-real-headless`). On a headless host the real-os lane
records every case `not_run` with `observed.environment_blocked` —
the correct fail-closed result, not a lane failure; `--blocked-probe`
reproduces that deterministically without opening a window.

Real-window Pass proof lives in `evidence/al219/gui-real-scenario.jsonl`.
Only rows whose `environment_kind` is `real-window` count as GUI-L2 evidence.
When validating a new SHA, rerun `al-ctl drive --driver real-os` or
`mise run test-ui-gpui-real` in an interactive session; a blocked/headless
row is `NotRun`, never a real-window `Pass`.

## Formal verification

The normative policy is `POLICIES.md` §6; this section is only the
AudioLens-specific operating procedure. `docs/specs/formal-verification.md`
is the Verification Specification (Issue #278): it owns the verification
targets, the Property catalog, per-target design summaries, assurance
coverage, and the execution/budget contract. Boundary classification is
canonical in `docs/specs/formal-verification-boundary.md`; the registry/
Property/cost ledger is canonical in
`evidence/al274-kani-coverage-matrix/coverage-matrix.json`. Neither the
spec nor the boundary doc is a fixed tool-promotion path — method
selection and remaining Required work stay tracked under #274.

Targets so far: the `al-media` WAV codec
(`crates/al-media/src/wav.rs`) and the MP4/AVI container parse
(`mp4.rs`/`avi.rs`/`format.rs`). Two lanes:

```bash
mise run test-formal        # proptest suite, native, always runnable
mise run test-formal-kani   # Kani bounded proofs, environment-gated
```

- `test-formal` runs `cargo test --locked -p al-media --test
  formal_wav --test formal_containers`. WAV properties:
  `decode_wav`/`wav_frame_count`/`read_wav_range` never panic on
  arbitrary bytes; `WavWriter` → `decode_wav` round-trip is lossless
  per encoding (documented contract: integer encodings clamp+round,
  floats cast); `wav_frame_count` agrees with `read_wav_range`; writer
  parameter validation rejects bad input. Container properties:
  `decode_mp4`/`decode_avi`/`detect_format` never panic on arbitrary,
  mutated, or truncated bytes; `detect_format` follows the signature
  rules; `write_mp4`/`write_avi` output round-trips through decode
  with declared facts, timing, and PCM intact; compressed or missing
  audio is a capability observation, not a container error.
- `test-formal-kani` runs `tools/run-formal-kani.mjs`, which env-detects
  a usable `cargo kani` (native Linux/macOS, or a WSL2 distro on
  Windows). In WSL it first mirrors the cargo-visible source set to
  `~/.cache/al-formal-kani/src` (keeps `target/` for the dep cache;
  no target-dir config or env is touched — artifacts stay in the
  mirror's default `./target`), then runs each registered
  `kani_proofs` proof as its own `cargo kani -p al-media --tests
  --harness <name>` sequentially, because kani-driver buffers
  per-harness results until process exit. Output is a JSON verdict
  record: `pass`/`fail` with the harness counts, or
  `not_run`/`unsupported` with the reason and provision steps.
  Environment absence is `not_run` + exit 0 — the honest record, not
  a lane failure (POLICIES §3). Setting `AL_KANI_LOG_DIR=<dir>`
  additionally writes each harness's raw output to
  `<dir>/kani-<harness>.txt` and the final JSON verdict to
  `<dir>/verdict.json`. Provision inside WSL2:
  `cargo install --locked kani-verifier && cargo kani setup`.
  The `avi_tick_advance_sampled_exact` and
  `avi_stream_clock_step_sampled_exact` harnesses additionally declare
  `#[kani::solver(bitwuzla)]` because fully symbolic variable-divisor
  division is intractable for bit-blasted CDCL SAT within the proof
  budget; provision the bitwuzla binary (0.9.1) into the WSL-side
  `~/.local/bin`. Without it the harness fails closed to `not_run`.
  The solver is proof technology only — it does not narrow the input
  domain, oracle, or boundary.
- The runner's `HARNESSES` array is the registry: 247 harnesses
  (228 local proofs + 19 legacy inventory). The consolidated Property/cost matrix is
  `evidence/al274-kani-coverage-matrix/coverage-matrix.json`; local proof
  Pass applies only to the declared input domain/bound/boundary and must not
  be read as dynamic arbitrary length, parser integration, public API
  no-panic, diagnostics, I/O, or allocation coverage. The WAV-PCM-CONV-007
  and WAV-ROUNDTRIP-010 rows carry `assurance_boundary_closeout`, which
  separates proven bounded local evidence from measured-infeasible,
  Deferred, Accepted residual, and product/contract gap entries. Its
  `runtime_assurance_delta` is `none`, and both Property overall verdicts
  remain Required/NotRun. The runner always passes
  `-Z stubbing`; this only enables the attribute mechanism, so harnesses
  without stub attributes keep the same verification semantics.
  `AL_KANI_HARNESSES="a,b,c"` selects a comma-separated subset of
  registered names for a rerun. `AL_KANI_HARNESS_GROUP="wav-riff"`
  selects the Required WAV-RIFF-002 proof
  (`wav_riff_size_file_len_exact`); `AL_KANI_HARNESS_GROUP="wav-chunk-scan"`
  selects the two Required WAV-CHUNK-003/WAV-SCAN-004 proofs
  (`wav_chunk_boundary_step_exact` and
  `wav_chunk_scan_progress_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="wav-range"` selects the two Required
  WAV-RANGE-008 replacement proofs (`wav_range_plan_valid_ranges_exact`
  and `wav_range_plan_invalid_ranges_error`);
  `AL_KANI_HARNESS_GROUP="wav-pcm-layout"` selects the Required
  WAV-PCM-LAYOUT-006 scalar validation proof
  (`wav_pcm_layout_validation_exact`);
  `AL_KANI_HARNESS_GROUP="wav-pcm-conversion"` selects the four Required
  WAV-PCM-CONV-007 integer conversion subboundary proofs
  (`wav_pcm_integer_sample_width8/16/24/32_exact`);
  `AL_KANI_HARNESS_GROUP="wav-pcm-float-conversion"` selects the two Required
  WAV-PCM-CONV-007 float conversion subboundary proofs
  (`wav_pcm_float32_sample_exact` and `wav_pcm_float64_sample_exact`);
  `AL_KANI_HARNESS_GROUP="wav-pcm-stream-order"` selects the six Required
  WAV-PCM-CONV-007 decode stream-order proofs
  (`wav_decode_samples_stream_order_width8/16/24/32_bounded_exact`,
  `wav_decode_samples_stream_order_float32_bounded_exact`, and
  `wav_decode_samples_stream_order_float64_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="wav-decode-shape-enum"` selects the thirteen Required
  WAV-PCM-CONV-007 decode shape enum proofs
  (`wav_decode_samples_shape_{width8,width16,width24,width32,float32,float64}_{le3,eq4}_bounded_exact`
  and `wav_decode_samples_shape_fault_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="wav-decode-shape-enum-wide"` selects the six Required
  WAV-PCM-CONV-007 decode shape enum wide domain proofs
  (`wav_decode_samples_shape_wide_{width8,width16,width24,width32,float32,float64}_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="wav-decode-shape-enum-wider"` selects the six Required
  WAV-PCM-CONV-007 decode shape enum wider domain proofs
  (`wav_decode_samples_shape_wider_{width8,width16,width24,width32,float32,float64}_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="wav-decode-bounded-length"` selects the Required
  WAV-PCM-CONV-007 decode bounded-length reject-path proof
  (`wav_decode_samples_len_reject_bounded_exact`; the mono Ok-path
  proofs were measured-infeasible and excluded);
  `AL_KANI_HARNESS_GROUP="wav-writer-integer-encode"` selects the three Required
  WAV-PCM-CONV-007 writer integer scalar proofs
  (`wav_writer_integer_sample_width16/24/32_exact`);
  `AL_KANI_HARNESS_GROUP="wav-writer-float-encode"` selects the two Required
  WAV-PCM-CONV-007 writer float scalar proofs
  (`wav_writer_float32_sample_exact` and `wav_writer_float64_sample_exact`);
  `AL_KANI_HARNESS_GROUP="wav-writer-stream-order"` selects the five Required
  WAV-PCM-CONV-007 writer encode stream-order proofs
  (`wav_writer_stream_order_s16/s24/s32_bounded_exact`,
  `wav_writer_stream_order_float32_bounded_exact`, and
  `wav_writer_stream_order_float64_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="wav-roundtrip"` selects the five Required
  WAV-ROUNDTRIP-010 writer→reader round-trip proofs
  (`wav_roundtrip_pcm_s16/s24/s32_bounded_exact`,
  `wav_roundtrip_float32_bounded_exact`, and
  `wav_roundtrip_float64_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-avi-boundary"` selects the two Required
  MP4-BOX-002/AVI-CHUNK-001 proofs (`mp4_box_header_step_exact` and
  `avi_chunk_step_exact`); `AL_KANI_HARNESS_GROUP="mp4-scan"` selects
  the Required MP4-SCAN-003 proof
  (`mp4_box_scan_progress_bounded_exact`); `AL_KANI_HARNESS_GROUP="mp4-table-chunk-map"`
  selects the fourteen Required MP4-TABLE-005 stsc expansion/chunk-map materialization proofs
  (`mp4_stsc_chunk_samples_len0_bounded_exact`, `mp4_stsc_chunk_samples_len1_bounded_exact`,
  `mp4_stsc_chunk_samples_len2_chunks0_bounded_exact`, `mp4_stsc_chunk_samples_len2_chunks1_bounded_exact`,
  `mp4_stsc_chunk_samples_len2_chunks2_bounded_exact`, `mp4_stsc_chunk_samples_len2_chunks3_bounded_exact`,
  four `mp4_chunk_map_helper_*` per-chunk proofs, and four `mp4_chunk_map_end_to_end_*` composition proofs);
  `AL_KANI_HARNESS_GROUP="mp4-table-time"` selects the three MP4-TABLE-005
  stts/ctts/PTS time-accumulation finite-shape proofs;
  `AL_KANI_HARNESS_GROUP="mp4-table-finite-shape"` selects the six MP4-TABLE-005
  spc/sizes/multi-chunk finite-shape proofs;
  `AL_KANI_HARNESS_GROUP="mp4-pcm-declaration"`
  selects the two Required MP4-PCM-DECL-006 declaration/capability proofs
  (`mp4_pcm_declaration_classification_exact` and `mp4_pcm_capability_width_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection"` selects the Required
  MP4-PCM-EXTRACT-007 C6 fixed two-entry first PCM selection proof
  (`mp4_first_pcm_selection_len2_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-len3"` selects the Required
  MP4-PCM-EXTRACT-007 C6 fixed three-entry first PCM selection proof
  (`mp4_first_pcm_selection_len3_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length (prefix length 0..=4) first PCM selection
  proof (`mp4_first_pcm_selection_bounded_len_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len6"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-6 (prefix length 0..=6) first PCM selection
  proof (`mp4_first_pcm_selection_bounded_len6_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len8"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-8 (prefix length 0..=8) first PCM selection
  proof (`mp4_first_pcm_selection_bounded_len8_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len12"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-12 tail-window (lengths 9..=12, positions
  8..=11 symbolic, union with bounded-length-8 covering prefixes 0..=12) first PCM
  selection proof (`mp4_first_pcm_selection_bounded_len12_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len16"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-16 tail-window (lengths 13..=16, positions
  12..=15 symbolic, union with bounded-length-8/bounded-length-12 covering prefixes
  0..=16) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len16_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len18"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-18 tail-window (lengths 17..=18, positions
  16..=17 symbolic, union covering prefixes 0..=18) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len18_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len19"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-19 tail-window (length 19, position 18
  symbolic, union covering prefixes 0..=19) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len19_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len20"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-20 tail-window (length 20, position 19
  symbolic, union covering prefixes 0..=20) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len20_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len21"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-21 tail-window (length 21, position 20
  symbolic, union covering prefixes 0..=21) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len21_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len22"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-22 tail-window (length 22, position 21
  symbolic, union covering prefixes 0..=22) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len22_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len23"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-23 tail-window (length 23, position 22
  symbolic, union covering prefixes 0..=23) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len23_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len24"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-24 tail-window (length 24, position 23
  symbolic, union covering prefixes 0..=24) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len24_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len25"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-25 tail-window (length 25, position 24
  symbolic, union covering prefixes 0..=25) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len25_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len26"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-26 tail-window (length 26, position 25
  symbolic, union covering prefixes 0..=26) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len26_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len27"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-27 tail-window (length 27, position 26
  symbolic, union covering prefixes 0..=27) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len27_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len28"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-28 tail-window (length 28, position 27
  symbolic, union covering prefixes 0..=28) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len28_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len29"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-29 tail-window (length 29, position 28
  symbolic, union covering prefixes 0..=29) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len29_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len30"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-30 tail-window (length 30, position 29
  symbolic, union covering prefixes 0..=30) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len30_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len31"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-31 tail-window (length 31, position 30
  symbolic, union covering prefixes 0..=31) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len31_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len32"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-32 tail-window (length 32, position 31
  symbolic, union covering prefixes 0..=32) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len32_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len33"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-33 tail-window (length 33, position 32
  symbolic, union covering prefixes 0..=33) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len33_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len34"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-34 tail-window (length 34, position 33
  symbolic, union covering prefixes 0..=34) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len34_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len35"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-35 tail-window (length 35, position 34
  symbolic, union covering prefixes 0..=35) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len35_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len36"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-36 tail-window (length 36, position 35
  symbolic, union covering prefixes 0..=36) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len36_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len37"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-37 tail-window (length 37, position 36
  symbolic, union covering prefixes 0..=37) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len37_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len38"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-38 tail-window (length 38, position 37
  symbolic, union covering prefixes 0..=38) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len38_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len39"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-39 tail-window (length 39, position 38
  symbolic, union covering prefixes 0..=39) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len39_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len40"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-40 tail-window (length 40, position 39
  symbolic, union covering prefixes 0..=40) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len40_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len41"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-41 tail-window (length 41, position 40
  symbolic, union covering prefixes 0..=41) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len41_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len42"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-42 tail-window (length 42, position 41
  symbolic, union covering prefixes 0..=42) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len42_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len43"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-43 tail-window (length 43, position 42
  symbolic, union covering prefixes 0..=43) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len43_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len44"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-44 tail-window (length 44, position 43
  symbolic, union covering prefixes 0..=44) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len44_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len45"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-45 tail-window (length 45, position 44
  symbolic, union covering prefixes 0..=45) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len45_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len46"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-46 tail-window (length 46, position 45
  symbolic, union covering prefixes 0..=46) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len46_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len47"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-47 tail-window (length 47, position 46
  symbolic, union covering prefixes 0..=47) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len47_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len48"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-48 tail-window (length 48, position 47
  symbolic, union covering prefixes 0..=48) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len48_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len49"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-49 tail-window (length 49, position 48
  symbolic, union covering prefixes 0..=49) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len49_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len50"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-50 tail-window (length 50, position 49
  symbolic, union covering prefixes 0..=50) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len50_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len51"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-51 tail-window (length 51, position 50
  symbolic, union covering prefixes 0..=51) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len51_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len52"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-52 tail-window (length 52, position 51
  symbolic, union covering prefixes 0..=52) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len52_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len53"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-53 tail-window (length 53, position 52
  symbolic, union covering prefixes 0..=53) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len53_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len54"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-54 tail-window (length 54, position 53
  symbolic, union covering prefixes 0..=54) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len54_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len55"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-55 tail-window (length 55, position 54
  symbolic, union covering prefixes 0..=55) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len55_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len56"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-56 tail-window (length 56, position 55
  symbolic, union covering prefixes 0..=56) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len56_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len57"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-57 tail-window (length 57, position 56
  symbolic, union covering prefixes 0..=57) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len57_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len58"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-58 tail-window (length 58, position 57
  symbolic, union covering prefixes 0..=58) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len58_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len59"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-59 tail-window (length 59, position 58
  symbolic, union covering prefixes 0..=59) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len59_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len60"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-60 tail-window (length 60, position 59
  symbolic, union covering prefixes 0..=60) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len60_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len61"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-61 tail-window (length 61, position 60
  symbolic, union covering prefixes 0..=61) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len61_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len62"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-62 tail-window (length 62, position 61
  symbolic, union covering prefixes 0..=62) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len62_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len63"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-63 tail-window (length 63, position 62
  symbolic, union covering prefixes 0..=63) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len63_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-first-selection-bounded-len64"` selects the Required
  MP4-PCM-EXTRACT-007 C6 bounded-length-64 tail-window (length 64, position 63
  symbolic, union covering prefixes 0..=64) first PCM selection proof
  (`mp4_first_pcm_selection_bounded_len64_tail_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-track-inclusion"` selects the Required
  MP4-PCM-EXTRACT-007 C6 pcm_tracks filter per-track predicate proof
  (first PCM declaration present AND capability-supported, prefixes 0..=4)
  (`mp4_pcm_track_inclusion_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-connection"` selects the four Required
  MP4-PCM-EXTRACT-007 C1/C2/C5 prefix-transition connection proofs
  (`mp4_chunk_map_prefix_step_bounded_exact`,
  `mp4_extract_sample_bytes_prefix_step_bounded_exact`, and the width-specific
  `mp4_decode_pcm_integer/float_prefix_step_*_bounded_exact` proofs);
  `AL_KANI_HARNESS_GROUP="mp4-c1-spc2-outer-seam"` selects the four Required
  MP4-PCM-EXTRACT-007 C1-PC-SPC2-OL1 spc=2 outer-loop seam composition proofs
  (`mp4_c1_spc2_outer_seam_pos*_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-extraction"` selects the five Required
  MP4-PCM-EXTRACT-007 scalar subboundary proofs (`mp4_sample_byte_range_exact`
  and `mp4_pcm_integer_sample_width8/16/24/32_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-stream-copy"` selects the two Required
  MP4-PCM-EXTRACT-007 stream-copy subboundary proofs
  (`mp4_extract_sample_bytes_copy_order_bounded_exact` and
  `mp4_extract_sample_bytes_first_error_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-decode"` selects the seven Required
  MP4-PCM-EXTRACT-007 decode validation/ordering subboundary proofs
  (`mp4_decode_pcm_validation_bounded_exact` and
  `mp4_decode_pcm_integer_stream_order_width8/16/24/32_bounded_exact` and
  `mp4_decode_pcm_float_stream_order_width32/64_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-decode-shape-enum"` selects the twelve Required
  MP4-PCM-EXTRACT-007 decode shape enum proofs
  (`mp4_decode_pcm_integer_shape_{le3,eq4}_width{8,16,24,32}_bounded_exact` and
  `mp4_decode_pcm_float_shape_{le3,eq4}_width{32,64}_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-decode-shape-enum-wide"` selects the six Required
  MP4-PCM-EXTRACT-007 decode shape enum wide domain proofs
  (`mp4_decode_pcm_integer_shape_wide_width{8,16,24,32}_bounded_exact` and
  `mp4_decode_pcm_float_shape_wide_width{32,64}_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-decode-error"` selects the six Required
  MP4-PCM-EXTRACT-007 decode error/accept boundary proofs
  (`mp4_decode_pcm_integer_error_width{8,16,24,32}_bounded_exact` and
  `mp4_decode_pcm_float_error_width{32,64}_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="mp4-pcm-float-conversion"` selects the two Required
  MP4-PCM-EXTRACT-007 float scalar conversion proofs
  (`mp4_pcm_float32_sample_exact` and `mp4_pcm_float64_sample_exact`);
  `AL_KANI_HARNESS_GROUP="avi-movi-tag"`
  selects the Required AVI-MOVI-003 tag identity proof
  (`avi_movi_packet_tag_exact`); `AL_KANI_HARNESS_GROUP="avi-movi-composition"`
  selects the Required AVI-MOVI-003 movi entry composition proof
  (`avi_movi_entry_decision_exact`); `AL_KANI_HARNESS_GROUP="avi-movi-scan"`
  selects the Required AVI-MOVI-003 movi scan collection proof
  (`avi_movi_scan_collection_bounded_exact`); `AL_KANI_HARNESS_GROUP="avi-stream-kind"`
  selects the Required AVI stream existence/kind classification proof
  (`avi_stream_kind_classification_bounded_exact`); `AL_KANI_HARNESS_GROUP="avi-strh-declaration"`
  selects the Required AVI `strh` declaration field extraction/validation proof
  (`avi_strh_declaration_bounded_exact`); `AL_KANI_HARNESS_GROUP="avi-strf-declaration"`
  selects the Required AVI video `strf` BITMAPINFOHEADER declaration field extraction/validation proof
  (`avi_video_strf_declaration_bounded_exact`); `AL_KANI_HARNESS_GROUP="avi-strf-audio-declaration"`
  selects the Required AVI audio `strf` WAVEFORMATEX declaration field extraction/validation proof
  (`avi_audio_strf_declaration_bounded_exact`); `AL_KANI_HARNESS_GROUP="format-signature"`
  selects the Required container format signature detection proof
  (`format_signature_detection_bounded_exact`); `AL_KANI_HARNESS_GROUP="avi-strf-capture"`
  selects the Required AVI `strf` capture presence/copy/ordering proofs
  (`avi_strl_entry_classification_exact`, `avi_strf_capture_ordering_bounded_exact`, and `avi_strf_materialize_bounded_exact`);
  `AL_KANI_HARNESS_GROUP="avi-wb-concatenation"` selects
  `avi_audio_wb_concatenation_bounded_exact`;
  `AL_KANI_HARNESS_GROUP="avi-strh-presence"` selects
  `avi_strh_presence_bounded_exact`;
  `AL_KANI_HARNESS_GROUP="avi-clock-start"` selects
  `avi_stream_start_tick_exact`; `AL_KANI_HARNESS_GROUP="avi-clock-advance"`
  selects the two Required AVI-TIME-004 packet clock advance proofs
  (`avi_tick_advance_sampled_exact` and `avi_tick_advance_unsampled_exact`);
  `AL_KANI_HARNESS_GROUP="avi-clock-composition"` selects the three Required
  AVI-TIME-004 stream clock state composition proofs
  (`avi_stream_clock_initial_exact`, `avi_stream_clock_step_sampled_exact`,
  and `avi_stream_clock_step_unsampled_exact`);
  `AL_KANI_HARNESS_GROUP="avi-clock-accumulation"` selects the two Required
  AVI-TIME-004 accumulation proofs
  (`avi_stream_clock_step_sampled_remainder_domain_exact` and
  `avi_stream_clock_two_packet_unsampled_exact`). The WAV proofs and the audio strf declaration proof are registered in
  `crates/al-media/src/wav.rs`; the MP4 scan/boundary/table/PCM declaration/first-selection/extraction and AVI boundary/tag/scan/stream declaration proofs are
  registered in `crates/al-media/src/mp4.rs` and
  `crates/al-media/src/avi.rs`; the format signature proof is registered in
  `crates/al-media/src/format.rs`. The two selection variables are mutually
  exclusive; unregistered names or groups are fail-closed `not_run`,
  and leaving both unset runs all 247. Treat the unset full lane as the
  current operational registry run, not as the assurance-pack acceptance
  shape: legacy inventory is excluded from Required assurance accounting,
  while Required local proofs are rerun by the property-local groups above.
  Daily Full CI aggregation is the intended execution contract, but this
  skill does not change workflow/runner semantics. When `/usr/bin/time` is available
  the runner wraps each harness with GNU time, records elapsed ms and
  maximum resident set size in the raw log header, copies both into the
  JSON verdict details, and adds a lane-level `cost_summary` with the
  selected/verified proof counts, total elapsed ms, maximum observed RSS,
  and measurement availability.
- For a change to RIFF size/input-length validation or the production
  `riff_size_matches_file_len` helper, run
  `AL_KANI_HARNESS_GROUP=wav-riff AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Confirm the raw proof result with unwinding assertions enabled and record
  elapsed time and peak RSS. The proof covers the full u32 size/full u64
  file-length scalar domain without input assumptions; it does not prove
  signature/read/seek behavior, chunk scan, fmt/data semantics, PCM decode,
  diagnostics, I/O, allocation, or public API no-panic. Rerun the neighboring
  `wav-chunk-scan` and `wav-range` groups for neighboring behavior. See
  `evidence/al274-wav-riff-proof/` for the boundary and mutation evidence.
- For a change to WAV format/layout validation or the production
  `validate_wav_sample_layout` helper, run
  `AL_KANI_HARNESS_GROUP=wav-pcm-layout AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Confirm the raw proof result with unwinding assertions enabled and record
  elapsed time and peak RSS. The proof covers the full scalar
  format_tag/bits/channels/sample_rate/byte_rate/block_align domain without
  input assumptions; it does not prove data length/frame alignment, PCM
  conversion, Vec decode, chunk scan, parser integration, diagnostics, I/O,
  allocation, or public API no-panic. Rerun the neighboring `wav-riff`,
  `wav-chunk-scan`, and `wav-range` groups for neighboring behavior. See
  `evidence/al274-wav-pcm-layout-proof/` for the boundary and mutation evidence.
- For a change to WAV integer or float PCM wire-byte conversion, run
  `AL_KANI_HARNESS_GROUP=wav-pcm-conversion AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  or `AL_KANI_HARNESS_GROUP=wav-pcm-float-conversion AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Confirm the raw proof result with unwinding assertions enabled and record
  elapsed time and peak RSS. The integer group covers u8/s16/s24/s32 fixed
  byte storage exhaustively. The float group covers all fixed f32/f64 byte
  patterns; f64 proves wire-bit exactness including NaN payloads, while f32
  proves exact widened bits for non-NaN inputs and only NaN classification for
  NaN inputs because Rust float widening does not fix NaN sign/quiet payload
  bits. That NaN bit change is an Accepted residual only for precision
  conversion; it does not apply to transparent same-format transfer. Neither
  group proves writer encode, frame interleaving, Vec decode, parser
  integration, diagnostics, I/O, allocation, or public API no-panic. See
  `evidence/al274-wav-pcm-conversion-proof/` and
  `evidence/al274-wav-float-conversion-proof/` for boundary and mutation evidence.
- For a change to WAV `decode_samples` stream composition (sample ordering,
  width/format_tag dispatch, or the mid-frame guard), run
  `AL_KANI_HARNESS_GROUP=wav-pcm-stream-order AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Require a `pass` lane and `VERIFICATION:- SUCCESSFUL` from each raw log;
  record elapsed time and peak RSS. The six proofs cover the fixed stereo
  two-frame (4 samples) × 6 layout domain on an 8-value byte alphabet,
  checking per-position `samples[i]` bits against the shared scalar oracles,
  `sample_format`/`codec`, and mid-frame rejection. They do not cover
  arbitrary channel/frame counts, arbitrary-length streams, the full byte
  domain, symbolic fmt fields, chunk scan/parser integration, writer encode,
  diagnostics, I/O, allocation, or public API no-panic. Symbolic fmt-field
  integration is measured-infeasible; the other exclusions are Deferred.
  See `evidence/al274-wav-pcm-stream-order-proof/` for boundary and mutation evidence.
- For a change to WAV `decode_samples` channel/frame shape handling (fmt
  declaration acceptance across channel/frame counts, block_align/byte_rate
  consistency, frame alignment, or the width/format_tag dispatch under
  bounded shapes), run
  `AL_KANI_HARNESS_GROUP=wav-decode-shape-enum AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  and `AL_KANI_HARNESS_GROUP=wav-decode-shape-enum-wide` and
  `AL_KANI_HARNESS_GROUP=wav-decode-shape-enum-wider` with the same
  timeout.
  Require a `pass` lane and `VERIFICATION:- SUCCESSFUL` from each raw log;
  record elapsed time and peak RSS (each proof must stay under the
  4 GiB peak-RSS budget). The thirteen proofs cover the
  channels{1,2,3,4}×frames{1,2,3,4} grid with channels×frames≤4 on the
  8-value byte alphabet: twelve layout-major shape proofs each decode one
  supported layout across a shape group with concrete fmt (le3:
  channels×frames≤3 shapes (1,1)(1,2)(2,1)(1,3)(3,1); eq4:
  channels×frames=4 shapes (1,4)(4,1); stereo 2 frame is owned by
  wav-pcm-stream-order) and check per-position `samples[i]` bits,
  `sample_format`/`codec`, and `samples.len()`; the fault proof covers
  the 3ch frames1 odd block_align=3×width shape's 1-byte-truncate
  mid-frame reject across all six layouts (full-data accept is owned by
  the shape proofs on the same domain). The companion wide group adds
  six proofs covering the product 5..=6 shapes
  (1,5)(5,1)(1,6)(6,1)(2,3)(3,2) on the same alphabet (six supported
  layouts, same concrete-fmt checks; layouts 0..=4 use a 24-byte
  storage, layout 5 a 48-byte storage). The wider group adds six
  proofs covering the product 7..=8 shapes
  (1,7)(7,1)(1,8)(8,1)(2,4)(4,2) on the same alphabet (layouts 0..=4
  use a 32-byte storage, layout 5 a 64-byte storage). Together with the
  fixed stereo (2,2) stream-order proofs, they cover the channels×frames≤8
  grid (20 (channels,frames) pairs).
  They do not
  cover channels×frames>8 shapes, channels≥9, frames≥9, product>8
  interior shapes, the full fmt bit pattern domain, arbitrary-length
  streams, symbolic fmt fields,
  the full byte domain, parser whole-call integration, writer encode,
  diagnostics, I/O, allocation, or public API no-panic. The product 9..=10
  fallback band was costed but is not recommended because it repeats the
  same decode path; channels×frames>8 enumeration remains Deferred.
  Symbolic fmt-field integration and unsupported-fmt `decode_samples`
  integration rejection are measured-infeasible. Concrete invalid-layout
  variant-matrix propagation through sample_layout/decode_samples
  (ZeroLayout/BlockAlignMismatch/ByteRateMismatch) has Deferred formal/exact
  integration coverage; scalar validation, sample_layout error mapping, and
  fixed parser-level malformed examples are owned separately. See
  `evidence/al274-wav-decode-shape-enum-proof/`,
  `evidence/al274-wav-decode-shape-enum-wide/`, and
  `evidence/al274-wav-decode-shape-enum-wider/` for boundary and mutation evidence.
- For a change to WAV `decode_samples` data-length handling (frame
  alignment guard, `is_multiple_of` check, or rejection of a
  non-frame-aligned data chunk), run
  `AL_KANI_HARNESS_GROUP=wav-decode-bounded-length AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Require a `pass` lane and `VERIFICATION:- SUCCESSFUL` from each raw log;
  record elapsed time and peak RSS (each proof must stay under the
  4 GiB peak-RSS budget). The proof covers channels{1,2,3}×6 supported
  layouts (18 pairs; frame_bytes==1 is excluded because it admits no
  misaligned length) at the concrete representative length
  len = frame_bytes + 1 on concrete zero storage — the reject path
  returns before reading payload bytes — and checks the exact
  `Malformed` "data chunk ends mid-frame" reason for the 17
  non-degenerate cases.
  Symbolic bounded lengths were attempted and measured-infeasible
  (symbolic slice offset cost exceeded 4 GiB), and the mono Ok-path
  counterpart (symbolic bounded sample count 0..=12 decode) hit the
  600 s timeout with peak RSS up to about 29 GB (per-width storage
  still reached 26 GB at 4 min), so both are excluded from this
  group. They do not cover Ok-path decode of symbolic data lengths,
  arbitrary-length or symbolic-length rejection, the full byte
  domain, symbolic fmt fields,
  parser whole-call integration, writer encode, diagnostics, I/O,
  allocation, or public API no-panic. See
  `evidence/al274-wav-decode-bounded-length/` for boundary, canary, and
  mutation evidence.
- For a change to WAV S16/S24/S32 writer sample conversion, run
  `AL_KANI_HARNESS_GROUP=wav-writer-integer-encode AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Require a `pass` lane and `VERIFICATION:- SUCCESSFUL` from each raw log;
  record elapsed time and peak RSS. The proofs cover all native-scale `f64`
  bit patterns without assumptions, including rounding, saturation, NaN-to-zero,
  and exact little-endian bytes. They do not cover float encode, writer headers,
  sample loops, interleaving, or whole writer/reader round-trips. Rerun
  `wav-pcm-conversion`, `wav-pcm-float-conversion`, `wav-pcm-layout`,
  `mise run test al-media`, and `mise run test-formal`. See
  `evidence/al274-wav-writer-integer-encode-proof/` for mutation and revert evidence.
- Float32 / Float64 writer のスカラー変換を変更したら、
  `AL_KANI_HARNESS_GROUP=wav-writer-float-encode AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  を実行する。各 raw log の `VERIFICATION:- SUCCESSFUL`、lane `pass`、
  経過時間と peak RSS を照合する。対象は assume なしの全 `f64` bit pattern。
  Float64 は局所ワイヤ同一性、Float32 は非 NaN の丸めと NaN 分類のみを
  検証する。writer 全体の NaN ビット保存、header、sample loop、
  interleaving、round-trip 合成は保証しない。`wav-writer-integer-encode`、
  `wav-pcm-float-conversion`、`wav-pcm-layout`、`mise run test al-media`、
  `mise run test-formal` も再実行する。境界・mutation・復元の証跡は
  `evidence/al274-wav-writer-float-encode-proof/` を参照する。
- WAV `WavWriter` の encode 合成（`write_samples` の sample loop、
  `Vec` 連結、`data_len` 累積、`finish` backpatch）を変更したら、
  `AL_KANI_HARNESS_GROUP=wav-writer-stream-order AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  を実行する。各 raw log の `VERIFICATION:- SUCCESSFUL`、lane `pass`、
  経過時間と peak RSS を照合する。5 proof は固定 stereo 2 frame（4 samples、
  全 `f64` bit pattern）を 2 回の `write_samples` 呼び出しで
  `WavWriter<io::Cursor<Vec<u8>>>` へ流し、出力 header field と data
  position ごとの期待 wire byte を独立 oracle と照合する。f32 NaN は
  分類のみ。任意 channel/frame 数・任意長 stream・parameter error・
  pad byte・Cursor 以外 backend・write/seek error・round-trip 合成・
  parser integration は Deferred であり、この proof の保証に含めない。
  `wav-writer-integer-encode`、`wav-writer-float-encode`、
  `wav-writer-structure`、`mise run test al-media`、`mise run test-formal`
  も再実行する。境界・mutation・復元の証跡は
  `evidence/al274-wav-writer-stream-order-proof/` を参照する。
- WAV の writer→reader round-trip 合成（`WavWriter` 出力を `decode_wav`
  の `wav_layout`/`parse_fmt`/`WavDataLayout`/body slice/`decode_samples`/
  `decoded` plumbing へ通す経路）を変更したら、
  `AL_KANI_HARNESS_GROUP=wav-roundtrip AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  を実行する。各 raw log の `VERIFICATION:- SUCCESSFUL`、lane `pass`、
  経過時間と peak RSS を照合する。5 proof は固定 stereo の symbolic
  `f64`（全 bit pattern）を `WavWriter<io::Cursor<Vec<u8>>>` へ流し、
  `finish` 出力を `decode_wav` へ通して `DecodedAudio` の metadata と
  `samples[i]` の f64 bit pattern を独立 oracle と照合する。s16/s24/
  s32/f32 は 2 frame（4 samples）を 2 回の `write_samples` 呼び出し、
  f64 は 600 秒 budget 収束のため 1 frame（2 samples）を 1 回呼ぶ。
  f32/f64 NaN は分類のみ。f64 stereo 2 frame round-trip は
  measured-infeasible で、stereo 1 frame への縮小は保証差である。
  任意 channel/frame 数・任意長 stream・parameter error・pad byte・
  Cursor 以外 backend・write/seek error・reader 側任意 byte 列・
  parser integration は Deferred。公開 transparent same-format transfer
  API と PcmU8/PcmS8 writer variant の不在は product/contract gap で、
  proof 不足として埋めない。WAV-ROUNDTRIP-010 overall は
  Required/NotRun のままである。
  `wav-writer-stream-order`、`wav-pcm-stream-order`、`wav-pcm-conversion`、
  `wav-pcm-float-conversion`、`mise run test al-media`、`mise run test-formal`
  も再実行する。境界・mutation・復元の証跡は
  `evidence/al274-wav-roundtrip-proof/` を参照する。
- For a change to MP4 sample-table `stsc` validation, per-chunk expansion,
  `stsz` count matching, `stco`/`co64` chunk offsets, or chunk-map materialization,
  run `AL_KANI_HARNESS_GROUP=mp4-table-chunk-map AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Confirm each raw proof result with unwinding assertions enabled and record elapsed
  time and peak RSS. The validation family proves chunks 0..3 and stsc entries 0..2 in the declared bounded
  scalar domain. The materialization family proves production `append_chunk_samples`
  for (spc, sizes.len) pairs (1,0), (1,1), (2,1), and (2,2) with full u32 sample sizes and full u64 chunk offsets,
  plus minimal production `build_chunk_map` empty/single/count-mismatch composition.
  It does not prove multi-chunk end-to-end materialization, spc 3/4, sizes 3..4,
  three or more samples, stts/ctts, larger tables, parser integration,
  PCM extraction/conversion, diagnostics, I/O, allocation, or public API no-panic.
  Rerun `mp4-scan`, `mp4-avi-boundary`, `mp4-pcm-declaration`, and native parser
  tests for neighboring behavior. See `evidence/al274-mp4-table-chunk-map-proof/`
  for the boundary and mutation.
- For a change to MP4 sound-entry PCM declaration, `pcmC` handling,
  `lpcm` flags/defaults, capability gating, or supported sample width, run
  `AL_KANI_HARNESS_GROUP=mp4-pcm-declaration AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Confirm the raw proof result with unwinding assertions enabled and record
  elapsed time and peak RSS. The proof owns fixed scalar declaration/capability
  only; parser integration, sample tables, extraction, conversion, diagnostics,
  I/O, allocation, and payload semantics remain outside it. See
  `evidence/al274-mp4-pcm-declaration-proof/` for the boundary and mutation.
- For a change to MP4 sample byte-range extraction or integer PCM wire-byte
  conversion, run `AL_KANI_HARNESS_GROUP=mp4-pcm-extraction AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  The group selects `mp4_sample_byte_range_exact` and
  `mp4_pcm_integer_sample_width8/16/24/32_exact`. The byte-range proof covers
  full u64 offsets, full u32 sizes, and full usize data lengths; conversion
  proofs cover 8/16/24/32-bit LE/BE signed and unsigned-offset scalar samples
  against independent oracles. They do not prove dynamic Vec concatenation,
  multi-sample ordering/copy, float conversion, frame alignment/interleaving,
  parser integration, compressed codecs, diagnostics, I/O, allocation, or
  public API no-panic. See `evidence/al274-mp4-pcm-extraction-proof/` for the
  boundary and mutation evidence.
- For a change to MP4 sample-stream filtering, decode-order copying, Vec
  concatenation order, or first-error precedence, run
  `AL_KANI_HARNESS_GROUP=mp4-pcm-stream-copy AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  The group selects `mp4_extract_sample_bytes_copy_order_bounded_exact` and
  `mp4_extract_sample_bytes_first_error_bounded_exact`. The proofs cover a
  bounded representative stream of three entries, ten data bytes, at most two
  bytes per selected sample, and at most six output bytes. They prove
  sample-description filtering, decode-order byte copying, zero-length entries,
  overlapping/out-of-order file ranges, exact overflow/past-end first-error
  precedence, and ignoring unselected invalid entries. They do not prove four
  or more entries, arbitrary-length or large streams, multi-chunk table
  construction, float conversion, frame alignment/interleaving, parser
  integration, compressed codecs, diagnostics, I/O, allocation, or public API
  no-panic. Rerun the neighboring `mp4-pcm-extraction`, `mp4-table-chunk-map`,
  `mp4-scan`, `mp4-avi-boundary`, and `mp4-pcm-declaration` groups for
  neighboring behavior. See `evidence/al274-mp4-pcm-stream-copy-proof/` for
  the boundary and mutation evidence.
- For a change to MP4 PCM decode mid-sample/mid-frame validation, frame
  stride, channel interleaving, byte ordering, or the fixed small integer/float
  output sample order, run
  `AL_KANI_HARNESS_GROUP=mp4-pcm-decode AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  The validation proof covers full bool/u16 scalar axes paired with eight
  structural representative data lengths, including explicit zero-channel
  behavior. The six width-specific stream proofs cover production
  `decode_pcm_bytes` on fixed stereo/two-frame integer/float streams with a bounded
  byte alphabet. Float proofs check count, type label, and values at each position
  in both byte orders, comparing NaN by class only. Full wire-domain float
  conversion belongs to the separate scalar group. Stream proofs do not prove
  mono or 3+ channel streams, other frame counts, arbitrary-length streams, parser integration,
  compressed codecs, diagnostics, I/O, allocation, or public API no-panic.
  See `evidence/al274-mp4-pcm-decode-proof/` and
  `evidence/al274-mp4-pcm-float-order-proof/` for boundaries, mutation, and cost.
- For a change to MP4 `decode_pcm_bytes` channel/frame shape handling
  (layout channel count vs data length validation, frame width
  `width×channels`, sample count `data.len()/width`, or the
  frame-major/channel-minor interleave order under bounded shapes), run
  `AL_KANI_HARNESS_GROUP=mp4-pcm-decode-shape-enum AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  and `AL_KANI_HARNESS_GROUP=mp4-pcm-decode-shape-enum-wide` with the same
  timeout.
  Require a `pass` lane and `VERIFICATION:- SUCCESSFUL` from each raw log;
  record elapsed time and peak RSS (each proof must stay under the
  4 GiB peak-RSS budget). The twelve proofs cover the
  channels{1,2,3,4}×frames{1,2,3,4} grid with channels×frames≤4 on the
  8-value byte alphabet: eight integer shape proofs (width8/16/24/32 ×
  le3/eq4 shape groups) and four float shape proofs (width32/64 ×
  le3/eq4) each decode one width across a shape group with concrete
  layout (le3: (1,1)(1,2)(2,1)(1,3)(3,1); eq4: (1,4)(4,1); stereo
  2 frame is owned by mp4-pcm-decode) and check `samples.len()`,
  per-position `samples[frame×channels+channel]` bits, and the float
  `SampleFormat` label (NaN by class only). The companion wide group
  adds six proofs covering the product 5..=6 shapes
  (1,5)(5,1)(1,6)(6,1)(2,3)(3,2) on the same alphabet (four integer
  width8/16/24/32, two float width32/64, same checks). Together they
  do not cover channels×frames>6 shapes, channels≥7, frames≥7,
  arbitrary-length
  streams, symbolic layout fields, the full byte domain, error-path
  reason text, parser whole-call integration, multi-chunk
  materialization, compressed codecs, diagnostics, I/O, allocation,
  or public API no-panic. See
  `evidence/al274-mp4-pcm-decode-shape-enum-proof/` and
  `evidence/al274-mp4-pcm-decode-shape-enum-wide/` for boundary and
  mutation evidence.
- For a change to MP4 `decode_pcm_bytes` validation→error mapping
  (mid-sample/mid-frame rejection reason text, accept boundary
  `data.len()%width`, or the returned `SampleFormat` label on bounded
  layouts), run
  `AL_KANI_HARNESS_GROUP=mp4-pcm-decode-error AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Require a `pass` lane and `VERIFICATION:- SUCCESSFUL` from each raw log;
  record elapsed time and peak RSS. The six proofs sweep
  channels{0,1,2,3} × data_len derived from the frame width (deduplicated,
  max 96 bytes of concrete zero data) across the six concrete layouts
  (integer width8/16/24/32 with symbolic signed/big_endian, float
  width32/64): each calls the production `decode_pcm_bytes` and checks
  the result against the independent `expected_decode_pcm_validation`
  oracle — Accept asserts `samples.len()==data_len/width` and the
  `SampleFormat` label; MidSample/MidFrame assert the `MediaError::Malformed`
  variant and the exact static reason text. They do not cover
  channels≥4 or 5+ frame (channels,data_len) combinations, arbitrary-length
  streams, the full byte domain, symbolic layout fields, per-sample wire
  values on accept (channels×frames>6 shapes), the `UnsupportedWidth`
  `format!` reason text, parser whole-call integration, multi-chunk
  materialization, compressed codecs, diagnostics, I/O, allocation,
  or public API no-panic. See
  `evidence/al274-mp4-pcm-decode-error/` for boundary and
  mutation evidence.
- MP4 PCM float の読み取りを変更した場合は
  `AL_KANI_HARNESS_GROUP=mp4-pcm-float-conversion AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  を実行し、raw success、lane `pass`、600 秒以内、peak RSS 4 GiB 未満を確認する。
  両 endian の全 bit pattern を幅別に検査するが、f32 NaN は分類のみで、
  sign/payload/quiet bit と parser integration は保証外である。
  近傍の `mp4-pcm-decode` と `mp4-pcm-extraction`、`mise run test al-media` と
  `mise run test-formal` も実行する。証跡は
  `evidence/al274-mp4-pcm-float-conversion-proof/` を参照する。
- MP4 PCM の接続を変更する場合は
  [接続条件 C1–C6](../../../evidence/al274-mp4-pcm-extract-boundary/boundary-analysis.md)
  から再検証する proof と統合ケースを選ぶ。C1 table→map、C2 filter/copy、
  C5 frame/interleaving の seam を変更した場合は
  `AL_KANI_HARNESS_GROUP=mp4-pcm-connection AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  を実行し、4 proof の raw success、lane pass、600 秒以内、peak RSS 4 GiB 未満を確認する。
  これらは 1 step/prefix transition の保証であり、任意長の machine-checked theorem、
  4+ entries、大容量 stream、parser whole-call symbolic proof ではない。4+ entries/multi-chunk/3ch/float
  stream は `crates/al-media/tests/mp4.rs` の deterministic parser oracle で補完する。
  局所 proof や正規 proptest の Pass だけで Property を Pass にしない。
  f32 NaN のビット同一性は現行の Required 契約外であり、その変化は precision conversion に限る
  Accepted residual だが、NaN 分類と f64 のワイヤ同一性は維持する。証跡は
  `evidence/al274-mp4-pcm-connection-proof/` を参照する。
- MP4 C1 caller adapter（`append_chunk_map_entry` / `finish_chunk_map` / `build_chunk_map` seam）を変更する場合は
  `AL_KANI_HARNESS_GROUP=mp4-c1-caller-adapter AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  を実行し、2 proof の raw success、lane pass、600 秒以内、実測 RSS を確認する。
  これは spc=1 adapter step と finite terminal witness の保証であり、outer loop 任意長合成、spc!=1/stsc expansion、cross-language oracle equivalence、parser whole-call、Property overall は保証外である。
  近傍の `mp4-c1-arbitrary-caller`、C1 finite regression、`mp4-pcm-connection`、
  `mp4-table-chunk-map`、`mise run test al-media` と `mise run test-formal` も実行する。証跡は
  `evidence/al274-mp4-c1-production-caller-refinement/`、`evidence/al274-mp4-c1-symbolic-index/`、proof-cost decomposition 後の `evidence/al274-mp4-finite-shape-cost/` を参照する。
- MP4 C1 spc=2 intra-chunk transition または outer-loop seam を変更する場合は
  `AL_KANI_HARNESS_GROUP=mp4-c1-spc2-outer-seam AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  を実行し、4 proof の raw success、lane pass、600 秒以内、実測 RSS を確認する。
  これは len4 fixed/position 0..3 finite case split・empty initial stateの 1 iteration seam の保証であり、outer loop 任意長合成、arbitrary prefix composition、Vec frame/allocation、arbitrary spc/spc>=3、missing/trailing synthesis、stsc expansion、cross-language oracle equivalence、parser whole-call、Property overall は保証外である。
  近傍の `mp4-c1-caller-adapter`、`mp4-c1-arbitrary-caller`、C1 finite regression、`mp4-pcm-connection`、
  `mp4-table-chunk-map`、`mise run test al-media` と `mise run test-formal` も実行する。証跡は
  `evidence/al274-mp4-c1-spc2-outer-seam/` と proof-cost decomposition 後の `evidence/al274-mp4-finite-shape-cost/` を参照する。
- For a change to AVI audio selection or append order, run
  `AL_KANI_HARNESS_GROUP=avi-wb-concatenation AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`
  and check both the verdict and the raw proof result. Unlike the `strf`
  capture proof (PR #295/#296), this proof checks the PCM body supplied to
  `decode_waveformatex`, which can affect `IngestResult.audio` and stream
  availability/provenance. It calls the production selection and append loop
  for 3 streams and 3 packets, 0–2 bytes per body, using exact class/index/kind
  equivalence classes and no input assumptions. The parser/walker, dynamic
  tables and buffers, arbitrary-length copy, missing/empty product behavior,
  full declaration correspondence, timing, video, and PCM semantics are not
  proved. Rerun the native fixtures for the decode-shell connection and see
  `evidence/al274-avi-wb-concatenation-proof/` for the boundary and mutation.
- For changes to AVI `strh` handling in `strl`, run
  `AL_KANI_HARNESS_GROUP=avi-strh-presence AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Confirm the raw proof result with unwinding assertions enabled and record
  elapsed time and peak RSS. Rerun the native parser tests and the
  `avi-strh-declaration`, `avi-strf-capture`, and `avi-wb-concatenation` groups.
  The proof covers the presence decision or first rejected entry for three
  representative entries, not the nested walker or complete declarations. See
  `evidence/al274-avi-strh-presence-proof/` for the boundary and mutation.
- For changes to AVI stream start ticks, run
  `AL_KANI_HARNESS_GROUP=avi-clock-start AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Check the raw proof result and the budget (at most 600 seconds, peak RSS
  below 4 GiB). The harness checks the checked start product for every
  `u32` input pair against a widened unsigned oracle without assumptions.
  Rerun `avi-strh-presence`, `avi-strh-declaration`, `avi-stream-kind`,
  and `mise run test al-media` for the connection to `packet_ticks`.
  Do not extend this proof to remainder, packet accumulation, stream
  separation, PCM, or the full parser. See
  `evidence/al274-avi-clock-start-proof/` for the boundary and mutation.
- For changes to AVI packet clock advance arithmetic, run
  `AL_KANI_HARNESS_GROUP=avi-clock-advance AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Check the raw proof result and the budget (at most 600 seconds, peak RSS
  below 4 GiB). The sampled harness checks quotient/remainder exactness,
  remainder carry, and the i64 accept/reject complement for every `u32`
  scale/sample-size/payload length with the caller remainder precondition;
  the unsampled harness covers the `dwSampleSize == 0` complement.
  Rerun `avi-clock-start` and `mise run test al-media` for the connection
  to `packet_ticks`. Do not extend these proofs to multi-packet
  accumulation, stream separation, PCM, or the full parser. See
  `evidence/al274-avi-clock-advance-proof/` for the boundary and mutation.
- For changes to AVI stream clock state composition, run
  `AL_KANI_HARNESS_GROUP=avi-clock-composition AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Check the raw proof result and the budget (at most 600 seconds, peak RSS
  below 4 GiB). The initial harness covers every `u32` start/scale pair and
  the zero initial remainder; the sampled and unsampled step harnesses cover
  the exact complement for one packet, including pre-tick return, post-state
  `checked_add`, remainder handoff, and overflow rejection. Rerun
  `avi-clock-start`, `avi-clock-advance`, and `mise run test al-media` for
  the connection to `packet_ticks`. Do not extend these proofs to
  multi-packet accumulation, stream separation, parser integration, PCM, or
  the full parser. See `evidence/al274-avi-clock-composition-proof/` for the
  boundary and mutation.
- For changes to AVI stream clock accumulation across packets, run
  `AL_KANI_HARNESS_GROUP=avi-clock-accumulation AL_KANI_TIMEOUT_MS=600000 mise run test-formal-kani`.
  Check the raw proof result and the budget (at most 600 seconds, peak RSS
  below 4 GiB). The unsampled harness applies `avi_stream_clock_step`
  twice on the same stream clock and checks the composed
  `(returned1, returned2, post2)` result against an independent oracle,
  including per-step error precedence and remainder invariance; the
  sampled harness checks that a successful step's post-remainder stays
  below `sample_size`, re-establishing the next packet's precondition.
  The sampled two-packet composition was measured infeasible inside the
  budget and remains NotRun. Rerun `avi-clock-composition`,
  `avi-clock-advance`, and `mise run test al-media` for the connection to
  `packet_ticks`. Do not extend these proofs to sampled two-packet
  composition, three-or-more packet accumulation, stream
  separation/interleaving, parser integration, PCM, or the full parser.
  See `evidence/al274-avi-clock-accumulation-proof/` for the boundary and
  mutation.
- Two registered WAV proofs —
  `wav_reads_never_panics_unsigned` and
  `read_wav_range_never_panics_signed` — carry
  `#[kani::stub(std::fmt::format, crate::kani_stub_models::fmt_format_empty)]`.
  A successful result for either proof is therefore a conditional
  guarantee: the proof executes the implementation under that explicit
  boundary while excluding the panic/allocation behavior of formatted
  diagnostic-string construction. Do not report it as an unconditional
  whole-API no-panic proof.
- Historical note: the 2026-11-24 residual run (`1/9 harnesses
  verified`, raw output in `evidence/al256/residual/`) predates the
  21-harness split. The current canonical state after that split and
  the stub spike is `not_run` — 1/21 verified at a 25-minute
  per-proof budget: only `detect_format_signature_rules` verified and
  the other 20 timed out. The PR #276 spike's three representative
  proofs also all timed out. That inventory evidence and analysis live in
  `evidence/al274/` and `evidence/al274/stub-spike/`. The legacy
  whole-call range proofs were retired only after the exact
  replacement wav-range group passed; current WAV-RANGE-008 evidence
  lives in `evidence/al274-proof-redesign/`.
- These proofs execute the implementation under explicit bounds,
  assumptions, and stubs; they are not a model substituted for the
  implementation. When a proof fails or cannot complete, classify the
  product/model question and the independent invalidity questions
  separately: product defect, modeling error, invalid stub or
  assumption, resource limit, or environment. Check concrete
  counterexamples against the documented contract before changing
  either side.
- Mutation evidence lives in the ledger: a deliberately broken variant
  is injected into `crates/al-media/src/`, the failing proptest seed is
  captured, then the edit is reverted — committed product diff stays
  zero. Recorded runs are in `evidence/al256/`; current al#274 boundary
  evidence is in `evidence/al274/`, WAV-RIFF-002 mutation evidence is in
  `evidence/al274-wav-riff-proof/`, WAV-RANGE-008 arithmetic
  mutation evidence is in `evidence/al274-proof-redesign/`, and
  WAV-CHUNK-003/WAV-SCAN-004 boundary/scan mutation evidence is in
  `evidence/al274-chunk-scan-proof/`, AVI movi entry composition
  mutation evidence is in `evidence/al274-avi-movi-composition-proof/`,
  and AVI movi scan collection mutation evidence is in
  `evidence/al274-avi-movi-scan-proof/`, and AVI stream existence/kind
  classification mutation evidence is in `evidence/al274-avi-stream-kind-proof/`,
  and AVI strh declaration mutation evidence is in
  `evidence/al274-avi-strh-declaration-proof/`, AVI video strf declaration mutation evidence is in
  `evidence/al274-avi-strf-declaration-proof2/`, and AVI audio strf declaration mutation evidence is in
  `evidence/al274-avi-strf-audio-proof/`, and container format signature
  detection mutation evidence is in `evidence/al274-format-signature-proof/`, and AVI `strf`
  capture mutation evidence is in `evidence/al274-avi-strf-capture-proof/`.

Change-impact procedure:

1. Before reusing existing evidence, compare the product or test change
   with the affected property, input domain, boundary, assumptions,
   stubs, bounds, and oracle. If correspondence is unclear, the prior
   result is stale evidence, not a current Pass.
2. Rerun the affected native properties with `mise run test-formal`.
   For Kani, use the runner's existing subset selection
   (`AL_KANI_HARNESSES`) for affected registered harnesses, or the full
   lane when the boundary/shared dependency impact is broader.
3. Update the evidence ledger with target SHA, tool versions, execution
   conditions, guarantee scope, and verdict. Do not advance a verified
   sync commit until correspondence review and the required reruns are
   complete.

## Bench

Frozen kernel + pipeline benchmark with a ratio regression gate
(Issue #257):

```sh
mise run bench-frozen                          # gated real run vs pinned baseline
mise run bench-frozen --test                   # 1-rep smoke (threshold gates report_only; correctness defects still exit 1)
mise run bench-frozen --selftest               # regression injection -> gate must fail
mise run bench-frozen --write-baseline <path>  # emit an un-promoted baseline candidate
mise run bench-frozen -- kernel/               # cell filter (substring): kernel/, pipeline/, full_ncc, ...
```

- Two arms in `crates/al-service/benches/frozen_pipeline.rs`
  (`harness = false`, bench profile). Arm K `kernel/<method>`:
  production `al-locate` `default_methods()` vs a frozen naive NCC
  (coarse stride grid + refine — same shape as
  `FullNcc::locate_coarse_to_fine`), alternating A/B, 7 reps,
  median + range; the metric is `median(A)/median(B)` vs
  `min_ratio` pins. Arm P `pipeline/<container>` (WAV/AVI/MP4):
  real `JobService::run` (`ingest..dataset`, the same path
  `al run` takes) on deterministic seeded per-container fixture
  pairs (AVI embeds a synthetic video track); e2e + locate
  stage walls are normalized per container by the same-session
  frozen kernel median vs `max_norm_ratio` pins.
- The pipeline also gates the analysis payload fingerprint —
  stored per `pipeline/<container>` cell (baseline schema v2).
  Every job-dir `*.json` (skipping table-structure files,
  `export/`, `analysis/visualization/`, `video_thumbs.json`)
  normalized per `baseline/contracts.json` vocabulary (record-only
  keys dropped, `JOB|ART|IN|ALN` IDs canonicalized, absolute paths
  placeholdered, f64 quantized to `rel=1e-9 abs=1e-12`) then
  sha256'd per file. Rep-to-rep divergence and pin diffs count as
  errors — correctness is fail-closed alongside the perf ratio.
- Errors counted and gated: kernel = lag mismatch vs the known
  embedded offset (`±64` samples, both sides), `validity !=
  valid` rejects, full_ncc peak deviation vs the naive reference;
  pipeline = stage failures / `run` errors, accepted-lag
  mismatch, fingerprint diffs. Work counted: kernel = naive MACs
  + explored lags, pipeline = manifest artifacts + output bytes.
- Fail-closed: unreadable/un-promoted baseline, threshold breach,
  or errors>0 all fail the run. `baseline.al257.json` is
  read-only during gating; updates are two-phase —
  `--write-baseline` emits a candidate with `"approval": null`,
  a human promotes it to the pin path with `approval` filled.
  Repin when `measured_env` (machine, rustc, repo/ruviform SHA)
  or fixture constants change.
- Evidence follows `evidence/al257/`: run JSONL, `--selftest`
  gate-fail, the candidate + promoted pin, `decision.tsv`, and
  `verification.md`. Contract:
  `docs/test-specs/issue-257-frozen-bench.md`.
- This lane is manual/opt-in only — there is no CI bench lane to
  wire into; do not add one.

## Evidence

- Ledgers live per-issue at `evidence/al<N>/` — see
  `evidence/al219/README.md` and `evidence/al127/` for the convention:
  `<sha>-verification.md` or `verification.md` (environment, commands,
  exit codes, result table, honest NotRun list) plus raw JSON/JSONL
  outputs.
- `al-ctl evidence` manages the ledger skeleton:

  ```bash
  al-ctl evidence scaffold --issue <N>          # create evidence/al<N>/ + actions.jsonl + verification.md (no overwrite)
  al-ctl evidence append --issue <N> \
    --action <name> --command <cmd> \
    --exit-code <n> --observed <text>           # append one JSON line to actions.jsonl
  ```

  `scaffold` is idempotent (existing files report `exists`); `append`
  fails when the ledger does not exist — scaffold first. Both accept
  `--repo`, `--dry-run`, and `--json`.
- Record Required/Deferred/NotApplicable separately from
  Pass/Fail/NotRun/Unsupported (`POLICIES.md` §3). `NotRun` +
  `environment_blocked` is the honest record for a real-window drive
  on a headless host.
- Proof standard: capture the action and the resulting state — the
  `al-ctl launch --json` receipt (spawned PID, exit code, captured
  stdout/stderr) plus a second read-only observation (`al inspect`
  on the produced job, or `al-ctl doctor --base-dir` showing the new
  `JOB-*` dir). Exercise the real user path; do not assert on
  internals the user never sees.

## Cleanup

- Kill only what the run started — `al-ctl launch` reports each
  spawned PID. Never kill by process name. `al` processes are
  short-lived and usually already exited.
- Delete scratch the run created: temp `--base-dir` job trees,
  generated input media, contents of `samples/_runs/` (gitignored).
- Never delete `evidence/` — proof artifacts survive teardown in the
  ledger location.
- No ports, sockets, or daemons exist to clean up.

## Helpers

`al-ctl` — verification control CLI (`crates/al-cli/src/bin/al-ctl.rs`).

```bash
cargo run -p al-cli --bin al-ctl -- <command>   # via cargo
target/debug/al-ctl <command>                   # after mise run build al-cli
al-ctl doctor [--repo <dir>] [--base-dir <dir>] [--al-path <path>] [--json]
al-ctl launch [--repo <dir>] [--al-path <path>] [--dry-run] [--json] -- <al args>
al-ctl drive --list [--json]
al-ctl drive scenario <scenario-id> --driver <fake|gpui>
              [--repo <dir>] [--dry-run] [--json]
al-ctl drive --driver <fake|gpui|real-os> [--repo <dir>]
              [--blocked-probe] [--out <path>] [--dry-run] [--json]
al-ctl evidence scaffold --issue <N> [--repo <dir>] [--dry-run] [--json]
al-ctl evidence append --issue <N> --action <name> --command <cmd>
              --exit-code <n> --observed <text>
              [--repo <dir>] [--dry-run] [--json]
al-ctl --help
```

- `--json` emits a single JSON object per run; `--dry-run` resolves
  the command without spawning (`launch`/`drive`) or writing
  (`evidence`).
- `drive` spawns the resolved lane (`cargo test`/`cargo run` on
  `al-gui`) as a child process — the subprocess boundary is what keeps
  GUI crates out of the headless `al-ctl` binary. Its receipt reports
  the spawned pid, exit code, captured stdout/stderr, and the real-os
  `--out` record count.
- `drive` rejects unknown drivers/scenarios, per-scenario filters on
  the real-os lane, `--blocked-probe`/`--out` on fake/gpui, and any
  trailing `--` args — the lane argv is `al-ctl`-built, not caller
  input.
- Exit `0` success, `1` failed doctor check / non-zero child /
  unapplied evidence write, `2` usage error / unresolvable binary.
  Errors name the fix (e.g. "build `al` with `mise run build
  al-cli`").
- Everything after `--` is passed verbatim to `al` (launch only —
  `drive`/`evidence` take no trailing args).
