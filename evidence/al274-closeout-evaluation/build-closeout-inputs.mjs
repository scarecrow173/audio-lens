// AL#274 closeout evaluation の入力集計。coverage matrix を read-only で読み、
// closeout 判定に使う件数・Property 分類・group cost の再現可能な写しを生成する。
import fs from "node:fs";
import path from "node:path";

const repo = process.cwd();
const matrixPath = "evidence/al274-kani-coverage-matrix/coverage-matrix.json";
const outPath = "evidence/al274-closeout-evaluation/coverage-closeout-inputs.json";
const matrix = JSON.parse(fs.readFileSync(path.join(repo, matrixPath), "utf8"));

function asList(value) {
  if (Array.isArray(value)) return value;
  if (typeof value === "string" && value.length > 0) return [value];
  return [];
}

function sumGroups(names) {
  let elapsedMs = 0;
  let maxRssKiB = 0;
  let proofs = 0;
  for (const name of names) {
    const group = matrix.group_costs[name];
    if (!group) throw new Error(`missing group cost: ${name}`);
    elapsedMs += group.total_elapsed_ms;
    maxRssKiB = Math.max(maxRssKiB, group.max_observed_rss_kb);
    proofs += group.verified_proofs;
  }
  return {
    groups: names.length,
    verified_proofs: proofs,
    elapsed_seconds: Number((elapsedMs / 1000).toFixed(3)),
    elapsed_minutes: Number((elapsedMs / 60000).toFixed(2)),
    max_observed_rss_kib: maxRssKiB,
    aggregate_basis:
      "separate group run elapsed values summed for comparison input; not a measured single assurance-pack lane",
  };
}

const groupNames = Object.keys(matrix.group_costs);
const wavGroups = groupNames.filter((name) => name.startsWith("wav-"));
const aviGroups = groupNames.filter((name) => name.startsWith("avi-"));
const mp4Groups = groupNames.filter(
  (name) => name.startsWith("mp4-") && name !== "mp4-avi-boundary",
);
const sharedGroups = groupNames.filter(
  (name) => name === "mp4-avi-boundary" || name === "format-signature",
);

const properties = matrix.properties.map((property) => ({
  id: property.id,
  family: property.family,
  requirement_state: property.requirement_state,
  overall_verdict: property.overall_verdict,
  required_assurance: property.required_assurance,
  method: property.method,
  implemented_proof_count: (property.implemented_proofs ?? []).length,
  connection_conditions: property.connection_conditions,
  unproven_scope: asList(property.unproven_scope),
}));

const localHarnesses = matrix.harnesses.filter(
  (row) => row.canonical_classification === "canonical local",
);
const legacyHarnesses = matrix.harnesses.filter(
  (row) => row.canonical_classification === "legacy inventory",
);

const verdictCounts = {};
for (const property of matrix.properties) {
  verdictCounts[property.overall_verdict] = (verdictCounts[property.overall_verdict] ?? 0) + 1;
}

const mutationStatusCounts = {};
for (const row of localHarnesses) {
  const status = row.mutation_evidence?.status ?? "missing";
  mutationStatusCounts[status] = (mutationStatusCounts[status] ?? 0) + 1;
}

const acceptedResiduals = [];
for (const property of matrix.properties) {
  for (const item of asList(property.unproven_scope)) {
    if (item.includes("Accepted residual")) {
      acceptedResiduals.push({ property_id: property.id, item });
    }
  }
}

const output = {
  schema: "al274-closeout-inputs/v1",
  evaluation_date: "2026-12-03",
  source_matrix: matrixPath,
  source_matrix_baseline_origin_main: matrix.baseline_origin_main,
  counts: matrix.counts,
  property_verdict_counts: verdictCounts,
  local_harnesses: {
    count: localHarnesses.length,
    verdict_counts: localHarnesses.reduce((acc, row) => {
      acc[row.verdict] = (acc[row.verdict] ?? 0) + 1;
      return acc;
    }, {}),
    mutation_status_counts: mutationStatusCounts,
  },
  legacy_inventory: {
    count: legacyHarnesses.length,
    verdict_counts: legacyHarnesses.reduce((acc, row) => {
      acc[row.verdict] = (acc[row.verdict] ?? 0) + 1;
      return acc;
    }, {}),
  },
  cost_aggregates: {
    all: sumGroups(groupNames),
    wav: sumGroups(wavGroups),
    mp4_without_shared_boundary: sumGroups(mp4Groups),
    avi: sumGroups(aviGroups),
    shared_boundary_and_signature: sumGroups(sharedGroups),
    note: "shared boundary/signature groups are not double-counted in the family rows; the all row includes every group once",
  },
  accepted_residuals: acceptedResiduals,
  properties,
};

fs.writeFileSync(outPath, `${JSON.stringify(output, null, 2)}\n`);
console.log(
  `wrote ${outPath}: properties=${properties.length} local=${localHarnesses.length} legacy=${legacyHarnesses.length}`,
);
