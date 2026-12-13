import fs from "node:fs";
import path from "node:path";

const [root] = process.argv.slice(2);
if (!root) {
  console.error("usage: node extract-review-facts.mjs <review-evidence-dir>");
  process.exit(2);
}
const lane = path.join(root, "lane-output");
function json(file) {
  return JSON.parse(fs.readFileSync(file, "utf8"));
}
function meta(name) {
  const file = path.join(lane, `${name}.meta`);
  if (!fs.existsSync(file)) return null;
  return Object.fromEntries(
    fs
      .readFileSync(file, "utf8")
      .trim()
      .split(/\r?\n/)
      .map((line) => {
        const index = line.indexOf("=");
        return [line.slice(0, index), line.slice(index + 1)];
      }),
  );
}
function cellFacts(summary) {
  return Object.fromEntries((summary?.cells ?? []).map((cell) => [cell.cell, cell]));
}
const compareFile = path.join(lane, "baseline-compare-final.json");
const attributionFile = path.join(lane, "fingerprint-attribution.json");
const firstSummaryFile = path.join(lane, "bench-frozen-write-baseline-first-summary.json");
const harnessSummaryFile = path.join(lane, "bench-frozen-test-harness-final-summary.json");
const candidateSummaryFile = path.join(lane, "bench-frozen-write-baseline-final-summary.json");
const finalSummaryFile = path.join(lane, "bench-frozen-test-final-summary.json");
const compare = fs.existsSync(compareFile) ? json(compareFile) : null;
const attribution = fs.existsSync(attributionFile) ? json(attributionFile) : null;
const firstSummary = fs.existsSync(firstSummaryFile) ? json(firstSummaryFile) : null;
const harnessSummary = fs.existsSync(harnessSummaryFile) ? json(harnessSummaryFile) : null;
const candidateSummary = fs.existsSync(candidateSummaryFile) ? json(candidateSummaryFile) : null;
const finalSummary = fs.existsSync(finalSummaryFile) ? json(finalSummaryFile) : null;
const lanes = Object.fromEntries(
  [
    "check-ruviform-lock",
    "check-ruviform-rev",
    "bench-frozen-test-smoke",
    "bench-frozen-write-baseline-first",
    "bench-frozen-test-harness-fix",
    "bench-frozen-test-harness-final",
    "bench-frozen-write-baseline-clean",
    "bench-frozen-write-baseline-final",
    "bench-frozen-test-final",
    "fmt",
    "check-al-service",
    "lint-al-service",
    "test-al-service",
    "prek-all-files",
  ]
    .map((name) => [name, meta(name)])
    .filter(([, value]) => value),
);
const facts = {
  schema: "al127.baseline-review-facts/v1",
  lanes,
  measured_env_diff: compare?.measured_env ?? null,
  harness_fix_smoke: harnessSummary
    ? {
        run: harnessSummary.run,
        cells: cellFacts(harnessSummary),
        gate: harnessSummary.gate,
      }
    : null,
  candidate: candidateSummary
    ? {
        run: candidateSummary.run,
        cells: cellFacts(candidateSummary),
        gate: candidateSummary.gate,
      }
    : null,
  first_candidate: firstSummary
    ? {
        cells: cellFacts(firstSummary),
        gate: firstSummary.gate,
      }
    : null,
  final: finalSummary
    ? {
        run: finalSummary.run,
        cells: cellFacts(finalSummary),
        gate: finalSummary.gate,
      }
    : null,
  compare: compare
    ? {
        cell_presence: compare.cell_presence,
        cells: compare.cells,
      }
    : null,
  attribution,
};
fs.writeFileSync(path.join(lane, "review-facts.json"), `${JSON.stringify(facts, null, 2)}\n`);
