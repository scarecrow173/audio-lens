# Inspect a dataset workspace

- The workspace needs the job's `dataset` stage completed — an
  `ingest`-only job yields `job has no input`/`no job selected` style
  reason labels, not a workspace.
- Spectrogram reads only persisted STFT artifacts (bounded to the
  first 4096 frames); a dataset without them shows the reason label
  in that tab — that is honest output, not a broken screen.
- `tab-select` accepts only indexes 0–2 for the workspace tabs; the
  index targets tab position, not tab name.
- `events` rows come from a bounded query (first `MAX_TABLE_ROWS`);
  `events X of N` may show X < N on large datasets — that is the
  designed cap, not truncation.
