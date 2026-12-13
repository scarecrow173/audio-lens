import fs from "node:fs";

const [pinnedPath, candidatePath, outPath] = process.argv.slice(2);
if (!pinnedPath || !candidatePath || !outPath) {
  console.error("usage: node compare-baselines.mjs <pinned-json> <candidate-json> <out-json>");
  process.exit(2);
}
const pinned = JSON.parse(fs.readFileSync(pinnedPath, "utf8"));
const candidate = JSON.parse(fs.readFileSync(candidatePath, "utf8"));

function sortedObjectKeys(obj) {
  return Object.keys(obj ?? {}).sort();
}
function diffMap(a, b) {
  const keys = [...new Set([...sortedObjectKeys(a), ...sortedObjectKeys(b)])].sort();
  const added = [];
  const missing = [];
  const valueMismatch = [];
  const unchanged = [];
  for (const key of keys) {
    const inA = Object.hasOwn(a ?? {}, key);
    const inB = Object.hasOwn(b ?? {}, key);
    if (!inA && inB) added.push(key);
    else if (inA && !inB) missing.push(key);
    else if (JSON.stringify(a[key]) !== JSON.stringify(b[key])) valueMismatch.push(key);
    else unchanged.push(key);
  }
  return {
    added,
    missing,
    value_mismatch: valueMismatch,
    unchanged,
    counts: {
      added: added.length,
      missing: missing.length,
      value_mismatch: valueMismatch.length,
      unchanged: unchanged.length,
    },
  };
}
function scalar(value) {
  return value === null || ["string", "number", "boolean"].includes(typeof value);
}
function envDiff() {
  const a = pinned.measured_env ?? {};
  const b = candidate.measured_env ?? {};
  const keys = [...new Set([...sortedObjectKeys(a), ...sortedObjectKeys(b)])].sort();
  return Object.fromEntries(
    keys.map((key) => [
      key,
      {
        pinned: a[key] ?? null,
        candidate: b[key] ?? null,
        changed: JSON.stringify(a[key] ?? null) !== JSON.stringify(b[key] ?? null),
      },
    ]),
  );
}
function numericMargin(measured, threshold, direction) {
  if (typeof measured !== "number" || typeof threshold !== "number") return null;
  if (direction === "min") {
    return {
      measured,
      threshold,
      absolute_margin: measured - threshold,
      relative_margin: measured / threshold,
      within_pinned_threshold: measured >= threshold,
    };
  }
  return {
    measured,
    threshold,
    absolute_margin: threshold - measured,
    relative_margin: measured / threshold,
    within_pinned_threshold: measured <= threshold,
  };
}

const pinnedCells = pinned.cells ?? {};
const candidateCells = candidate.cells ?? {};
const cellPresence = diffMap(pinnedCells, candidateCells);
const cells = {};
for (const key of [
  ...new Set([...sortedObjectKeys(pinnedCells), ...sortedObjectKeys(candidateCells)]),
].sort()) {
  const a = pinnedCells[key];
  const b = candidateCells[key];
  if (!a || !b) {
    cells[key] = { presence: !a ? "added_in_candidate" : "missing_in_candidate" };
    continue;
  }
  const scalarDiffs = {};
  for (const field of [...new Set([...sortedObjectKeys(a), ...sortedObjectKeys(b)])].sort()) {
    if (field === "fingerprint") continue;
    if (
      scalar(a[field]) &&
      scalar(b[field]) &&
      JSON.stringify(a[field]) !== JSON.stringify(b[field])
    ) {
      scalarDiffs[field] = { pinned: a[field], candidate: b[field] };
    }
  }
  const fingerprint = diffMap(a.fingerprint ?? {}, b.fingerprint ?? {});
  const entry = {
    presence: "both",
    scalar_diffs: scalarDiffs,
    fingerprint,
  };
  if (key.startsWith("kernel/")) {
    entry.performance = {
      ratio_vs_pinned_min: numericMargin(b.measured_ratio, a.min_ratio, "min"),
      candidate_threshold_rule: {
        measured_ratio: b.measured_ratio,
        new_min_ratio: b.min_ratio,
      },
    };
  } else if (key.startsWith("pipeline/")) {
    entry.performance = {
      norm_ratio_vs_pinned_max: numericMargin(b.measured_norm_ratio, a.max_norm_ratio, "max"),
      locate_norm_ratio_vs_pinned_max: numericMargin(
        b.measured_norm_ratio_locate,
        a.max_norm_ratio_locate,
        "max",
      ),
      candidate_threshold_rule: {
        measured_norm_ratio: b.measured_norm_ratio,
        new_max_norm_ratio: b.max_norm_ratio,
        measured_norm_ratio_locate: b.measured_norm_ratio_locate,
        new_max_norm_ratio_locate: b.max_norm_ratio_locate,
      },
    };
  }
  cells[key] = entry;
}
const result = {
  schema: "al127.baseline-compare/v1",
  pinned_path: pinnedPath,
  candidate_path: candidatePath,
  top_level: {
    schema: {
      pinned: pinned.schema ?? null,
      candidate: candidate.schema ?? null,
      same: pinned.schema === candidate.schema,
    },
    issue: {
      pinned: pinned.issue ?? null,
      candidate: candidate.issue ?? null,
      same: pinned.issue === candidate.issue,
    },
    approval: { pinned: pinned.approval ?? null, candidate: candidate.approval ?? null },
  },
  measured_env: envDiff(),
  cell_presence: cellPresence,
  cells,
};
fs.writeFileSync(outPath, `${JSON.stringify(result, null, 2)}\n`);
