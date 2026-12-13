# Read and scrub the Source view

- The Source tab fails with `job has no input` when the job's manifest
  has no inputs — select a job that completed `ingest`+`dataset`.
- A source with zero frames is rejected (`waveform source has no
  frames`); the panel bin count is capped by the meter's
  `MAX_METER_BINS`.
- Ruler construction rejects viewport spans larger than the coarsest
  tick step allows (~10 days) — a real input never approaches it, but
  a synthetic duration can.
- `transport.seek` is the commit target — a drive that emits zero or
  two commits for one scrub means the gesture semantics broke, not
  that the user dragged twice.
